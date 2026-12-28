use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Settings {
    /// Directory where downloaded models live.
    pub models_dir: String,
    /// "managed" = llama.cpp runtime downloaded by the app,
    /// "custom" = user-provided binary.
    pub runtime_mode: String,
    /// Path to a user-provided llama-server binary (runtime_mode = "custom").
    pub custom_binary: String,
    /// Saved server configurations.
    pub profiles: Vec<crate::server::Profile>,
    /// Name of a profile whose server should start automatically on app
    /// launch. Empty or unknown names mean "don't autostart".
    pub autostart_profile: String,
}

pub fn app_dir() -> PathBuf {
    let dir = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("llama-desktop");
    fs::create_dir_all(&dir).ok();
    dir
}

pub fn models_dir() -> PathBuf {
    let s = load_settings();
    if s.models_dir.is_empty() {
        app_dir().join("models")
    } else {
        PathBuf::from(shellexpand(&s.models_dir))
    }
}

pub fn runtime_dir() -> PathBuf {
    let dir = app_dir().join("runtime");
    fs::create_dir_all(&dir).ok();
    dir
}

pub fn settings_path() -> PathBuf {
    app_dir().join("settings.json")
}

fn shellexpand(p: &str) -> String {
    if let Some(rest) = p.strip_prefix("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest).to_string_lossy().into_owned();
        }
    }
    p.to_string()
}

pub fn load_settings() -> Settings {
    fs::read_to_string(settings_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_settings(settings: &Settings) -> Result<(), String> {
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    fs::write(settings_path(), json).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{TempConfig, CONFIG_LOCK};

    #[test]
    fn shellexpand_home_prefix() {
        let home = dirs::home_dir().unwrap();
        let expected = home.join("foo").to_string_lossy().into_owned();
        assert_eq!(shellexpand("~/foo"), expected);
    }

    #[test]
    fn shellexpand_leaves_other_paths() {
        assert_eq!(shellexpand("/opt/models"), "/opt/models");
        assert_eq!(shellexpand("./relative"), "./relative");
        assert_eq!(shellexpand("~user/x"), "~user/x");
        // bare "~" is not expanded
        assert_eq!(shellexpand("~"), "~");
    }

    #[test]
    fn settings_roundtrip() {
        let _lock = CONFIG_LOCK.lock().unwrap();
        let _t = TempConfig::new();
        let s = Settings {
            models_dir: "~/some models".into(),
            runtime_mode: "custom".into(),
            custom_binary: "/usr/bin/llama-server".into(),
            autostart_profile: "test".into(),
            profiles: vec![crate::server::Profile {
                name: "test".into(),
                model: "/m.gguf".into(),
                port: 8080,
                ctx_size: 4096,
                gpu_layers: -1,
                threads: 0,
                extra_args: String::new(),
            }],
        };
        save_settings(&s).unwrap();
        let loaded = load_settings();
        assert_eq!(loaded.models_dir, s.models_dir);
        assert_eq!(loaded.runtime_mode, s.runtime_mode);
        assert_eq!(loaded.custom_binary, s.custom_binary);
        assert_eq!(loaded.autostart_profile, "test");
        assert_eq!(loaded.profiles.len(), 1);
        assert_eq!(loaded.profiles[0].name, "test");
    }

    #[test]
    fn load_defaults_when_missing() {
        let _lock = CONFIG_LOCK.lock().unwrap();
        let _t = TempConfig::new();
        let s = load_settings();
        assert_eq!(s.models_dir, "");
        assert_eq!(s.runtime_mode, "");
        assert_eq!(s.custom_binary, "");
    }

    #[test]
    fn load_ignores_corrupt_file() {
        let _lock = CONFIG_LOCK.lock().unwrap();
        let _t = TempConfig::new();
        fs::write(settings_path(), "not json").unwrap();
        let s = load_settings();
        assert_eq!(s.runtime_mode, "");
    }

    #[test]
    fn load_tolerates_partial_json() {
        let _lock = CONFIG_LOCK.lock().unwrap();
        let _t = TempConfig::new();
        fs::write(settings_path(), r#"{"models_dir": "/x"}"#).unwrap();
        let s = load_settings();
        assert_eq!(s.models_dir, "/x");
        assert_eq!(s.runtime_mode, ""); // serde default fills this in
    }

    #[test]
    fn models_dir_default_and_custom() {
        let _lock = CONFIG_LOCK.lock().unwrap();
        let _t = TempConfig::new();
        let default = models_dir();
        assert!(default.ends_with("llama-desktop/models"));
        assert!(default.is_absolute());

        save_settings(&Settings { models_dir: "~/my-models".into(), ..Default::default() }).unwrap();
        assert_eq!(models_dir(), dirs::home_dir().unwrap().join("my-models"));

        // absolute custom dir kept as-is
        save_settings(&Settings { models_dir: "/srv/models".into(), ..Default::default() }).unwrap();
        assert_eq!(models_dir(), PathBuf::from("/srv/models"));
    }
}
