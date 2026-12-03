# Drink The Ocean

Drink The Ocean is a lightweight desktop game launcher built with Rust and Tauri 2.

It loads a game stored in a 7z archive, decompresses its contents directly into memory, and launches it inside the application without extracting the game files onto the disk.

## Features

- **In-memory extraction:** Decompresses the 7z archive directly into RAM.
- **No temporary game files:** The extracted game files are not written to disk.
- **Custom loading screen:** Displays real-time extraction progress and status information.
- **Rust backend:** Handles archive extraction, memory management, and game file delivery.
- **Tauri 2:** Provides the native desktop application.
- **Custom game protocol:** Serves the extracted files through an internal protocol.
- **Range requests:** Supports partial file requests, including HTTP byte ranges.
- **GPU acceleration:** Configures Windows WebView2 to prefer high-performance GPU rendering.
- **Godot Web support:** Supports the game's WebAssembly-based content and cross-origin isolation requirements.

## Technologies

| Technology | Purpose |
|---|---|
| Rust | Application backend |
| Tauri 2 | Desktop application framework |
| JavaScript | Loading screen logic |
| HTML5 | User interface |
| CSS3 | Interface styling |
| WebView2 | Windows game rendering |
| sevenz-rust2 | 7z archive extraction |
| Serde JSON | Data serialization |

## Project Structure

```text
drink-the-ocean/
│
├── loader/
│   ├── index.html
│   ├── app.js
│   └── style.css
│
├── src-tauri/
│   ├── capabilities/
│   ├── icons/
│   ├── src/
│   │   └── main.rs
│   ├── game.7z
│   ├── Cargo.toml
│   ├── Cargo.lock
│   ├── build.rs
│   └── tauri.conf.json
│
├── package.json
└── package-lock.json
```

## Requirements

- Windows 10 or later
- Rust and Cargo
- Node.js and npm
- Microsoft Edge WebView2 Runtime
- Tauri 2 build prerequisites

## Installation

Clone the repository:

```bash
git clone https://github.com/USERNAME/REPOSITORY.git
```

Navigate to the project directory:

```bash
cd drink-the-ocean-code-source
```

Install the Node.js dependencies:

```bash
npm install
```

Make sure `game.7z` is present inside the `src-tauri` directory.

## Development

Launch the application in development mode:

```bash
npm run dev
```

## Building

Build the Windows installer:

```bash
npm run build
```

Build the executable without generating an installer:

```bash
npm run build:exe
```

## How It Works

1. The application starts and displays its custom loading interface.
2. The Rust backend locates `game.7z`.
3. The archive is opened using `sevenz-rust2`.
4. Game files are decompressed directly into memory.
5. Extraction progress is communicated to the loading interface.
6. Once extraction is complete, the application makes the game files available through its internal protocol.
7. The game is launched inside the Tauri window.

The extracted game files remain in memory for the lifetime of the application.

## License

No license has been specified for this
