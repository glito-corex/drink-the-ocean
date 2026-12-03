#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{
    borrow::Cow,
    collections::HashMap,
    fs::File,
    io::{BufReader, Read, Write},
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, AtomicU8, Ordering},
        Mutex, OnceLock,
    },
    time::Duration,
};

use tauri::{
    http::{header, Request, Response, StatusCode},
    path::BaseDirectory,
    AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

/// Contenu du jeu décompressé, gardé en RAM pour toute la durée de l'app.
/// Buffers "leakés" volontairement : `&'static [u8]` renvoyés au renderer sans copie.
static FILES: OnceLock<HashMap<String, &'static [u8]>> = OnceLock::new();

// État partagé entre le thread de décompression et le thread qui met à jour le loader
static DONE: AtomicU64 = AtomicU64::new(0);
static TOTAL: AtomicU64 = AtomicU64::new(0);
static STATE: AtomicU8 = AtomicU8::new(0); // 0 = en cours, 1 = prêt, 2 = erreur
static DETAIL: Mutex<String> = Mutex::new(String::new());
static ERROR: Mutex<String> = Mutex::new(String::new());

const ARCHIVE_NAME: &str = "game.7z";

/// Log dans %TEMP%\drink-the-ocean.log (l'exe release n'a pas de console)
fn log(msg: &str) {
    let path = std::env::temp_dir().join("drink-the-ocean.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{msg}");
    }
}

fn game_url() -> &'static str {
    // Windows (WebView2) : http://<scheme>.localhost ; macOS/Linux : <scheme>://localhost
    if cfg!(windows) {
        "http://game.localhost/index.html"
    } else {
        "game://localhost/index.html"
    }
}

fn find_archive(app: &AppHandle) -> Result<PathBuf, String> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(p) = app.path().resolve(ARCHIVE_NAME, BaseDirectory::Resource) {
        candidates.push(p);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join(ARCHIVE_NAME));
            candidates.push(dir.join("resources").join(ARCHIVE_NAME));
            // exe lancé depuis src-tauri/target/<profil>/ : on remonte à src-tauri/
            candidates.push(dir.join("../../").join(ARCHIVE_NAME));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join(ARCHIVE_NAME));
        candidates.push(cwd.join("src-tauri").join(ARCHIVE_NAME));
    }
    for c in &candidates {
        log(&format!("recherche archive : {}", c.display()));
        if c.exists() {
            return Ok(c.clone());
        }
    }
    Err(format!("{ARCHIVE_NAME} introuvable (mets-le à côté de l'exe)"))
}

/// Décompresse tout le .7z en mémoire (aucun fichier écrit sur le disque).
fn extract_in_memory(path: &PathBuf) -> Result<HashMap<String, &'static [u8]>, String> {
    let file = File::open(path).map_err(|e| format!("Ouverture impossible : {e}"))?;
    let mut archive = sevenz_rust2::ArchiveReader::new(
        BufReader::with_capacity(1 << 20, file),
        sevenz_rust2::Password::empty(),
    )
    .map_err(|e| format!("Archive 7z invalide : {e}"))?;

    let total: u64 = archive
        .archive()
        .files
        .iter()
        .filter(|f| !f.is_directory())
        .map(|f| f.size())
        .sum();
    TOTAL.store(total, Ordering::Relaxed);
    log(&format!("archive ouverte, {total} octets à décompresser"));

    let mut out: HashMap<String, &'static [u8]> = HashMap::new();
    let mut chunk = vec![0u8; 1 << 20];

    archive
        .for_each_entries(|entry, reader| {
            if entry.is_directory() {
                return Ok(true);
            }
            let name = entry.name().replace('\\', "/");
            *DETAIL.lock().unwrap() = name.clone();
            let mut buf: Vec<u8> = Vec::with_capacity(entry.size() as usize);
            loop {
                let n = reader.read(&mut chunk)?;
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&chunk[..n]);
                DONE.fetch_add(n as u64, Ordering::Relaxed);
            }
            out.insert(name, Box::leak(buf.into_boxed_slice()));
            Ok(true)
        })
        .map_err(|e| format!("Décompression échouée : {e}"))?;

    if !out.contains_key("index.html") {
        return Err("index.html absent à la racine de l'archive".into());
    }
    Ok(out)
}

/// Lance la décompression (thread 1) et pousse la VRAIE progression dans le loader (thread 2).
fn start_loading(app: AppHandle, window: WebviewWindow) {
    let app2 = app.clone();
    std::thread::spawn(move || {
        let result = find_archive(&app2).and_then(|p| extract_in_memory(&p));
        match result {
            Ok(files) => {
                log("décompression terminée");
                let _ = FILES.set(files);
                STATE.store(1, Ordering::SeqCst);
            }
            Err(msg) => {
                log(&format!("ERREUR : {msg}"));
                *ERROR.lock().unwrap() = msg;
                STATE.store(2, Ordering::SeqCst);
            }
        }
    });

    std::thread::spawn(move || {
        let js = |code: String| {
            let _ = window.eval(&code);
        };
        let mut error_pushes = 0;
        loop {
            match STATE.load(Ordering::SeqCst) {
                0 => {
                    let done = DONE.load(Ordering::Relaxed);
                    let total = TOTAL.load(Ordering::Relaxed);
                    let pct = if total == 0 { 0.0 } else { done as f64 * 100.0 / total as f64 };
                    let detail = format!(
                        "Décompression en mémoire : {} / {} Mo — {}",
                        done >> 20,
                        total >> 20,
                        DETAIL.lock().unwrap()
                    );
                    js(format!(
                        "window.GameLoaderUI&&(GameLoaderUI.setStatus({{progressLabel:'DÉCOMPRESSION',detail:{}}}),GameLoaderUI.setProgress({:.2}))",
                        serde_json::to_string(&detail).unwrap(),
                        pct
                    ));
                }
                1 => {
                    js("window.GameLoaderUI&&GameLoaderUI.setReady('Le jeu est prêt.')".into());
                    std::thread::sleep(Duration::from_millis(900));
                    let _ = window.navigate(game_url().parse().unwrap());
                    let _ = window.maximize();
                    break;
                }
                _ => {
                    // la page n'est peut-être pas encore chargée : on re-pousse l'erreur un moment
                    let msg = ERROR.lock().unwrap().clone();
                    js(format!(
                        "window.GameLoaderUI&&GameLoaderUI.setError({})",
                        serde_json::to_string(&msg).unwrap()
                    ));
                    error_pushes += 1;
                    if error_pushes > 100 {
                        break;
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(80));
        }
    });
}

fn mime(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "wasm" => "application/wasm", // obligatoire pour la compilation en streaming
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "png" => "image/png",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        _ => "application/octet-stream", // .pck etc.
    }
}

fn parse_range(h: &str, len: usize) -> Option<(usize, usize)> {
    let spec = h.strip_prefix("bytes=")?;
    let (a, b) = spec.split_once('-')?;
    if a.is_empty() {
        let n: usize = b.parse().ok()?;
        return Some((len.saturating_sub(n), len.checked_sub(1)?));
    }
    let start: usize = a.parse().ok()?;
    let end: usize = if b.is_empty() {
        len.checked_sub(1)?
    } else {
        b.parse::<usize>().ok()?.min(len.checked_sub(1)?)
    };
    (start <= end && start < len).then_some((start, end))
}

fn serve(req: &Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let base = |status: StatusCode| {
        Response::builder()
            .status(status)
            // Indispensables pour SharedArrayBuffer / threads Godot (cross-origin isolation)
            .header("Cross-Origin-Opener-Policy", "same-origin")
            .header("Cross-Origin-Embedder-Policy", "require-corp")
            .header("Cross-Origin-Resource-Policy", "same-origin")
            .header("Access-Control-Allow-Origin", "*")
            .header(header::CACHE_CONTROL, "no-store")
            .header(header::ACCEPT_RANGES, "bytes")
    };
    let err = |s: StatusCode| base(s).body(Cow::Borrowed(&b""[..])).unwrap();

    let Some(files) = FILES.get() else {
        return err(StatusCode::SERVICE_UNAVAILABLE);
    };

    let mut path = req.uri().path().trim_start_matches('/').to_string();
    if path.is_empty() {
        path = "index.html".into();
    }
    let Some(data) = files.get(&path).copied() else {
        return err(StatusCode::NOT_FOUND);
    };

    let range = req
        .headers()
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| parse_range(v, data.len()));

    match range {
        Some((s, e)) => base(StatusCode::PARTIAL_CONTENT)
            .header(header::CONTENT_TYPE, mime(&path))
            .header(header::CONTENT_RANGE, format!("bytes {s}-{e}/{}", data.len()))
            .header(header::CONTENT_LENGTH, e - s + 1)
            .body(Cow::Borrowed(&data[s..=e]))
            .unwrap(),
        None => base(StatusCode::OK)
            .header(header::CONTENT_TYPE, mime(&path))
            .header(header::CONTENT_LENGTH, data.len())
            .body(Cow::Borrowed(data))
            .unwrap(),
    }
}

/// Windows : demande à Windows d'utiliser le GPU "Haute performance" pour l'exe et pour
/// msedgewebview2.exe (c'est lui qui fait tourner le jeu). Équivalent de
/// Paramètres > Système > Affichage > Graphiques. Effet au prochain lancement du webview.
#[cfg(windows)]
fn prefer_high_performance_gpu() {
    use std::os::windows::process::CommandExt;
    let mut targets: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        targets.push(exe);
    }
    for root in [r"C:\Program Files (x86)\Microsoft\EdgeWebView\Application", r"C:\Program Files\Microsoft\EdgeWebView\Application"] {
        if let Ok(rd) = std::fs::read_dir(root) {
            for e in rd.flatten() {
                let exe = e.path().join("msedgewebview2.exe");
                if exe.exists() {
                    targets.push(exe);
                }
            }
        }
    }
    for t in targets {
        let _ = std::process::Command::new("reg")
            .args([
                "add",
                r"HKCU\Software\Microsoft\DirectX\UserGpuPreferences",
                "/v",
                &t.to_string_lossy(),
                "/t",
                "REG_SZ",
                "/d",
                "GpuPreference=2;",
                "/f",
            ])
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
            .status();
        log(&format!("GPU haute performance demandé pour {}", t.display()));
    }
}

/// Arguments Chromium/WebView2 : force le GPU (pas de rendu logiciel) et active WebGPU.
/// On garde les arguments par défaut de Tauri (--disable-features=...), qu'on remplace ici.
#[cfg(windows)]
const WEBVIEW2_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
--ignore-gpu-blocklist --enable-gpu-rasterization --enable-zero-copy \
--enable-unsafe-webgpu --enable-features=WebGPU,Vulkan \
--use-angle=d3d11 --use-webgpu-power-preference=high-performance --force-high-performance-gpu";

fn main() {
    #[cfg(windows)]
    prefer_high_performance_gpu();
    tauri::Builder::default()
        .register_asynchronous_uri_scheme_protocol("game", |_ctx, request, responder| {
            responder.respond(serve(&request));
        })
        .setup(|app| {
            let builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("Drink the Ocean")
                .inner_size(960.0, 600.0)
                .center()
                .devtools(true); // F12 : console pour diagnostiquer le GPU
            #[cfg(windows)]
            let builder = builder.additional_browser_args(WEBVIEW2_ARGS);
            let window = builder.build()?;
            start_loading(app.handle().clone(), window);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("erreur au lancement de Tauri");
}
