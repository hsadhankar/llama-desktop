use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, BufReader};

use crate::runtime;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    /// Path to a .gguf model file.
    pub model: String,
    pub port: u16,
    pub ctx_size: u32,
    /// -1 = let llama.cpp decide
    pub gpu_layers: i32,
    /// 0 = default
    pub threads: u32,
    /// extra CLI args, split on whitespace
    pub extra_args: String,
}

#[derive(Debug, Serialize)]
pub struct ServerStatus {
    pub running: bool,
    pub command_line: Option<String>,
    pub pid: Option<u32>,
}

#[derive(Default)]
pub struct ServerState {
    inner: Mutex<Option<Child>>,
    cmdline: Mutex<Option<String>>,
    logs: Mutex<Vec<String>>,
}

struct Child {
    child: tokio::process::Child,
    pid: u32,
}

pub fn build_command(profile: &Profile) -> Result<(PathBuf, tokio::process::Command), String> {
    let bin = runtime::server_binary()?;
    if profile.model.is_empty() {
        return Err("no model selected".into());
    }
    let mut cmd = tokio::process::Command::new(&bin);
    cmd.args(build_args(profile))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    Ok((bin, cmd))
}

fn build_args(profile: &Profile) -> Vec<String> {
    let mut args = vec![
        "-m".to_string(),
        profile.model.clone(),
        "--port".to_string(),
        profile.port.to_string(),
        "--ctx-size".to_string(),
        profile.ctx_size.to_string(),
    ];
    if profile.gpu_layers >= 0 {
        args.push("-ngl".to_string());
        args.push(profile.gpu_layers.to_string());
    }
    if profile.threads > 0 {
        args.push("-t".to_string());
        args.push(profile.threads.to_string());
    }
    args.extend(profile.extra_args.split_whitespace().map(String::from));
    args
}

pub async fn start(app: AppHandle, state: ServerStateHandle, profile: Profile) -> Result<(), String> {
    let mut guard = state.inner.lock().unwrap();
    if guard.is_some() {
        return Err("server already running; stop it first".into());
    }
    let (bin, mut cmd) = build_command(&profile)?;
    let mut cmdline = format!("{} -m {} --port {} --ctx-size {}", bin.display(), profile.model, profile.port, profile.ctx_size);
    if profile.gpu_layers >= 0 {
        cmdline.push_str(&format!(" -ngl {}", profile.gpu_layers));
    }
    if profile.threads > 0 {
        cmdline.push_str(&format!(" -t {}", profile.threads));
    }
    if !profile.extra_args.is_empty() {
        cmdline.push(' ');
        cmdline.push_str(&profile.extra_args);
    }
    let mut child = cmd.spawn().map_err(|e| format!("failed to spawn llama-server: {e}"))?;
    let pid = child.id().unwrap_or(0);

    if let Some(stdout) = child.stdout.take() {
        let st = state.clone();
        let app1 = app.clone();
        tauri::async_runtime::spawn(async move {
            pipe_logs(app1, st, stdout).await;
        });
    }
    if let Some(stderr) = child.stderr.take() {
        let st = state.clone();
        let app2 = app.clone();
        tauri::async_runtime::spawn(async move {
            pipe_logs(app2, st, stderr).await;
        });
    }

    *guard = Some(Child { child, pid });
    *state.cmdline.lock().unwrap() = Some(cmdline);
    Ok(())
}

async fn pipe_logs(app: AppHandle, state: ServerStateHandle, reader: impl tokio::io::AsyncRead + Unpin) {
    let mut lines = BufReader::new(reader).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        {
            let mut logs = state.logs.lock().unwrap();
            logs.push(line.clone());
            if logs.len() > 1000 {
                let excess = logs.len() - 1000;
                logs.drain(0..excess);
            }
        }
        let _ = app.emit("server-log", line);
    }
}

pub fn stop(state: ServerStateHandle) -> Result<(), String> {
    let mut guard = state.inner.lock().unwrap();
    match guard.as_mut() {
        None => Err("server not running".into()),
        Some(c) => {
            // kill_on_drop handles the actual kill when we drop the child
            let _ = c.child.id();
            *guard = None;
            *state.cmdline.lock().unwrap() = None;
            Ok(())
        }
    }
}

pub fn status(state: ServerStateHandle) -> ServerStatus {
    let running = state.inner.lock().unwrap().is_some();
    ServerStatus {
        running,
        command_line: state.cmdline.lock().unwrap().clone(),
        pid: state.inner.lock().unwrap().as_ref().map(|c| c.pid),
    }
}

pub fn log_tail(state: ServerStateHandle, lines: usize) -> Vec<String> {
    let logs = state.logs.lock().unwrap();
    let start = logs.len().saturating_sub(lines);
    logs[start..].to_vec()
}

pub type ServerStateHandle = std::sync::Arc<ServerState>;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config;
    use crate::testutil::{TempConfig, CONFIG_LOCK};
    use std::sync::Arc;

    // temp config with a fake custom binary so server_binary() resolves
    fn fake_env() -> (std::sync::MutexGuard<'static, ()>, TempConfig, PathBuf) {
        let lock = CONFIG_LOCK.lock().unwrap();
        let t = TempConfig::new();
        let bin = t.dir().join("llama-server");
        std::fs::write(&bin, b"").unwrap();
        config::save_settings(&config::Settings {
            runtime_mode: "custom".into(),
            custom_binary: bin.to_string_lossy().into_owned(),
            ..Default::default()
        })
        .unwrap();
        (lock, t, bin)
    }

    fn profile() -> Profile {
        Profile {
            name: "test".into(),
            model: "/models/test.gguf".into(),
            port: 8080,
            ctx_size: 4096,
            gpu_layers: -1,
            threads: 0,
            extra_args: String::new(),
        }
    }

    #[test]
    fn build_command_minimal() {
        let (_lock, _t, bin) = fake_env();
        let (b, _cmd) = build_command(&profile()).unwrap();
        assert_eq!(b, bin);
        assert_eq!(
            build_args(&profile()),
            vec!["-m", "/models/test.gguf", "--port", "8080", "--ctx-size", "4096"]
        );
    }

    #[test]
    fn build_command_full() {
        let (_lock, _t, _bin) = fake_env();
        let p = Profile {
            gpu_layers: 24,
            threads: 8,
            extra_args: "  --temp 0.9   --host 0.0.0.0 ".into(),
            ..profile()
        };
        build_command(&p).unwrap();
        assert_eq!(
            build_args(&p),
            vec![
                "-m",
                "/models/test.gguf",
                "--port",
                "8080",
                "--ctx-size",
                "4096",
                "-ngl",
                "24",
                "-t",
                "8",
                "--temp",
                "0.9",
                "--host",
                "0.0.0.0"
            ]
        );
    }

    #[test]
    fn build_command_zero_gpu_layers_is_explicit() {
        let (_lock, _t, _bin) = fake_env();
        let p = Profile { gpu_layers: 0, ..profile() };
        assert!(build_args(&p).windows(2).any(|w| w == ["-ngl", "0"]));
    }

    #[test]
    fn build_command_no_model() {
        let (_lock, _t, _bin) = fake_env();
        let p = Profile { model: String::new(), ..profile() };
        assert_eq!(build_command(&p).unwrap_err(), "no model selected");
    }

    #[test]
    fn build_command_missing_binary_checked_first() {
        let _lock = CONFIG_LOCK.lock().unwrap();
        let _t = TempConfig::new();
        config::save_settings(&config::Settings {
            runtime_mode: "custom".into(),
            custom_binary: "/does/not/exist".into(),
            ..Default::default()
        })
        .unwrap();
        // model is empty, but the binary error wins
        let err = build_command(&profile()).unwrap_err();
        assert_eq!(err, "custom binary not found: /does/not/exist");
    }

    #[test]
    fn stop_when_idle() {
        let state = Arc::new(ServerState::default());
        assert_eq!(stop(state).unwrap_err(), "server not running");
    }

    #[test]
    fn status_default() {
        let state = Arc::new(ServerState::default());
        let s = status(state);
        assert!(!s.running);
        assert!(s.command_line.is_none());
        assert!(s.pid.is_none());
    }

    #[test]
    fn log_tail_slices_last_n() {
        let state = Arc::new(ServerState::default());
        {
            let mut logs = state.logs.lock().unwrap();
            for i in 0..5 {
                logs.push(format!("line {i}"));
            }
        }
        assert_eq!(log_tail(state.clone(), 2), vec!["line 3", "line 4"]);
        assert_eq!(log_tail(state.clone(), 100).len(), 5);
        assert_eq!(log_tail(state.clone(), 0).len(), 0);
    }

    /// End-to-end test of the autonomous setup chain: resolve the runtime
    /// binary, find a small GGUF on Hugging Face, download it, spawn
    /// llama-server on a dedicated test port and wait for /health.
    ///
    /// Deliberately uses the real user config (no TempConfig) so the
    /// installed managed runtime is what gets exercised. Needs network and a
    /// one-time ~560 MB download (cached under the temp dir across runs).
    /// Run with:
    ///   cargo test e2e_autonomous_setup -- --ignored --nocapture
    #[test]
    #[ignore = "network"]
    fn e2e_autonomous_setup() {
        use crate::models;
        use std::time::{Duration, Instant};

        // Hold the lock so a concurrent env-mutating test can't redirect
        // XDG_CONFIG_HOME away from the real config mid-test.
        let _lock = CONFIG_LOCK.lock().unwrap();
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            // 1. Runtime resolution (managed runtime, else PATH fallback).
            let bin = runtime::server_binary()
                .expect("no llama-server found; install a runtime first");
            println!("using llama-server: {}", bin.display());

            // 2. Locate the model on Hugging Face.
            const REPO: &str = "ggml-org/Qwen3.5-0.8B-GGUF";
            const FILE: &str = "Qwen3.5-0.8B-Q4_0.gguf";
            let hits = models::search("Qwen3.5-0.8B").await.unwrap();
            assert!(
                hits.iter().any(|h| h.id == REPO),
                "search did not return {REPO}"
            );
            let files = models::list_files(REPO).await.unwrap();
            let target = files
                .iter()
                .find(|f| f.path.ends_with(FILE))
                .unwrap_or_else(|| panic!("{FILE} not listed in {REPO}"));
            println!("found {} ({} bytes)", target.path, target.size);

            // 3. Download to a stable temp location, reused across runs.
            let dir = std::env::temp_dir().join("llama-desktop-e2e");
            std::fs::create_dir_all(&dir).unwrap();
            let dest = dir.join(FILE);
            let cached = std::fs::metadata(&dest)
                .map(|m| m.len() == target.size)
                .unwrap_or(false);
            if cached {
                println!("reusing cached {}", dest.display());
            } else {
                use std::cell::Cell;
                let last_pct = Cell::new(0u64);
                println!("downloading {REPO}/{FILE}");
                models::download_stream(REPO, &target.path, &dest, |done, total| {
                    let pct = done * 100 / total.max(1);
                    if pct / 10 > last_pct.get() {
                        last_pct.set(pct / 10);
                        println!("  {pct}% ({done} / {total} bytes)");
                    }
                })
                .await
                .unwrap();
                assert_eq!(std::fs::metadata(&dest).unwrap().len(), target.size);
                println!("download complete");
            }

            // 4. Build the server command exactly like the app does.
            let profile = Profile {
                name: "e2e".into(),
                model: dest.to_string_lossy().into_owned(),
                port: 18765,
                ctx_size: 1024,
                gpu_layers: -1,
                threads: 0,
                extra_args: String::new(),
            };
            let (bin2, mut cmd) = build_command(&profile).unwrap();
            assert_eq!(bin2, bin);

            // 5. Spawn and drain both pipes so they can't fill up and block
            //    the server; print lines so --nocapture shows the boot log.
            fn spawn_drain(r: impl tokio::io::AsyncRead + Unpin + Send + 'static) {
                tokio::spawn(async move {
                    let mut reader = tokio::io::BufReader::new(r);
                    let mut line = String::new();
                    use tokio::io::AsyncBufReadExt;
                    loop {
                        line.clear();
                        match reader.read_line(&mut line).await {
                            Ok(0) | Err(_) => break,
                            Ok(_) => print!("{line}"),
                        }
                    }
                });
            }
            let mut child = cmd.spawn().expect("failed to spawn llama-server");
            if let Some(r) = child.stdout.take() {
                spawn_drain(r);
            }
            if let Some(r) = child.stderr.take() {
                spawn_drain(r);
            }

            // 6. Poll /health until the server reports ready.
            let client = reqwest::Client::new();
            let url = "http://127.0.0.1:18765/health";
            let deadline = Instant::now() + Duration::from_secs(180);
            loop {
                if let Ok(Some(status)) = child.try_wait() {
                    panic!("llama-server exited early: {status}");
                }
                if client.get(url).send().await.map(|r| r.status().is_success()).unwrap_or(false) {
                    break;
                }
                if Instant::now() > deadline {
                    panic!("llama-server did not report healthy within 180s");
                }
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
            println!("server healthy at {url}");

            // The OpenAI-compatible endpoint should answer too.
            let resp = client
                .get("http://127.0.0.1:18765/v1/models")
                .send()
                .await
                .unwrap();
            assert!(resp.status().is_success(), "/v1/models returned {}", resp.status());

            let _ = child.kill().await;
            let _ = child.wait().await;
            println!("e2e ok");
        });
    }
}
