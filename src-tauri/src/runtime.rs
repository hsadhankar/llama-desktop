use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::PathBuf;
use tauri::{AppHandle, Emitter};

use crate::config;

#[derive(Debug, Serialize)]
pub struct CurrentRuntime {
    pub version: Option<String>,
    pub path: Option<String>,
    /// Tag of the release installed by the app, if any.
    pub installed_tag: Option<String>,
    /// GPU backend of the managed install (cpu/cuda/vulkan/sycl/rocm/openvino), if any.
    pub installed_backend: Option<String>,
    /// Whether a custom binary is configured (managed updates do not apply).
    pub is_custom: bool,
}

/// GPU detection result used to pick the matching llama.cpp build.
#[derive(Debug, Serialize)]
pub struct GpuInfo {
    /// Detected backend: "cuda", "vulkan", "sycl" or "cpu".
    pub backend: &'static str,
    /// Human-readable GPU name, when one could be obtained.
    pub description: Option<String>,
}

/// Marker file written by install_release so we know which tag is installed.
fn install_tag_path() -> PathBuf {
    config::runtime_dir().join(".install-tag")
}

fn install_backend_path() -> PathBuf {
    config::runtime_dir().join(".install-backend")
}

pub fn installed_tag() -> Option<String> {
    std::fs::read_to_string(install_tag_path()).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn installed_backend() -> Option<String> {
    std::fs::read_to_string(install_backend_path()).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Detect the GPU by running nvidia-smi / lspci, and map it to a llama.cpp
/// backend: NVIDIA -> cuda, Intel -> sycl, AMD -> vulkan, otherwise cpu.
pub fn detect_gpu() -> GpuInfo {
    if let Ok(out) = std::process::Command::new("nvidia-smi")
        .args(["--query-gpu=name", "--format=csv,noheader"])
        .output()
    {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            if let Some(name) = text.lines().map(str::trim).find(|l| !l.is_empty()) {
                return GpuInfo {
                    backend: "cuda",
                    description: Some(name.to_string()),
                };
            }
        }
    }
    if let Ok(out) = std::process::Command::new("lspci").output() {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            let displays: Vec<&str> = text
                .lines()
                .filter(|l| l.contains("VGA") || l.contains("Display") || l.contains("3D"))
                .collect();
            // prefer a discrete Intel GPU (Arc) over an AMD iGPU
            if displays.iter().any(|l| l.contains("Intel")) {
                return GpuInfo {
                    backend: "sycl",
                    description: displays
                        .iter()
                        .find(|l| l.contains("Intel"))
                        .map(|l| lspci_name(l))
                        .filter(|n| !n.is_empty()),
                };
            }
            if let Some(line) = displays.iter().find(|l| l.contains("AMD") || l.contains("ATI")) {
                return GpuInfo {
                    backend: "vulkan",
                    description: Some(lspci_name(line)).filter(|n| !n.is_empty()),
                };
            }
        }
    }
    GpuInfo {
        backend: "cpu",
        description: None,
    }
}

/// Strip the "03:00.0 VGA compatible controller: " prefix from an lspci line.
fn lspci_name(line: &str) -> String {
    match line.split_once("controller: ") {
        Some((_, rest)) => rest.trim().to_string(),
        None => line.trim().to_string(),
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ReleaseInfo {
    pub tag: String,
    pub assets: Vec<String>,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
}

/// Resolve the llama-server binary to use.
pub fn server_binary() -> Result<PathBuf, String> {
    let s = config::load_settings();
    if s.runtime_mode == "custom" && !s.custom_binary.is_empty() {
        let p = PathBuf::from(&s.custom_binary);
        if p.is_file() {
            return Ok(p);
        }
        return Err(format!("custom binary not found: {}", s.custom_binary));
    }
    // managed mode: look for a binary in the runtime dir
    for cand in ["llama-server", "bin/llama-server"] {
        let p = config::runtime_dir().join(cand);
        if p.is_file() {
            return Ok(p);
        }
    }
    // fall back to a system-installed llama-server
    if let Ok(path) = which("llama-server") {
        return Ok(path);
    }
    Err("no llama-server found; download a release on the llama.cpp tab or set a custom binary in Settings".into())
}

fn which(name: &str) -> Result<PathBuf, String> {
    let path = std::env::var("PATH").unwrap_or_default();
    for dir in path.split(':') {
        let p = PathBuf::from(dir).join(name);
        if p.is_file() {
            return Ok(p);
        }
    }
    Err("not found".into())
}

pub fn current_runtime() -> CurrentRuntime {
    let is_custom = {
        let s = config::load_settings();
        s.runtime_mode == "custom" && !s.custom_binary.is_empty()
    };
    let backend = if is_custom { None } else { installed_backend() };
    match server_binary() {
        Ok(p) => CurrentRuntime {
            version: read_version(&p),
            path: Some(p.to_string_lossy().into_owned()),
            installed_tag: if is_custom { None } else { installed_tag() },
            installed_backend: backend,
            is_custom,
        },
        Err(_) => CurrentRuntime {
            version: None,
            path: None,
            installed_tag: if is_custom { None } else { installed_tag() },
            installed_backend: backend,
            is_custom,
        },
    }
}

/// Best-effort version string from `llama-server --version`.
fn read_version(bin: &PathBuf) -> Option<String> {
    let out = std::process::Command::new(bin).arg("--version").output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.lines().next().map(|l| l.to_string())
}

fn gh_client() -> reqwest::Client {
    reqwest::Client::new()
}

async fn gh_get(client: &reqwest::Client, url: &str) -> Result<reqwest::Response, String> {
    let resp = client
        .get(url)
        .header("User-Agent", "llama-desktop")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("GET {} -> HTTP {}", url, resp.status()));
    }
    Ok(resp)
}

/// The v* releases only carry nightly-tag.txt; follow it to the real build release.
pub async fn latest_release() -> Result<ReleaseInfo, String> {
    let client = gh_client();
    let latest: GhRelease = gh_get(&client, "https://api.github.com/repos/ggml-org/llama.cpp/releases/latest")
        .await?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    let has_tag_asset = latest.assets.iter().any(|a| a.name == "nightly-tag.txt");
    if !has_tag_asset {
        return Ok(ReleaseInfo {
            tag: latest.tag_name,
            assets: latest.assets.into_iter().map(|a| a.name).collect(),
        });
    }
    let url = format!(
        "https://github.com/ggml-org/llama.cpp/releases/download/{}/nightly-tag.txt",
        latest.tag_name
    );
    let tag = gh_get(&client, &url).await?.text().await.map_err(|e| e.to_string())?;
    let tag = tag.trim().to_string();
    let rel: GhRelease = gh_get(
        &client,
        &format!("https://api.github.com/repos/ggml-org/llama.cpp/releases/tags/{}", tag),
    )
    .await?
    .json()
    .await
    .map_err(|e| e.to_string())?;
    Ok(ReleaseInfo {
        tag: rel.tag_name,
        assets: rel.assets.into_iter().map(|a| a.name).collect(),
    })
}

fn ubuntu_asset_suffix() -> &'static str {
    match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        _ => "",
    }
}

/// Pick the ubuntu tarball matching `backend` from a release's asset names.
/// Falls back to the CPU build when the requested backend has no asset.
pub fn pick_asset(names: &[String], backend: &str, tag: &str) -> Option<String> {
    let suffix = ubuntu_asset_suffix();
    let pre = format!("llama-{}-bin-ubuntu-", tag);
    let cpu = format!("{}{}.tar.gz", pre, suffix);
    let candidates: Vec<&String> = names
        .iter()
        .filter(|n| n.starts_with(&pre) && n.ends_with(&format!("{}.tar.gz", suffix)))
        .filter(|n| !n.contains("s390x") && !n.contains("zdnn"))
        .collect();
    let find = |sub: &str| {
        candidates
            .iter()
            .find(|n| n.contains(sub))
            .map(|n| n.to_string())
    };
    let pick = match backend {
        "cuda" => find("cuda-13").or_else(|| find("cuda-12")),
        "vulkan" => find("vulkan"),
        "sycl" => find("sycl-fp16").or_else(|| find("sycl-fp32")),
        "rocm" => find("rocm-"),
        "openvino" => find("openvino"),
        _ => None,
    };
    Some(pick.unwrap_or(cpu))
}

/// Download the Linux tarball for `tag` (e.g. b13368) with the given GPU
/// backend (cpu/cuda/vulkan/sycl/rocm/openvino) and extract it into the
/// runtime dir. Emits "runtime-install-progress" while downloading.
pub async fn install_release(app: AppHandle, tag: &str, backend: Option<&str>) -> Result<(), String> {
    let backend = backend.unwrap_or("cpu");
    let client = gh_client();
    let rel: GhRelease = gh_get(
        &client,
        &format!("https://api.github.com/repos/ggml-org/llama.cpp/releases/tags/{}", tag),
    )
    .await?
    .json()
    .await
    .map_err(|e| e.to_string())?;
    let names: Vec<String> = rel.assets.iter().map(|a| a.name.clone()).collect();
    let asset = pick_asset(&names, backend, tag)
        .ok_or_else(|| format!("release {} has no ubuntu asset for this architecture", tag))?;
    let base = format!("https://github.com/ggml-org/llama.cpp/releases/download/{}", tag);
    let bytes = download_asset(&app, &client, &format!("{}/{}", base, asset)).await?;
    let dest = config::runtime_dir();
    extract_tar_gz(&bytes, &dest)?;
    // cuda builds need the separate cudart runtime libs
    if backend == "cuda" {
        let cudart = format!("cudart-{}", asset);
        if names.contains(&cudart) {
            let bytes = download_asset(&app, &client, &format!("{}/{}", base, cudart)).await?;
            extract_tar_gz(&bytes, &dest)?;
        }
    }
    std::fs::write(install_tag_path(), tag).map_err(|e| e.to_string())?;
    std::fs::write(install_backend_path(), backend).map_err(|e| e.to_string())?;
    let _ = app.emit("runtime-install-progress", json!({ "done": 1, "total": 1 }));
    Ok(())
}

/// Download a release asset with progress events.
async fn download_asset(app: &AppHandle, client: &reqwest::Client, url: &str) -> Result<Vec<u8>, String> {
    let resp = gh_get(client, url).await?;
    let total = resp.content_length().unwrap_or(0);
    let mut stream = resp.bytes_stream();
    let mut done: u64 = 0;
    let mut buf: Vec<u8> = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| e.to_string())?;
        done += chunk.len() as u64;
        buf.extend_from_slice(&chunk);
        let _ = app.emit("runtime-install-progress", json!({ "done": done, "total": total }));
    }
    Ok(buf)
}

/// Extract a tar.gz, stripping the single top-level directory so files land
/// directly in dest (dest/llama-server, dest/lib/, ...).
fn extract_tar_gz(bytes: &[u8], dest: &std::path::Path) -> Result<(), String> {
    let dec = flate2::read::GzDecoder::new(bytes);
    let mut archive = tar::Archive::new(dec);
    for entry in archive.entries().map_err(|e| e.to_string())? {
        let mut entry = entry.map_err(|e| e.to_string())?;
        let full = entry.path().map_err(|e| e.to_string())?.to_path_buf();
        let rel: PathBuf = full.components().skip(1).collect();
        if rel.as_os_str().is_empty() {
            continue;
        }
        let target = dest.join(&rel);
        // remove first so a running binary can be replaced (ETXTBSY on truncate)
        if target.is_file() {
            std::fs::remove_file(&target).map_err(|e| e.to_string())?;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        entry.unpack(&target).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{TempConfig, CONFIG_LOCK};
    use std::io::Write;
    use std::os::unix::fs::PermissionsExt;

    /// Save PATH and restore it on drop. Caller must hold CONFIG_LOCK.
    struct PathGuard {
        saved: Option<std::ffi::OsString>,
    }

    impl PathGuard {
        fn set(value: &str) -> Self {
            let saved = std::env::var_os("PATH");
            std::env::set_var("PATH", value);
            PathGuard { saved }
        }
        fn clear() -> Self {
            Self::set("")
        }
    }

    impl Drop for PathGuard {
        fn drop(&mut self) {
            match &self.saved {
                Some(v) => std::env::set_var("PATH", v),
                None => std::env::remove_var("PATH"),
            }
        }
    }

    fn write_exec(path: &std::path::Path, content: &str) {
        let mut f = std::fs::File::create(path).unwrap();
        f.write_all(content.as_bytes()).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn server_binary_custom_existing() {
        let _lock = CONFIG_LOCK.lock().unwrap();
        let _t = TempConfig::new();
        let bin = _t.dir().join("my-llama-server");
        std::fs::write(&bin, b"#!/bin/sh\n").unwrap();
        config::save_settings(&config::Settings {
            runtime_mode: "custom".into(),
            custom_binary: bin.to_string_lossy().into_owned(),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(server_binary().unwrap(), bin);
    }

    #[test]
    fn server_binary_custom_missing() {
        let _lock = CONFIG_LOCK.lock().unwrap();
        let _t = TempConfig::new();
        config::save_settings(&config::Settings {
            runtime_mode: "custom".into(),
            custom_binary: "/nonexistent/llama-server".into(),
            ..Default::default()
        })
        .unwrap();
        let err = server_binary().unwrap_err();
        assert_eq!(err, "custom binary not found: /nonexistent/llama-server");
    }

    #[test]
    fn server_binary_empty_custom_falls_through_to_managed() {
        let _lock = CONFIG_LOCK.lock().unwrap();
        let _t = TempConfig::new();
        let _path = PathGuard::clear();
        // custom mode with empty path behaves like managed mode
        config::save_settings(&config::Settings {
            runtime_mode: "custom".into(),
            custom_binary: String::new(),
            ..Default::default()
        })
        .unwrap();
        let err = server_binary().unwrap_err();
        assert!(err.starts_with("no llama-server found"), "got: {}", err);
    }

    #[test]
    fn server_binary_managed_precedence() {
        let _lock = CONFIG_LOCK.lock().unwrap();
        let _t = TempConfig::new();
        let _path = PathGuard::clear();
        let top = config::runtime_dir().join("llama-server");
        std::fs::write(&top, b"").unwrap();
        assert_eq!(server_binary().unwrap(), top);
    }

    #[test]
    fn server_binary_managed_bin_subdir() {
        let _lock = CONFIG_LOCK.lock().unwrap();
        let _t = TempConfig::new();
        let _path = PathGuard::clear();
        let bin = config::runtime_dir().join("bin").join("llama-server");
        std::fs::create_dir_all(bin.parent().unwrap()).unwrap();
        std::fs::write(&bin, b"").unwrap();
        assert_eq!(server_binary().unwrap(), bin);
    }

    #[test]
    fn server_binary_path_fallback() {
        let _lock = CONFIG_LOCK.lock().unwrap();
        let _t = TempConfig::new();
        let fake_bin = _t.dir().join("fakebin");
        std::fs::create_dir_all(&fake_bin).unwrap();
        let sys = fake_bin.join("llama-server");
        std::fs::write(&sys, b"").unwrap();
        let _path = PathGuard::set(fake_bin.to_str().unwrap());
        assert_eq!(server_binary().unwrap(), sys);
    }

    #[test]
    fn server_binary_not_found() {
        let _lock = CONFIG_LOCK.lock().unwrap();
        let _t = TempConfig::new();
        let _path = PathGuard::clear();
        let err = server_binary().unwrap_err();
        assert_eq!(
            err,
            "no llama-server found; download a release on the llama.cpp tab or set a custom binary in Settings"
        );
    }

    #[test]
    fn ubuntu_asset_suffix_matches_arch() {
        let expected = match std::env::consts::ARCH {
            "x86_64" => "x64",
            "aarch64" => "arm64",
            _ => "",
        };
        assert_eq!(ubuntu_asset_suffix(), expected);
    }

    fn real_assets(tag: &str) -> Vec<String> {
        [
            "-x64",
            "-cuda-12.8-x64",
            "-cuda-13.5-x64",
            "-cuda-13.5-arm64",
            "-vulkan-x64",
            "-sycl-fp16-x64",
            "-sycl-fp32-x64",
            "-openvino-2026.5.1-x64",
            "-rocm-10.0-x64",
            "-arm64",
            "-26.04-s390x",
        ]
        .iter()
        .map(|s| format!("llama-{}-bin-ubuntu{}.tar.gz", tag, s))
        .chain(std::iter::once(format!(
            "cudart-llama-{}-bin-ubuntu-cuda-13.5-x64.tar.gz",
            tag
        )))
        .collect()
    }

    #[test]
    fn pick_asset_backends() {
        // on non-x64 hosts pick_asset filters by arch suffix, so only assert
        // the cpu pick plus the exact-match behavior for the current arch
        let tag = "b13368";
        let names = real_assets(tag);
        let picked = pick_asset(&names, "cpu", tag).unwrap();
        let suffix = ubuntu_asset_suffix();
        assert_eq!(picked, format!("llama-{}-bin-ubuntu-{}.tar.gz", tag, suffix));
        // unknown backend falls back to cpu
        assert_eq!(pick_asset(&names, "tpu", tag).unwrap(), picked);
        // cuda prefers 13.x when available (x64 hosts only; arm has 13.5 too)
        if suffix == "x64" {
            assert_eq!(
                pick_asset(&names, "cuda", tag).unwrap(),
                format!("llama-{}-bin-ubuntu-cuda-13.5-x64.tar.gz", tag)
            );
            assert_eq!(
                pick_asset(&names, "vulkan", tag).unwrap(),
                format!("llama-{}-bin-ubuntu-vulkan-x64.tar.gz", tag)
            );
            assert_eq!(
                pick_asset(&names, "sycl", tag).unwrap(),
                format!("llama-{}-bin-ubuntu-sycl-fp16-x64.tar.gz", tag)
            );
        }
    }

    #[test]
    fn read_version_first_line() {
        let _lock = CONFIG_LOCK.lock().unwrap();
        let _t = TempConfig::new();
        let bin = _t.dir().join("fake-llama-server");
        write_exec(&bin, "#!/bin/sh\necho 'build 9999 extra'\n");
        let v = read_version(&bin).unwrap();
        assert_eq!(v, "build 9999 extra");
    }

    #[test]
    fn read_version_missing_binary() {
        let _lock = CONFIG_LOCK.lock().unwrap();
        let _t = TempConfig::new();
        assert!(read_version(&_t.dir().join("nope")).is_none());
    }

    #[test]
    fn current_runtime_custom_mode() {
        let _lock = CONFIG_LOCK.lock().unwrap();
        let _t = TempConfig::new();
        let bin = _t.dir().join("fake-llama-server");
        write_exec(&bin, "#!/bin/sh\necho 'fake 1.2.3'\n");
        config::save_settings(&config::Settings {
            runtime_mode: "custom".into(),
            custom_binary: bin.to_string_lossy().into_owned(),
            ..Default::default()
        })
        .unwrap();
        let rt = current_runtime();
        assert_eq!(rt.path, Some(bin.to_string_lossy().into_owned()));
        assert_eq!(rt.version.as_deref(), Some("fake 1.2.3"));
    }

    #[test]
    fn current_runtime_empty_when_none() {
        let _lock = CONFIG_LOCK.lock().unwrap();
        let _t = TempConfig::new();
        let _path = PathGuard::clear();
        let rt = current_runtime();
        assert!(rt.version.is_none());
        assert!(rt.path.is_none());
        assert!(rt.installed_tag.is_none());
        assert!(!rt.is_custom);
    }

    #[test]
    fn installed_tag_roundtrip() {
        let _lock = CONFIG_LOCK.lock().unwrap();
        let _t = TempConfig::new();
        assert_eq!(installed_tag(), None);
        std::fs::write(install_tag_path(), "b13368\n").unwrap();
        assert_eq!(installed_tag().as_deref(), Some("b13368"));
        std::fs::write(install_tag_path(), "  \n").unwrap();
        assert_eq!(installed_tag(), None);
    }

    #[test]
    fn current_runtime_custom_hides_installed_tag() {
        let _lock = CONFIG_LOCK.lock().unwrap();
        let _t = TempConfig::new();
        let bin = _t.dir().join("fake-llama-server");
        write_exec(&bin, "#!/bin/sh\necho 'fake 1.0'\n");
        config::save_settings(&config::Settings {
            runtime_mode: "custom".into(),
            custom_binary: bin.to_string_lossy().into_owned(),
            ..Default::default()
        })
        .unwrap();
        std::fs::write(install_tag_path(), "b9999").unwrap();
        let rt = current_runtime();
        assert!(rt.is_custom);
        assert!(rt.installed_tag.is_none());
    }

    #[test]
    fn extract_tar_gz_strips_top_dir() {
        let _lock = CONFIG_LOCK.lock().unwrap();
        let _t = TempConfig::new();
        let dest = _t.dir().join("dest");
        std::fs::create_dir_all(&dest).unwrap();

        // build a tar.gz in memory: topdir/llama-server + topdir/lib/x.so
        let server_data = b"fake server bytes";
        let lib_data = b"fake lib bytes";
        let mut buf = Vec::new();
        {
            let mut gz = flate2::write::GzEncoder::new(&mut buf, flate2::Compression::default());
            let mut builder = tar::Builder::new(&mut gz);
            let mut h = tar::Header::new_gnu();
            h.set_size(server_data.len() as u64);
            h.set_mode(0o755);
            builder
                .append_data(&mut h, "topdir/llama-server", &server_data[..])
                .unwrap();

            let mut h = tar::Header::new_gnu();
            h.set_size(lib_data.len() as u64);
            h.set_mode(0o644);
            builder
                .append_data(&mut h, "topdir/lib/x.so", &lib_data[..])
                .unwrap();

            builder.into_inner().unwrap();
            gz.try_finish().unwrap();
        }

        extract_tar_gz(&buf, &dest).unwrap();

        assert_eq!(std::fs::read(dest.join("llama-server")).unwrap(), server_data);
        assert_eq!(std::fs::read(dest.join("lib").join("x.so")).unwrap(), lib_data);
        assert!(!dest.join("topdir").exists());
    }

    #[test]
    fn extract_tar_gz_skips_empty_rel_paths() {
        let _lock = CONFIG_LOCK.lock().unwrap();
        let _t = TempConfig::new();
        let dest = _t.dir().join("dest");
        std::fs::create_dir_all(&dest).unwrap();

        // an entry whose path is a single component ("topdir") strips to "" and must be skipped
        let mut buf = Vec::new();
        {
            let mut gz = flate2::write::GzEncoder::new(&mut buf, flate2::Compression::default());
            let mut builder = tar::Builder::new(&mut gz);
            let mut h = tar::Header::new_gnu();
            h.set_size(1);
            builder.append_data(&mut h, "topdir", &b"x"[..]).unwrap();
            builder.into_inner().unwrap();
            gz.try_finish().unwrap();
        }

        extract_tar_gz(&buf, &dest).unwrap();
        assert_eq!(std::fs::read_dir(&dest).unwrap().count(), 0);
    }

    #[test]
    fn extract_tar_gz_invalid_gzip() {
        let _lock = CONFIG_LOCK.lock().unwrap();
        let _t = TempConfig::new();
        let dest = _t.dir().join("dest");
        std::fs::create_dir_all(&dest).unwrap();
        let err = extract_tar_gz(b"not a gzip file at all", &dest).unwrap_err();
        // error should mention gzip or the archive, just assert it is an error
        assert!(!err.is_empty());
    }
}
