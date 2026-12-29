# llama-desktop

A Tauri v2 + Svelte desktop app for running [llama.cpp](https://github.com/ggml-org/llama.cpp) locally on Linux. It manages the whole local-inference stack for you:

- **Runtime** — downloads and updates llama.cpp builds (GPU-aware: picks CUDA/SYCL/Vulkan builds when a matching GPU is detected, otherwise CPU).
- **Models** — searches Hugging Face for GGUF models, groups download shards, and downloads with progress.
- **Server** — starts and stops `llama-server` from saved profiles, streams its logs, and shows the exact command line it would run.
- **Chat** — a built-in streaming chat panel that talks to the running server's OpenAI-compatible API.
- **Autostart + tray** — optionally start a profile on launch and keep a tray icon with Show/Quit (Quit also stops the server).

The app never talks to a model directly: `llama-server` is a black box behind an HTTP API (`/health`, `/v1/chat/completions`, …), and every spawned process's full command line is stored and shown in the UI.

## Install

### Ubuntu / Debian (.deb)

```sh
sudo dpkg -i src-tauri/target/release/bundle/deb/llama-desktop_0.1.0_amd64.deb
```

To upgrade an existing install, run the same `dpkg -i` command again — `apt` refuses to reinstall the same version, but `dpkg` does not.

### AppImage

```sh
chmod +x src-tauri/target/release/bundle/appimage/llama-desktop_0.1.0_amd64.AppImage
./src-tauri/target/release/bundle/appimage/llama-desktop_0.1.0_amd64.AppImage
```

### First run

1. Go to **Runtime** and install a llama.cpp build (the app detects your GPU and offers a matching one).
2. Go to **Models**, search for a model (e.g. `Qwen3`), and download a GGUF file.
3. Go to **Server**, create a profile pointing at the model, and start it.
4. Use the built-in **Chat** panel, or any OpenAI-compatible client against `http://127.0.0.1:8080/v1`.

## Development

Requirements (Ubuntu/Debian):

```sh
# Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Tauri system deps
sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file \
  libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
```

```sh
npm install
npm run tauri dev        # dev app with hot reload
npm run tauri build      # release bundles: .deb, .AppImage, .rpm, .pacman
```

### Tests

```sh
cargo test               # unit tests (fast, offline)
cargo test -- --ignored --nocapture   # network E2E: downloads a small model
                                      # and boots a real llama-server on port 18765
```

The ignored E2E test (`e2e_autonomous_setup`) exercises the full autonomous chain: resolve the managed runtime binary, search Hugging Face, download a small GGUF (cached between runs), spawn `llama-server` with the same command builder the app uses, and poll `/health` until ready.

## Layout

```
src/                    Svelte frontend
  App.svelte            sidebar shell (Server / Models / Runtime / Chat / Settings)
  lib/api.ts            typed wrappers around invoke()
  lib/stores.svelte.ts  shared runes store
  pages/                one page per tab
src-tauri/src/
  server.rs             llama-server process management
  models.rs             Hugging Face search + download
  runtime.rs            llama.cpp runtime download / update / resolution
  external.rs           detection of already-running external servers
  tray.rs               system tray icon
  config.rs             settings, profiles, directory helpers
  testutil.rs           temp-config helpers for tests
```

Settings and profiles live in `~/.config/llama-desktop/settings.json`; the managed runtime and downloaded models live under the app's config/models directories.

## License

MIT
