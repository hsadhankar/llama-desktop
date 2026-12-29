# llama-desktop - project state (update this file as work progresses)

Tauri v2 + Svelte 5 GUI for llama.cpp: runtime updates, HF model downloads,
llama-server launcher. Linux-first.

## How to run

```sh
export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"  # non-login shells
cd ~/llama-desktop
npm run tauri dev          # dev app
cd src-tauri && cargo test # unit tests (42, 4 network tests ignored)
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
- [x] Split GGUF shards grouped as one model (models.rs: shard_prefix/
      group_shards, LocalModel.paths/parts; UI shows "N parts" badge, delete
      removes all parts)
- [x] External server detection (external.rs: probes 8000/8080 + profile
      ports, /health + /props + /v1/models; handles router instances). Server
      page shows detected instances with Open Web UI button. Verified against
      live port-8000 router server (network test passes)
- [x] cargo test: 43 pass + 3 ignored network tests (incl. external detection)
- [x] External server details panel (ServerPage): PID + command line +
      /props config table + log tail (via /proc/<pid>/fd), get_server_details
      command
- [x] GPU-aware runtime install: detect_gpu (nvidia-smi -> cuda, lspci Intel
      -> sycl, AMD -> vulkan, else cpu), backend dropdown on Runtime page,
      .install-backend marker, current_runtime.installed_backend badge;
      pick_asset filters by backend (cuda prefers 13.x, sycl prefers fp16,
      CUDA also fetches cudart tarball); cargo test 42 pass + 4 ignored
- [x] Svelte deprecation warnings fixed (class: directives -> array syntax,
      <tr> in <tbody>, unused CSS); npm run build clean
- [x] Host GPU: Intel Arc Pro B70 (Battlemage) dGPU + AMD Radeon 610M iGPU;
      detect_gpu should report sycl
- [x] ServerPage fixes: model file is a dropdown of downloaded local models
      (listLocalModels, multi-part uses paths[0], custom path still allowed via
      the Model path field); draft config moved to shared store
      (draftProfile/loadProfileDraft/resetProfileDraft in stores.svelte.ts) so
      it survives page navigation; GPU layers number input no longer overflows
      the card (.grow min-width:0 + .row3 input width:100%)
- [x] Autostart: Settings.autostart_profile (serde-default for backward
      compat); setup hook loads settings, finds the profile, spawns
      server::start via tauri::async_runtime::spawn; failures emit
      `[llama-desktop] autostart failed: ...` on server-log. Verified
      end-to-end: app launch started Qwen3-4B on port 8090, /health OK
- [x] System tray: tauri "tray-icon" feature; src-tauri/src/tray.rs builds
      the tray in Rust (Show llama-desktop / Quit menu, left-click shows
      window). CloseRequested hides to tray only when the tray built
      successfully; tray Quit stops the managed server before app.exit(0)
      (app.exit skips destructors so kill_on_drop never runs). Verified
      live: appindicator registers, tray quit stopped the autostarted server
- [x] Chat page (src/pages/ChatPage.svelte): streams from the running
      server's OpenAI-compatible API via direct fetch (llama-server echoes
      CORS Origin headers - verified preflight), SSE parsing, abort/stop
      button, error recovery keeps partial replies, base URL auto-detected
      from running server's --port or first profile
- [x] cargo test 42 pass + npm run build clean with all three features;
      manual UI verification passed (chat streaming, tray menu,
      close-to-tray, tray quit)
- [x] Autonomous setup test: implemented as ignored E2E Rust test
      `server::tests::e2e_autonomous_setup` (run with
      `cargo test e2e_autonomous_setup -- --ignored --nocapture`)
      → Chain: `runtime::server_binary()` (managed sycl runtime) → HF search +
      `list_files("ggml-org/Qwen3.5-0.8B-GGUF")` → `download_stream`
      (Qwen3.5-0.8B-Q4_0.gguf, 563 MB, cached in /tmp/llama-desktop-e2e) →
      `build_command` on port 18765 → spawn → poll `/health` → `/v1/models` →
      kill. Passed in ~50s (42 unit tests + 5 ignored).
- [x] git repo initialized (branch main); latest commit 87d5e66 (autostart +
      system tray + chat test panel); previous: d4fd92f (custom icons),
      ec8cef5 (UI redesign + external detection + GPU-aware install)
- [x] Git identity: user.name hsadhankar, user.email
      21954654+hsadhankar@users.noreply.github.com (local config only)
- [x] Production bundle built: `npm run tauri build` (rebuilt with tray +
      autostart + chat)
      → .deb: 4.30 MiB (usr/bin/llama-desktop, desktop entry, 4 icon sizes)
      → AppImage: 85.81 MiB (portable single file)
      → .rpm: 4.30 MiB, pacman: 4.30 MiB (also built from config)
      → Paths: src-tauri/target/release/bundle/{deb,appimage,rpm,pacman}/
      → Upgrade installed app: sudo dpkg -i
      src-tauri/target/release/bundle/deb/llama-desktop_0.1.0_amd64.deb
      (apt refuses same-version reinstall)
- [x] Push to GitHub remote: public repo `hsadhankar/llama-desktop`, branch
      main (created via gh CLI)

## Key design facts

- Frontend events: `download-progress` {file, done, total}, `server-log` line
- Commands (src/lib/api.ts): get_status, start_server {profile}, stop_server,
  get_log_tail {lines}, search_hf {query}, list_hf_files {repoId},
  download_model {repoId, file}, list_local_models, delete_model {path},
  get_latest_release, get_current_runtime, detect_gpu, install_release {tag,
  backend?}, get_settings, save_settings {settings}, pick_file, detect_servers,
  get_server_details {port}
- Settings = {models_dir, runtime_mode: "managed"|"custom", custom_binary,
  profiles: Vec<Profile>, autostart_profile: String}; struct-level
  #[serde(default)] so old settings.json files load fine
- Tray is built in Rust (tray.rs), not tauri.conf.json; requires the tauri
  "tray-icon" cargo feature. Close-to-tray only when tray init succeeded.
- Chat page talks to llama-server directly from the webview (no backend
  proxy): llama-server reflects the CORS Origin header, so fetch from
  http://localhost:1420 works in dev
- Frontend state: src/lib/stores.svelte.ts exports reactive state (const, not
  let - Svelte 5 forbids reassigning exported state; mutate fields in place).
  Exported `$state` + helper functions (loadSettings/persistSettings mutate)
- CurrentRuntime = {path, version, installed_tag, installed_backend, is_custom}
- GpuInfo = {backend: "cuda"|"vulkan"|"sycl"|"cpu", description: Option<String>}
- Real release assets live under b<build> tags (latest b13368); the v1.2.0
  tag release only has nightly-tag.txt and latest_release() follows it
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
- install_release(tag, backend?): GH release by tag; pick_asset selects
  llama-<tag>-bin-ubuntu-<backend>-<arch>.tar.gz (CPU fallback for unknown
  backend, cudart tarball for cuda), tar+flate2 extract, strip top dir,
  writes .install-tag + .install-backend markers
- Tests: all in-module #[cfg(test)]; env-mutating tests serialize on
  CONFIG_LOCK; network tests #[ignore = "network"]
- server::start / models::download need AppHandle -> manual/GUI testing only

## Files outside the repo

- ~/.config/llama-desktop/settings.json (GUI-managed)
- ~/.config/llama-desktop/runtime/ (managed llama-server, build 13368)
- ~/llama.cpp/build-sycl-f16/bin/llama-server (user custom binary)
- ~/llama.cpp/build-vulkan/bin/llama-server (alternative custom binary)