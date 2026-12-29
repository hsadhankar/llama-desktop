use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use tauri::{AppHandle, Emitter};

use crate::config;

#[derive(Debug, Serialize, Deserialize)]
pub struct HfModel {
    pub id: String,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub likes: u64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct HfFile {
    pub path: String,
    pub size: u64,
}

#[derive(Debug, Serialize)]
pub struct LocalModel {
    /// Path to the first part. llama-server loads a split model from this.
    pub path: String,
    /// All part paths; one entry for non-split models.
    pub paths: Vec<String>,
    pub name: String,
    /// Path relative to the models dir, excluding the file name.
    /// Empty for files in the top level.
    pub dir: String,
    /// Number of split parts.
    pub parts: usize,
    pub size_bytes: u64,
}

pub async fn search(query: &str) -> Result<Vec<HfModel>, String> {
    let client = reqwest::Client::new();
    let url = format!(
        "https://huggingface.co/api/models?search={}&filter=gguf&sort=downloads&direction=-1&limit=20",
        urlencoding::encode(query)
    );
    // /api/models returns a JSON array; id/downloads/likes match HfModel
    let models: Vec<HfModel> = client
        .get(&url)
        .header("User-Agent", "llama-desktop")
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    Ok(models)
}

pub async fn list_files(repo_id: &str) -> Result<Vec<HfFile>, String> {
    let client = reqwest::Client::new();
    // encode each segment so "/" stays literal
    let encoded = repo_id
        .split('/')
        .map(urlencoding::encode)
        .collect::<Vec<_>>()
        .join("/");
    let url = format!(
        "https://huggingface.co/api/models/{}/tree/main?recursive=true",
        encoded
    );
    let v: Vec<Value> = client
        .get(&url)
        .header("User-Agent", "llama-desktop")
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    Ok(v.iter()
        .filter(|f| f["type"] == "file")
        .filter_map(|f| {
            Some(HfFile {
                path: f["path"].as_str()?.to_string(),
                size: f["size"].as_u64()?,
            })
        })
        .filter(|f| f.path.ends_with(".gguf"))
        .collect())
}

pub async fn download(app: AppHandle, repo_id: &str, file: &str) -> Result<PathBuf, String> {
    let dir = config::models_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let dest = dir.join(file.replace('/', "__"));
    let fname = dest
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    download_stream(repo_id, file, &dest, move |done, total| {
        let _ = app.emit("download-progress", json!({
            "file": fname, "done": done, "total": total,
        }));
    })
    .await
}

/// Streaming download core, split from the Tauri event emission (same reason
/// as the build_args/build_command split) so tests can call it without an
/// AppHandle. `on_progress` receives (bytes done, total bytes) per chunk.
pub async fn download_stream(
    repo_id: &str,
    file: &str,
    dest: &std::path::Path,
    mut on_progress: impl FnMut(u64, u64),
) -> Result<PathBuf, String> {
    let url = format!(
        "https://huggingface.co/{}/resolve/main/{}",
        repo_id, file
    );

    let client = reqwest::Client::new();
    let resp = client
        .get(&url)
        .header("User-Agent", "llama-desktop")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let total = resp.content_length().unwrap_or(0);

    let mut stream = resp.bytes_stream();
    let mut done: u64 = 0;
    let mut f = std::fs::File::create(dest).map_err(|e| e.to_string())?;
    use std::io::Write;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| e.to_string())?;
        f.write_all(&chunk).map_err(|e| e.to_string())?;
        done += chunk.len() as u64;
        on_progress(done, total);
    }
    Ok(dest.to_path_buf())
}

const MAX_SCAN_DEPTH: usize = 4;

pub fn list_local() -> Result<Vec<LocalModel>, String> {
    let dir = config::models_dir();
    let mut files = Vec::new();
    if dir.is_dir() {
        walk(&dir, &dir, 0, &mut files)?;
    }
    Ok(group_shards(files))
}

fn walk(root: &std::path::Path, dir: &std::path::Path, depth: usize, out: &mut Vec<LocalModel>) -> Result<(), String> {
    if depth > MAX_SCAN_DEPTH {
        return Ok(());
    }
    let entries = std::fs::read_dir(dir).map_err(|e| e.to_string())?;
    for e in entries.flatten() {
        let p = e.path();
        let ft = e.file_type().map_err(|e| e.to_string())?;
        if ft.is_dir() {
            // skip hidden dirs like .cache
            let hidden = e.file_name().to_string_lossy().starts_with('.');
            if !hidden {
                walk(root, &p, depth + 1, out)?;
            }
        } else if p.extension().map(|x| x == "gguf").unwrap_or(false) {
            let rel = p.parent().map(|d| d.strip_prefix(root).unwrap_or(d));
            let path = p.to_string_lossy().into_owned();
            out.push(LocalModel {
                name: e.file_name().to_string_lossy().into_owned(),
                dir: rel.map(|r| r.to_string_lossy().into_owned()).unwrap_or_default(),
                path: path.clone(),
                paths: vec![path],
                parts: 1,
                size_bytes: e.metadata().map_err(|e| e.to_string())?.len(),
            });
        }
    }
    Ok(())
}

// Returns Some(base) when the name looks like <base>-NNNNN-of-MMMMM.gguf
// with the digit runs having the same length, e.g. "model" for
// "model-00001-of-00002.gguf".
fn shard_prefix(file_name: &str) -> Option<String> {
    let stem = file_name.strip_suffix(".gguf")?;
    let (head, total) = stem.split_once("-of-")?;
    if !is_digits(total) {
        return None;
    }
    let (base, index) = head.rsplit_once('-')?;
    if is_digits(index) && index.len() == total.len() {
        Some(base.to_string())
    } else {
        None
    }
}

fn is_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

// Merges split GGUF files (-00001-of-00002.gguf etc.) into one entry per model.
fn group_shards(models: Vec<LocalModel>) -> Vec<LocalModel> {
    use std::collections::BTreeMap;
    let mut groups: BTreeMap<(String, String), Vec<LocalModel>> = BTreeMap::new();
    let mut out = Vec::new();
    for m in models {
        match shard_prefix(&m.name) {
            Some(prefix) => groups.entry((m.dir.clone(), prefix)).or_default().push(m),
            None => out.push(m),
        }
    }
    for ((_, prefix), mut members) in groups {
        if members.len() == 1 {
            out.push(members.pop().unwrap());
            continue;
        }
        members.sort_by(|a, b| a.path.cmp(&b.path));
        let size_bytes = members.iter().map(|m| m.size_bytes).sum();
        let paths: Vec<String> = members.iter().map(|m| m.path.clone()).collect();
        out.push(LocalModel {
            path: paths[0].clone(),
            name: prefix,
            dir: members[0].dir.clone(),
            parts: members.len(),
            size_bytes,
            paths,
        });
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

pub fn delete_local(path: &str) -> Result<(), String> {
    let dir = config::models_dir();
    let p = PathBuf::from(path);
    // safety: only delete inside the models dir
    if !p.starts_with(&dir) {
        return Err("refusing to delete outside models dir".into());
    }
    std::fs::remove_file(&p).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{TempConfig, CONFIG_LOCK};

    #[test]
    fn list_local_empty_when_dir_missing() {
        let _lock = CONFIG_LOCK.lock().unwrap();
        let _t = TempConfig::new();
        // models dir does not exist yet
        let out = list_local().unwrap();
        assert!(out.is_empty());
    }

    #[test]
    fn list_local_filters_and_sorts() {
        let _lock = CONFIG_LOCK.lock().unwrap();
        let _t = TempConfig::new();
        let dir = config::models_dir();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("b.gguf"), b"bb").unwrap();
        std::fs::write(dir.join("a.gguf"), b"a").unwrap();
        std::fs::write(dir.join("notes.txt"), b"x").unwrap();
        let out = list_local().unwrap();
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].name, "a.gguf");
        assert_eq!(out[0].size_bytes, 1);
        assert_eq!(out[1].name, "b.gguf");
        assert_eq!(out[1].size_bytes, 2);
        assert_eq!(out[0].dir, "");
    }

    #[test]
    fn list_local_finds_nested_ggufs() {
        let _lock = CONFIG_LOCK.lock().unwrap();
        let _t = TempConfig::new();
        let dir = config::models_dir();
        let nested = dir.join("Qwen4-35B").join("parts");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(nested.join("model-00001-of-00002.gguf"), b"part1").unwrap();
        std::fs::write(nested.join("model-00002-of-00002.gguf"), b"part2").unwrap();
        std::fs::write(dir.join("top.gguf"), b"t").unwrap();
        // hidden dirs are skipped
        let hidden = dir.join(".hidden");
        std::fs::create_dir_all(&hidden).unwrap();
        std::fs::write(hidden.join("secret.gguf"), b"s").unwrap();
        let out = list_local().unwrap();
        // the two shards are one entry, plus top.gguf
        assert_eq!(out.len(), 2);
        let names: Vec<&str> = out.iter().map(|m| m.name.as_str()).collect();
        assert!(names.contains(&"model"));
        assert!(names.contains(&"top.gguf"));
        assert!(!names.contains(&"secret.gguf"));
        let t = out.iter().find(|m| m.name == "top.gguf").unwrap();
        assert_eq!(t.dir, "");
        assert_eq!(t.parts, 1);
        let m = out.iter().find(|m| m.name == "model").unwrap();
        assert_eq!(m.dir, "Qwen4-35B/parts");
        assert_eq!(m.parts, 2);
        assert_eq!(m.size_bytes, 10);
        assert_eq!(m.paths.len(), 2);
        assert!(m.path.ends_with("model-00001-of-00002.gguf"));
    }

    #[test]
    fn shard_prefix_detection() {
        assert_eq!(shard_prefix("model-00001-of-00002.gguf").as_deref(), Some("model"));
        assert_eq!(
            shard_prefix("Qwen4-35B-A3B-UD-Q4_K_M-00001-of-00002.gguf").as_deref(),
            Some("Qwen4-35B-A3B-UD-Q4_K_M")
        );
        assert_eq!(shard_prefix("plain.gguf"), None);
        // digit runs must have equal length
        assert_eq!(shard_prefix("m-1-of-00002.gguf"), None);
        assert_eq!(shard_prefix("m-00001-of-2.gguf"), None);
        // non-digit parts
        assert_eq!(shard_prefix("m-x-of-y.gguf"), None);
        assert_eq!(shard_prefix("m-of-00002.gguf"), None);
    }

    #[test]
    fn list_local_skips_deep_dirs() {
        let _lock = CONFIG_LOCK.lock().unwrap();
        let _t = TempConfig::new();
        let dir = config::models_dir();
        let mut deep = dir.clone();
        for i in 0..MAX_SCAN_DEPTH + 2 {
            deep = deep.join(format!("d{}", i));
        }
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::write(deep.join("x.gguf"), b"x").unwrap();
        let out = list_local().unwrap();
        assert!(out.is_empty());
    }

    #[test]
    fn delete_local_inside_dir() {
        let _lock = CONFIG_LOCK.lock().unwrap();
        let _t = TempConfig::new();
        let dir = config::models_dir();
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("m.gguf");
        std::fs::write(&f, b"x").unwrap();
        delete_local(f.to_str().unwrap()).unwrap();
        assert!(!f.exists());
    }

    #[test]
    fn delete_local_outside_dir() {
        let _lock = CONFIG_LOCK.lock().unwrap();
        let _t = TempConfig::new();
        // absolute path elsewhere
        assert_eq!(delete_local("/etc/passwd").unwrap_err(), "refusing to delete outside models dir");
        // relative path never starts with the absolute models dir
        assert_eq!(delete_local("x.gguf").unwrap_err(), "refusing to delete outside models dir");
    }

    #[test]
    fn delete_local_missing_file() {
        let _lock = CONFIG_LOCK.lock().unwrap();
        let _t = TempConfig::new();
        let dir = config::models_dir();
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("nope.gguf");
        assert!(!delete_local(f.to_str().unwrap()).is_ok());
    }

    #[test]
    #[ignore = "network"]
    fn search_returns_hits() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let hits = rt.block_on(search("qwen3")).unwrap();
        assert!(!hits.is_empty());
        assert!(hits.iter().all(|h| !h.id.is_empty()));
    }

    #[test]
    #[ignore = "network"]
    fn list_files_gguf_only() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let files = rt.block_on(list_files("ggml-org/gemma-3-1b-it-GGUF")).unwrap();
        assert!(!files.is_empty());
        assert!(files.iter().all(|f| f.path.ends_with(".gguf")));
        assert!(files.iter().all(|f| f.size > 0));
    }
}
