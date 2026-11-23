use crate::types::AppConfig;
use std::fs;
use std::path::PathBuf;

pub fn get_config_dir() -> PathBuf {
    let mut dir = dirs_config_dir();
    dir.push("hirovpn");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn dirs_config_dir() -> PathBuf {
    if let Ok(config_home) = std::env::var("XDG_CONFIG_HOME") {
        PathBuf::from(config_home)
    } else if let Ok(home) = std::env::var("HOME") {
        PathBuf::from(home).join(".config")
    } else {
        PathBuf::from("./config")
    }
}

pub fn load_settings() -> AppConfig {
    let config_path = get_config_dir().join("settings.json");
    if let Ok(data) = fs::read_to_string(&config_path) {
        if let Ok(mut config) = serde_json::from_str::<AppConfig>(&data) {
            // Auto-align max_devices with current plan
            if config.max_devices < config.plan.max_devices() {
                config.max_devices = config.plan.max_devices();
                save_settings(&config);
            }
            return config;
        }
    }
    let default_config = AppConfig::default();
    save_settings(&default_config);
    default_config
}

pub fn save_settings(config: &AppConfig) {
    let config_path = get_config_dir().join("settings.json");
    if let Ok(json) = serde_json::to_string_pretty(config) {
        let _ = fs::write(config_path, json);
    }
}
