use crate::types::AppConfig;
use log::{debug, error, info, warn};
use std::fs;
use std::path::{Path, PathBuf};

pub fn get_config_dir() -> PathBuf {
    let mut dir = dirs_config_dir();
    dir.push("hirovpn");
    if let Err(e) = fs::create_dir_all(&dir) {
        error!(target: "settings", "Failed to create config directory {:?}: {}", dir, e);
    }
    dir
}

fn dirs_config_dir() -> PathBuf {
    if let Ok(config_home) = std::env::var("XDG_CONFIG_HOME") {
        if !config_home.trim().is_empty() {
            return PathBuf::from(config_home);
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.trim().is_empty() {
            return PathBuf::from(home).join(".config");
        }
    }
    PathBuf::from("./config")
}

pub fn load_settings() -> AppConfig {
    let config_path = get_config_dir().join("settings.json");
    if !config_path.exists() {
        info!(
            target: "settings",
            "Settings file not found at {:?}; creating default configuration",
            config_path
        );
        let default_config = AppConfig::default();
        save_settings(&default_config);
        return default_config;
    }

    let data = match fs::read_to_string(&config_path) {
        Ok(d) => d,
        Err(e) => {
            error!(target: "settings", "Failed to read {:?}: {}", config_path, e);
            return AppConfig::default();
        }
    };

    match serde_json::from_str::<AppConfig>(&data) {
        Ok(mut config) => {
            let mut changed = false;
            if config.max_devices < config.plan.max_devices() {
                config.max_devices = config.plan.max_devices();
                changed = true;
            }
            if config.devices.is_empty() {
                config.devices = crate::types::default_devices();
                changed = true;
            }
            let dev_count = config.devices.len() as u32;
            if config.connected_devices != dev_count {
                config.connected_devices = dev_count;
                changed = true;
            }
            if changed {
                save_settings(&config);
            }
            info!(
                target: "settings",
                "Loaded settings (lang={:?}, plan={:?}, sys_proxy={}, http={}, socks={}, auth={}, sub={})",
                config.language,
                config.plan,
                config.enable_system_proxy,
                config.http_port,
                config.socks_port,
                config.is_authenticated,
                !config.subscription_url.trim().is_empty()
            );
            config
        }
        Err(e) => {
            error!(
                target: "settings",
                "Corrupt settings JSON in {:?}: {} (backing up to settings.json.bak)",
                config_path, e
            );
            let backup_path = config_path.with_extension("json.bak");
            if let Err(copy_err) = fs::copy(&config_path, &backup_path) {
                warn!(target: "settings", "Failed to back up corrupt settings: {}", copy_err);
            }
            let default_config = AppConfig::default();
            save_settings(&default_config);
            default_config
        }
    }
}

pub fn save_settings(config: &AppConfig) {
    let config_dir = get_config_dir();
    let config_path = config_dir.join("settings.json");
    let tmp_path = config_dir.join("settings.json.tmp");

    let json = match serde_json::to_string_pretty(config) {
        Ok(j) => j,
        Err(e) => {
            error!(target: "settings", "Failed to serialize settings: {}", e);
            return;
        }
    };

    if let Err(e) = fs::write(&tmp_path, &json) {
        error!(target: "settings", "Failed to write temporary settings file {:?}: {}", tmp_path, e);
        return;
    }

    if let Err(e) = fs::rename(&tmp_path, &config_path) {
        error!(target: "settings", "Failed to commit settings file {:?}: {}", config_path, e);
    } else {
        debug!(target: "settings", "Saved settings to {:?}", config_path);
    }
}

pub fn resolve_app_script(script_name: &str) -> Option<PathBuf> {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()));

    let mut candidates = vec![
        PathBuf::from("src").join(script_name),
        PathBuf::from("hrovpn-for-linux/src").join(script_name),
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join(script_name),
    ];

    if let Some(dir) = exe_dir {
        candidates.push(dir.join(script_name));
        candidates.push(dir.join("src").join(script_name));
        candidates.push(dir.join("../src").join(script_name));
        candidates.push(dir.join("../../src").join(script_name));
        candidates.push(dir.join("../share/hirovpn").join(script_name));
    }

    candidates.push(PathBuf::from("/usr/local/share/hirovpn").join(script_name));
    candidates.push(PathBuf::from("/usr/share/hirovpn").join(script_name));

    candidates.into_iter().find(|p| p.is_file())
}

pub fn resolve_app_icons_dir() -> Option<PathBuf> {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()));

    let mut candidates = vec![
        PathBuf::from("data/icons"),
        PathBuf::from("hrovpn-for-linux/data/icons"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data/icons"),
    ];

    if let Some(dir) = exe_dir {
        candidates.push(dir.join("../data/icons"));
        candidates.push(dir.join("../../data/icons"));
    }

    candidates
        .into_iter()
        .find(|p| Path::new(p).join("hicolor/symbolic/apps").is_dir())
}
