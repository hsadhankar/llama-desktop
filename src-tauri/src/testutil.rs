// Test helpers shared across module test modules.
//
// Config-dependent functions resolve paths via dirs::config_dir(), which
// respects XDG_CONFIG_HOME. Tests redirect it to a temp dir. Env vars are
// process-global and tests run in parallel, so all tests that mutate env must
// hold CONFIG_LOCK for their duration.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub static CONFIG_LOCK: Mutex<()> = Mutex::new(());

/// A temp directory used as XDG_CONFIG_HOME for the duration of the guard.
pub struct TempConfig {
    dir: PathBuf,
    saved: Option<std::ffi::OsString>,
}

impl TempConfig {
    /// Caller must hold CONFIG_LOCK.
    pub fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("llama-desktop-test-{}", uuid()));
        std::fs::create_dir_all(&dir).unwrap();
        let saved = std::env::var_os("XDG_CONFIG_HOME");
        std::env::set_var("XDG_CONFIG_HOME", &dir);
        TempConfig { dir, saved }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }
}

impl Drop for TempConfig {
    fn drop(&mut self) {
        match &self.saved {
            Some(v) => std::env::set_var("XDG_CONFIG_HOME", v),
            None => std::env::remove_var("XDG_CONFIG_HOME"),
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn uuid() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let t = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    format!("{}-{}", std::process::id(), t)
}