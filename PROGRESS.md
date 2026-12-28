# llama-desktop - project state (update this file as work progresses)

Tauri v2 + Svelte 5 GUI for llama.cpp: runtime updates, HF model downloads,
llama-server launcher. Linux-first.

## How to run

```sh
export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"  # non-login shells
cd ~/llama-desktop
npm run tauri dev          # dev app
cd src-tauri && cargo test # unit tests (39, 2 network tests ignored)
cargo test -- --ignored    # network tests
```

## Status

- [x] Scaffold: package.json, vite.config.ts, svelte.config.js, tsconfig.json,
      index.html, README.md
- [x] Frontend: src/main.ts, src/App.svelte (4 tabs), src/lib/api.ts,
      ServerPage/ModelsPage/RuntimePage/SettingsPage
- [x] Backend: src-tauri/src/{config,runtime,server,models,main,testutil}.rs,
      build.rs, Cargo.toml, tauri.conf.json, capabilities/default.json, icons
- [x] Toolchain: rust 1.101.0 (rustup per-user), node v26.15.1 (tarball
      per-user), system deps (webkit2gtk-4.1 etc.), patchelf
- [x] cargo check + npm run build clean; npm run tauri dev launches OK
- [x] Runtime install chain verified end-to-end: managed runtime at
      ~/.config/llama-desktop/runtime/llama-server (1.2.0-dev build 13368)
- [x] Unit tests: 39 pass + 2 ignored network tests. testutil.rs has
      CONFIG_LOCK + TempConfig (XDG_CONFIG_HOME)
- [x] Settings saved from GUI: custom mode, custom_binary
      ~/llama.cpp/build-sycl-f16/bin/llama-server, models_dir "" (default
      ~/.config/llama-desktop/models)
- [x] build_command args verified against real binary (sycl-f16 llama-server):
      all flags parse, only model path fails (expected with fake path)
- [x] Fixed models::search bug (wrong HF response shape); GUI search works
- [x] Recursive local model listing (list_local, MAX_SCAN_DEPTH 4, skips
      hidden dirs); LocalModel has dir field
- [x] Runtime .install-tag tracking: installed_tag vs latest tag drives the
      Update Available badge; custom mode hides update actions
- [x] Settings.profiles persisted (profile CRUD in GUI)
- [x] tauri-plugin-opener added: Open Web UI button opens localhost:<port>
- [x] Frontend redesign complete: dark theme (app.css), sidebar nav shell,
      shared runes store (lib/stores.svelte.ts: toasts, settings, profiles,
      status polling, server logs), all 4 pages rewritten
- [x] npm run build clean (no warnings) after redesign; cargo test still 39 pass
- [ ] Manual GUI verification of redesigned UI: settings, HF search, download
      progress, server start/stop, log tail, Open Web UI, runtime tab
- [x] git repo initialized (branch main), initial commit 92e8875; identity
      hsadhankar / 21954654+hsadhankar@users.noreply.github.com (local config)
- [ ] Push to GitHub remote (needs gh auth or remote URL from user)
- [ ] Production bundle: npm run tauri build

## Key design facts

- Frontend events: `download-progress` {file, done, total}, `server-log` line
- Commands (src/lib/api.ts): get_status, start_server {profile}, stop_server,
  get_log_tail {lines}, search_hf {query}, list_hf_files {repoId},
  download_model {repoId, file}, list_local_models, delete_model {path},
  get_latest_release, get_current_runtime, install_release {tag},
  get_settings, save_settings {settings}, pick_file
- Settings = {models_dir, runtime_mode: "managed"|"custom", custom_binary,
  profiles: Vec<Profile>}
- Frontend state: src/lib/stores.svelte.ts exports reactive state (const, not
  let - Svelte 5 forbids reassigning exported state; mutate fields in place).
  Exported `$state` + helper functions (loadSettings/persistSettings mutate)
- CurrentRuntime = {path, version, installed_tag: Option<String>, is_custom}
- ServerState is Arc-managed (ServerStateHandle); NOT Clone; get_status returns
  non-optional ServerStatus {running, command_line, pid}
- build_args(profile) in server.rs is the testable arg builder; build_command
  wraps it with stdio pipes + kill_on_drop. tokio::process::Command has no
  get_args/get_program, hence the split
- runtime::server_binary order: custom binary (custom mode, must exist) ->
  managed runtime -> PATH llama-server
- HF: search API filter=gguf sort=downloads limit=20; files from tree/main
  recursive, .gguf only; download resolve/main/<file> streamed to
  models_dir/<file with / -> __>
- install_release: GH release by tag, asset llama-<tag>-bin-ubuntu-<x64|arm64>.
  tar.gz, tar+flate2 extract into runtime dir, strip top dir
- Tests: all in-module #[cfg(test)]; env-mutating tests serialize on
  CONFIG_LOCK; network tests #[ignore = "network"]
- server::start / models::download need AppHandle -> manual/GUI testing only

## Files outside the repo

- ~/.config/llama-desktop/settings.json (GUI-managed)
- ~/.config/llama-desktop/runtime/ (managed llama-server, build 13368)
- ~/llama.cpp/build-sycl-f16/bin/llama-server (user custom binary)
- ~/llama.cpp/build-vulkan/bin/llama-server (alternative custom binary)