# llama-desktop

A Tauri v2 + Svelte desktop app for running [llama.cpp](https://github.com/ggml-org/llama.cpp) locally on **Linux, macOS (Apple Silicon), and Windows**. It manages the whole local-inference stack for you:

- **Runtime** — downloads and updates official llama.cpp prebuilt binaries, choosing a GPU-aware build (CUDA / SYCL / Vulkan / ROCm / OpenVINO) from detected hardware with a CPU fallback; macOS installs the Metal arm64 build, and Windows installs the matching CUDA runtime DLLs alongside the server.
- **Models** — searches Hugging Face for GGUF models, groups multi-shard downloads, and shows download progress.
- **Server** — creates and runs `llama-server` from saved profiles, streams its logs, displays the exact command line, and detects already-running external servers.
- **Chat** — a built-in streaming chat panel that talks to the running server's OpenAI-compatible API.
- **Autostart + tray** — optionally start a profile on launch and keep a tray icon with Show/Quit (Quit also stops the server).

`llama-server` is treated as a black box behind an HTTP API (`/health`, `/v1/chat/completions`, …); the app never talks to a model directly, and every spawned process's full command line is stored and shown in the UI.

## Screenshots

### Server — profiles, logs, and exact command line

![Server tab](docs/screenshot-server.png)

### Models — Hugging Face search and local GGUF files

![Models tab](docs/screenshot-models.png)

### Chat — test the OpenAI-compatible API directly

![Chat tab](docs/screenshot.png)

## Download

Get the installers from **[GitHub Releases](https://github.com/hsadhankar/llama-desktop/releases/latest)**, or download **v0.1.0** directly:

| Platform | Direct download |
| --- | --- |
| Linux (x86_64) | [.deb](https://github.com/hsadhankar/llama-desktop/releases/download/v0.1.0/llama-desktop_0.1.0_amd64.deb) · [.rpm](https://github.com/hsadhankar/llama-desktop/releases/download/v0.1.0/llama-desktop-0.1.0-1.x86_64.rpm) · [.AppImage](https://github.com/hsadhankar/llama-desktop/releases/download/v0.1.0/llama-desktop_0.1.0_amd64.AppImage) |
| macOS (Apple Silicon / arm64) | [.dmg](https://github.com/hsadhankar/llama-desktop/releases/download/v0.1.0/llama-desktop_0.1.0_aarch64.dmg) · [.app.tar.gz](https://github.com/hsadhankar/llama-desktop/releases/download/v0.1.0/llama-desktop_aarch64.app.tar.gz) |
| Windows (x64) | [.msi](https://github.com/hsadhankar/llama-desktop/releases/download/v0.1.0/llama-desktop_0.1.0_x64_en-US.msi) · [NSIS .exe](https://github.com/hsadhankar/llama-desktop/releases/download/v0.1.0/llama-desktop_0.1.0_x64-setup.exe) |

Direct links point to v0.1.0; for newer versions use the [latest release page](https://github.com/hsadhankar/llama-desktop/releases/latest).

Installers are **unsigned**:

- **macOS**: if Gatekeeper blocks the app, right-click the `.app` → **Open** (or System Settings → Privacy & Security → **Open Anyway**).
- **Windows**: if SmartScreen warns, click **More info** → **Run anyway**.

On Linux you can also install the downloaded `.deb` directly:

```sh
sudo dpkg -i llama-desktop_0.1.0_amd64.deb
```

To upgrade an existing `.deb` install, run `dpkg -i` again — `apt` refuses to reinstall the same version, but `dpkg` does not. The AppImage needs no install: make it executable and run it.

### First run

1. Go to **llama.cpp** and install a llama.cpp build. The app detects your GPU and offers a matching one (on macOS, the Metal arm64 build).
2. Go to **Models**, search for a model (e.g. `Qwen3`), and download a GGUF file — or point the app at a custom binary in Settings.
3. Go to **Server**, create a profile pointing at the model, and start it. You can also enable autostart for a profile.
4. Use the built-in **Chat** panel, or any OpenAI-compatible client against `http://127.0.0.1:8080/v1`.

## Development

Prerequisites:

- **Ubuntu/Debian**:
  ```sh
  # Rust
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

  # Tauri system deps
  sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file \
    libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
  ```
- **macOS**: Xcode Command Line Tools.
- **Windows**: Visual Studio C++ build tools and WebView2.

See the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for details.

```sh
npm install
npm run tauri dev        # dev app with hot reload
npm run tauri build      # release bundles: .deb, .rpm, .AppImage, .dmg, .msi, NSIS
```

### Tests

```sh
cd src-tauri
cargo test                            # unit tests (fast, offline)
cargo test -- --ignored --nocapture    # network E2E: downloads a small model
                                      # and boots a real llama-server on port 18765
```

The ignored E2E test (`e2e_autonomous_setup`) exercises the full autonomous chain: resolve the managed runtime binary, search Hugging Face, download a small GGUF (cached between runs), spawn `llama-server` with the same command builder the app uses, and poll `/health` until ready.

### Releases

Pushing a `v*` tag triggers `.github/workflows/release.yml`, which builds Linux, macOS (arm64), and Windows bundles with `tauri-apps/tauri-action` and attaches them to a GitHub Release.

## Layout

```
src/                    Svelte frontend
  App.svelte            sidebar shell (Server / Models / llama.cpp / Chat / Settings)
  lib/api.ts            typed wrappers around invoke()
  lib/stores.svelte.ts  shared runes store
  pages/                one page per tab
src-tauri/src/
  server.rs             llama-server process management
  models.rs             Hugging Face search + download
  runtime.rs            llama.cpp runtime download / extract / resolution, GPU detection
  external.rs           detection of already-running external servers
  tray.rs               system tray icon
  config.rs             settings, profiles, directory helpers
  testutil.rs           temp-config helpers for tests
docs/                   screenshots used in this README
```

Settings and profiles live in `settings.json` inside the `llama-desktop` directory under your OS config folder (`~/.config/llama-desktop` on Linux, `~/Library/Application Support/llama-desktop` on macOS, `%APPDATA%\llama-desktop` on Windows). The managed runtime and downloaded models live under that directory too.

## License

MIT
