use crate::settings::get_config_dir;
use crate::types::ServerNode;
use log::{error, info};
use serde_json::Value;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::thread;

pub struct XrayManager {
    child_process: Option<Child>,
    log_sender: Option<async_channel::Sender<String>>,
}

impl XrayManager {
    pub fn new(log_sender: Option<async_channel::Sender<String>>) -> Self {
        Self {
            child_process: None,
            log_sender,
        }
    }

    pub fn find_xray_binary() -> Result<PathBuf, String> {
        let home = std::env::var("HOME").unwrap_or_default();
        let candidates = [
            PathBuf::from("/home/vptr/.local/bin/xray"),
            PathBuf::from(format!("{}/.local/bin/xray", home)),
            PathBuf::from("/usr/local/bin/xray"),
            PathBuf::from("/usr/bin/xray"),
        ];

        for path in &candidates {
            if path.exists() {
                return Ok(path.clone());
            }
        }

        if let Ok(output) = Command::new("which").arg("xray").output() {
            if output.status.success() {
                let p = String::from_utf8_lossy(&output.stdout).trim().to_string();
                if !p.is_empty() {
                    return Ok(PathBuf::from(p));
                }
            }
        }

        Err("Xray executable binary not found on the system".to_string())
    }

    pub fn find_asset_dir() -> PathBuf {
        let home = std::env::var("HOME").unwrap_or_default();
        let candidates = [
            PathBuf::from("/home/vptr/.local/bin"),
            PathBuf::from(format!("{}/.local/bin", home)),
            PathBuf::from("/usr/local/share/xray"),
            PathBuf::from("/usr/share/xray"),
        ];

        for dir in &candidates {
            if dir.join("geosite.dat").exists() && dir.join("geoip.dat").exists() {
                return dir.clone();
            }
        }

        PathBuf::from(format!("{}/.local/bin", home))
    }

    pub fn start(&mut self, node: &ServerNode, http_port: u16, socks_port: u16) -> Result<(), String> {
        self.stop();

        let xray_bin = Self::find_xray_binary()?;
        let asset_dir = Self::find_asset_dir();

        let mut config = node.raw_config.clone();
        Self::prepare_config(&mut config, http_port, socks_port);

        let config_dir = get_config_dir();
        let config_path = config_dir.join("active_config.json");
        let config_str = serde_json::to_string_pretty(&config)
            .map_err(|e| format!("Failed to serialize Xray config: {}", e))?;
        fs::write(&config_path, config_str)
            .map_err(|e| format!("Failed to write active_config.json: {}", e))?;

        info!("Starting Xray core: {:?} with config {:?}", xray_bin, config_path);

        if let Some(ref tx) = self.log_sender {
            let _ = tx.send_blocking(format!(
                "[INFO] Starting Xray core with target node: {} ({})",
                node.name,
                node.server_address.as_deref().unwrap_or("unknown")
            ));
            let _ = tx.send_blocking(format!(
                "[INFO] Local proxy configured on HTTP: 127.0.0.1:{} | SOCKS5: 127.0.0.1:{}",
                http_port, socks_port
            ));
        }

        let mut cmd = Command::new(&xray_bin);
        cmd.arg("run")
            .arg("-c")
            .arg(&config_path)
            .env("XRAY_LOCATION_ASSET", &asset_dir)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed to spawn Xray process: {}", e))?;

        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let log_tx = self.log_sender.clone();

        if let Some(stdout) = stdout {
            let tx = log_tx.clone();
            thread::spawn(move || {
                let reader = BufReader::new(stdout);
                for line in reader.lines().flatten() {
                    if let Some(ref tx) = tx {
                        let _ = tx.send_blocking(line);
                    }
                }
            });
        }

        if let Some(stderr) = stderr {
            let tx = log_tx;
            thread::spawn(move || {
                let reader = BufReader::new(stderr);
                for line in reader.lines().flatten() {
                    if let Some(ref tx) = tx {
                        let _ = tx.send_blocking(format!("[STDERR] {}", line));
                    }
                }
            });
        }

        self.child_process = Some(child);
        Ok(())
    }

    pub fn stop(&mut self) {
        if let Some(mut child) = self.child_process.take() {
            info!("Stopping Xray core process...");
            if let Some(ref tx) = self.log_sender {
                let _ = tx.send_blocking("[INFO] Stopping Xray core process...".to_string());
            }
            let _ = child.kill();
            let _ = child.wait();
            if let Some(ref tx) = self.log_sender {
                let _ = tx.send_blocking("[INFO] Xray process stopped successfully.".to_string());
            }
        }
    }

    #[allow(dead_code)]
    pub fn is_running(&mut self) -> bool {
        if let Some(ref mut child) = self.child_process {
            match child.try_wait() {
                Ok(None) => true,
                Ok(Some(status)) => {
                    info!("Xray process exited with status: {}", status);
                    if let Some(ref tx) = self.log_sender {
                        let _ = tx.send_blocking(format!("[INFO] Xray process exited with status: {}", status));
                    }
                    self.child_process = None;
                    false
                }
                Err(e) => {
                    error!("Error checking Xray process status: {}", e);
                    self.child_process = None;
                    false
                }
            }
        } else {
            false
        }
    }

    fn prepare_config(config: &mut Value, http_port: u16, socks_port: u16) {
        let inbounds = serde_json::json!([
            {
                "tag": "socks",
                "port": socks_port,
                "listen": "127.0.0.1",
                "protocol": "socks",
                "sniffing": {
                    "enabled": true,
                    "destOverride": ["http", "tls", "quic"],
                    "routeOnly": false
                },
                "settings": {
                    "auth": "noauth",
                    "udp": true
                }
            },
            {
                "tag": "http",
                "port": http_port,
                "listen": "127.0.0.1",
                "protocol": "http",
                "sniffing": {
                    "enabled": true,
                    "destOverride": ["http", "tls", "quic"],
                    "routeOnly": true
                },
                "settings": {
                    "auth": "noauth",
                    "udp": true
                }
            }
        ]);

        if let Value::Object(ref mut map) = config {
            map.insert("inbounds".to_string(), inbounds);
            if !map.contains_key("log") {
                map.insert(
                    "log".to_string(),
                    serde_json::json!({
                        "loglevel": "warning"
                    }),
                );
            }
        }
    }
}

impl Drop for XrayManager {
    fn drop(&mut self) {
        self.stop();
    }
}
