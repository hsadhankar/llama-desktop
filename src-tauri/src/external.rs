use serde::Serialize;
use serde_json::Value;
use std::time::Duration;

use crate::config;

#[derive(Debug, Clone, Serialize)]
pub struct ExternalModel {
    pub id: String,
    /// "loaded", "unloaded", etc. when the server reports it.
    pub status: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DetectedServer {
    pub port: u16,
    pub build_info: Option<String>,
    pub model_path: Option<String>,
    pub model_alias: Option<String>,
    pub models: Vec<ExternalModel>,
}

/// Probes common ports (plus profile ports) for an already-running
/// llama-server and returns the ones that answer.
pub async fn detect() -> Vec<DetectedServer> {
    let mut ports: Vec<u16> = vec![8000, 8080];
    for p in config::load_settings().profiles {
        if !ports.contains(&p.port) {
            ports.push(p.port);
        }
    }
    let probes = ports.iter().map(|&port| probe(port));
    let results = futures_util::future::join_all(probes).await;
    results.into_iter().flatten().collect()
}

async fn probe(port: u16) -> Option<DetectedServer> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_millis(500))
        .build()
        .ok()?;
    let base = format!("http://127.0.0.1:{}", port);

    let health: Value = client
        .get(format!("{}/health", base))
        .send()
        .await
        .ok()?
        .json()
        .await
        .ok()?;
    if health["status"].as_str() != Some("ok") {
        return None;
    }

    let mut build_info = None;
    let mut model_path = None;
    let mut model_alias = None;
    if let Ok(v) = client.get(format!("{}/props", base)).send().await {
        if let Ok(props) = v.json::<Value>().await {
            build_info = str_field(&props, "build_info");
            model_path = str_field(&props, "model_path");
            model_alias = str_field(&props, "model_alias");
        }
    }

    let mut models = Vec::new();
    if let Ok(v) = client.get(format!("{}/v1/models", base)).send().await {
        if let Ok(list) = v.json::<Value>().await {
            if let Some(arr) = list["data"].as_array() {
                for m in arr {
                    if let Some(id) = m["id"].as_str() {
                        models.push(ExternalModel {
                            id: id.to_string(),
                            status: m["status"].as_str().map(|s| s.to_string()),
                        });
                    }
                }
            }
        }
    }

    Some(DetectedServer {
        port,
        build_info,
        model_path,
        model_alias,
        models,
    })
}

fn str_field(v: &Value, key: &str) -> Option<String> {
    v[key]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
}

// ---- details for a detected server ----

#[derive(Debug, Clone, Serialize)]
pub struct ConfigEntry {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ServerDetails {
    pub port: u16,
    pub pid: Option<u32>,
    pub command_line: Option<String>,
    pub config: Vec<ConfigEntry>,
    pub log_tail: Option<String>,
    /// Path the server's stdout points at, when it is a readable file.
    pub log_source: Option<String>,
}

const LOG_TAIL_BYTES: u64 = 64 * 1024;

/// Full details for one detected server: process info, config from /props,
/// and a best-effort log tail (only works when stdout is a regular file).
pub async fn details(port: u16) -> Result<ServerDetails, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(2))
        .build()
        .map_err(|e| e.to_string())?;
    let base = format!("http://127.0.0.1:{}", port);

    let mut config = Vec::new();
    if let Ok(v) = client.get(format!("{}/props", base)).send().await {
        if let Ok(props) = v.json::<Value>().await {
            config = flatten_props(&props);
        }
    }

    let pid = find_pid_for_port(port);
    let command_line = pid.and_then(read_cmdline);
    let (log_tail, log_source) = pid.map(tail_stdout).unwrap_or((None, None));

    Ok(ServerDetails {
        port,
        pid,
        command_line,
        config,
        log_tail,
        log_source,
    })
}

fn flatten_props(v: &Value) -> Vec<ConfigEntry> {
    let mut out = Vec::new();
    if let Some(obj) = v.as_object() {
        for (k, val) in obj {
            let s = match val {
                Value::String(s) => s.clone(),
                Value::Null => continue,
                other => other.to_string(),
            };
            if s.is_empty() {
                continue;
            }
            // cap very long values so the table stays readable
            let s = if s.chars().count() > 200 {
                let truncated: String = s.chars().take(200).collect();
                format!("{}...", truncated)
            } else {
                s
            };
            out.push(ConfigEntry {
                key: k.clone(),
                value: s,
            });
        }
    }
    out.sort_by(|a, b| a.key.cmp(&b.key));
    out
}

/// Find the PID of the process listening on a TCP port, via /proc.
fn find_pid_for_port(port: u16) -> Option<u32> {
    let hex_port = format!("{:04X}", port);
    let mut inodes = std::collections::HashSet::new();
    for file in ["/proc/net/tcp", "/proc/net/tcp6"] {
        let Ok(content) = std::fs::read_to_string(file) else {
            continue;
        };
        for line in content.lines().skip(1) {
            let f: Vec<&str> = line.split_whitespace().collect();
            // local_address, st (0A = LISTEN), inode
            if f.len() < 10 || f[3] != "0A" {
                continue;
            }
            if f[1].rsplit(':').next() != Some(hex_port.as_str()) {
                continue;
            }
            if let Ok(inode) = f[9].parse::<u64>() {
                inodes.insert(inode);
            }
        }
    }
    if inodes.is_empty() {
        return None;
    }

    let Ok(procs) = std::fs::read_dir("/proc") else {
        return None;
    };
    for entry in procs.flatten() {
        let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        let Ok(fds) = std::fs::read_dir(entry.path().join("fd")) else {
            continue;
        };
        for fd in fds.flatten() {
            let Ok(target) = std::fs::read_link(fd.path()) else {
                continue;
            };
            let Some(rest) = target.to_str().and_then(|s| s.strip_prefix("socket:[")) else {
                continue;
            };
            if let Ok(inode) = rest.trim_end_matches(']').parse::<u64>() {
                if inodes.contains(&inode) {
                    return Some(pid);
                }
            }
        }
    }
    None
}

fn read_cmdline(pid: u32) -> Option<String> {
    let raw = std::fs::read(format!("/proc/{}/cmdline", pid)).ok()?;
    let mut parts = Vec::new();
    for arg in raw.split(|b| *b == 0) {
        if arg.is_empty() {
            continue;
        }
        let s = String::from_utf8_lossy(arg).to_string();
        if s.contains(' ') {
            parts.push(format!("\"{}\"", s));
        } else {
            parts.push(s);
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" "))
    }
}

/// Best-effort: read the last bytes of the file the process's stdout
/// points at. Returns (text, path); both None when stdout is a pipe/tty.
fn tail_stdout(pid: u32) -> (Option<String>, Option<String>) {
    let Ok(target) = std::fs::read_link(format!("/proc/{}/fd/1", pid)) else {
        return (None, None);
    };
    let path = target.to_string_lossy().to_string();
    // pipes, sockets and anon inodes are not readable as files
    if path.starts_with("pipe:") || path.starts_with("socket:") || path.starts_with("anon:") {
        return (None, None);
    }
    let Ok(meta) = std::fs::metadata(&path) else {
        return (None, None);
    };
    if !meta.is_file() {
        return (None, None);
    }
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(&path) else {
        return (None, None);
    };
    let Ok(len) = f.seek(SeekFrom::End(0)) else {
        return (None, None);
    };
    let start = len.saturating_sub(LOG_TAIL_BYTES);
    let mut buf = Vec::new();
    if f.seek(SeekFrom::Start(start)).is_err() || f.read_to_end(&mut buf).is_err() {
        return (None, None);
    }
    let mut text = String::from_utf8_lossy(&buf).to_string();
    // drop a possibly partial first line
    if start > 0 {
        if let Some(nl) = text.find('\n') {
            text.drain(..=nl);
        }
    }
    (Some(text), Some(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "network"]
    fn detect_finds_local_server() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let found = rt.block_on(detect());
        assert!(found.iter().any(|s| s.port == 8000));
    }

    #[test]
    #[ignore = "network"]
    fn details_for_local_server() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let d = rt.block_on(details(8000)).unwrap();
        // /props on the router instance always has a role
        assert!(d.config.iter().any(|c| c.key == "role"));
        // the listening process should be found via /proc (linux only)
        #[cfg(target_os = "linux")]
        {
            assert!(d.pid.is_some());
            if let Some(pid) = d.pid {
                let cmd = read_cmdline(pid).expect("cmdline");
                assert!(cmd.contains("llama-server"));
            }
        }
    }

    #[test]
    fn flatten_props_sorts_and_truncates() {
        let v = serde_json::json!({
            "zeta": "last",
            "alpha": "first",
            "nullish": null,
            "big": "x".repeat(500),
            "n": 42,
            "b": true,
            "empty": "",
        });
        let entries = flatten_props(&v);
        let keys: Vec<&str> = entries.iter().map(|e| e.key.as_str()).collect();
        assert_eq!(keys, ["alpha", "b", "big", "n", "zeta"]);
        let big = entries.iter().find(|e| e.key == "big").unwrap();
        assert!(big.value.ends_with("..."));
        assert_eq!(big.value.chars().count(), 203);
    }
}