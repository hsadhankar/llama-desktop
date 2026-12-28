# llama-desktop

A Tauri v2 + Svelte control panel for llama.cpp on Linux. It manages three things:
the llama.cpp runtime, the models, and the `llama-server` process.

## Features (planned / skeleton status)

| Feature | Status |
|---|---|
| Server start/stop, live log tail, command line preview | skeleton in `src-tauri/src/server.rs` |
| HF model search + download with progress | skeleton in `src-tauri/src/models.rs` |
| llama.cpp release download + update | skeleton in `src-tauri/src/runtime.rs` |
| Profiles (saved server arg sets) | planned |
| Health/props dashboard | planned |
| Tray icon, autostart | planned (M4) |

## Design rules

- The wrapper never talks to the model directly. `llama-server` is a black box
  with an HTTP API (`/health`, `/props`, `/v1/chat/completions`, built-in web UI).
- Every spawned server's exact command line is stored and shown in the UI.
- Settings live in `~/.config/llama-desktop/config.json`.

## Build requirements (Linux)

```sh
# Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Node (LTS)
# e.g. via nvm or your distro package

# Tauri system deps (Ubuntu/Debian)
sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

## Dev

```sh
npm install
npm run tauri dev
```

## Layout

```
src/               Svelte frontend
  App.svelte       tab shell (Server / Models / Runtime / Settings)
  lib/api.ts       typed wrappers around invoke()
src-tauri/
  src/server.rs    llama-server process management
  src/models.rs    Hugging Face search + download
  src/runtime.rs   llama.cpp release download / update
  src/config.rs    app settings + profiles
```
