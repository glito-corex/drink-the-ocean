use std::{fs, path::PathBuf};

fn main() {
    // Copie game.7z à côté de l'exe (target/<profil>/) pour que l'exe lancé directement le trouve
    println!("cargo:rerun-if-changed=game.7z");
    let src = PathBuf::from("game.7z");
    if src.exists() {
        if let Ok(out) = std::env::var("OUT_DIR") {
            if let Some(profile_dir) = PathBuf::from(out).ancestors().nth(3) {
                let dst = profile_dir.join("game.7z");
                let same = fs::metadata(&dst).ok().map(|m| m.len()) == fs::metadata(&src).ok().map(|m| m.len());
                if !same {
                    let _ = fs::copy(&src, &dst);
                }
            }
        }
    }
    tauri_build::build()
}
