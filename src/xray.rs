use crate::settings::get_config_dir;
use crate::types::{ServerNode, UiEvent};
use log::{debug, error, info, warn};
use serde_json::Value;
use std::collections::VecDeque;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

struct XrayInner {
    child_process: Mutex<Option<(u64, Child)>>,
    next_run_id: AtomicU64,
    event_tx: Option<async_channel::Sender<UiEvent>>,
}

#[derive(Clone)]
pub struct XrayManager {
    inner: Arc<XrayInner>,
}

impl XrayManager {
    pub fn new(event_tx: Option<async_channel::Sender<UiEvent>>) -> Self {
        Self {
            inner: Arc::new(XrayInner {
                child_process: Mutex::new(None),
                next_run_id: AtomicU64::new(0),
                event_tx,
            }),
        }
    }

    pub fn find_xray_binary() -> Result<PathBuf, String> {
        let mut candidates = Vec::new();
        if let Ok(home) = std::env::var("HOME") {
            if !home.trim().is_empty() {
                candidates.push(PathBuf::from(home).join(".local/bin/xray"));
            }
        }
        candidates.push(PathBuf::from("/usr/local/bin/xray"));
        candidates.push(PathBuf::from("/usr/bin/xray"));

        for path in &candidates {
            if path.is_file() {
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

        Err("Xray executable binary not found on the system (checked ~/.local/bin/xray and PATH)".to_string())
    }

    pub fn find_asset_dir() -> PathBuf {
        let mut candidates = Vec::new();
        if let Ok(home) = std::env::var("HOME") {
            if !home.trim().is_empty() {
                candidates.push(PathBuf::from(home).join(".local/bin"));
            }
        }
        candidates.push(PathBuf::from("/usr/local/share/xray"));
        candidates.push(PathBuf::from("/usr/share/xray"));

        for dir in &candidates {
            if dir.join("geosite.dat").exists() && dir.join("geoip.dat").exists() {
                return dir.clone();
            }
        }

        candidates
            .into_iter()
            .next()
            .unwrap_or_else(|| PathBuf::from("/usr/share/xray"))
    }

    pub fn start(
        &self,
        node: &ServerNode,
        http_port: u16,
        socks_port: u16,
    ) -> Result<u64, String> {
        self.stop();

        let xray_bin = Self::find_xray_binary()?;
        let asset_dir = Self::find_asset_dir();

        let mut config = node.raw_config.clone();
        if !config.is_object() {
            return Err("Invalid server configuration object".to_string());
        }
        Self::prepare_config(&mut config, http_port, socks_port);

        let config_dir = get_config_dir();
        let config_path = config_dir.join("active_config.json");
        let config_str = serde_json::to_string_pretty(&config)
            .map_err(|e| format!("Failed to serialize Xray config: {}", e))?;
        fs::write(&config_path, config_str)
            .map_err(|e| format!("Failed to write active_config.json: {}", e))?;

        let run_id = self.inner.next_run_id.fetch_add(1, Ordering::SeqCst) + 1;
        info!(
            target: "xray",
            "Starting Xray #{} for '{}' ({}:{}) via {:?} (HTTP :{}, SOCKS5 :{})",
            run_id,
            node.name,
            node.server_address.as_deref().unwrap_or("unknown"),
            node.server_port.unwrap_or(443),
            xray_bin,
            http_port,
            socks_port
        );
        debug!(target: "xray", "Asset dir={:?}, config={:?}", asset_dir, config_path);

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

        let early_errors = Arc::new(Mutex::new(VecDeque::<String>::with_capacity(8)));
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        if let Some(stdout) = stdout {
            let errors_buf = early_errors.clone();
            thread::spawn(move || {
                let reader = BufReader::new(stdout);
                for line in reader.lines().map_while(Result::ok) {
                    log_xray_line(false, &line, &errors_buf);
                }
            });
        }

        if let Some(stderr) = stderr {
            let errors_buf = early_errors.clone();
            thread::spawn(move || {
                let reader = BufReader::new(stderr);
                for line in reader.lines().map_while(Result::ok) {
                    log_xray_line(true, &line, &errors_buf);
                }
            });
        }

        // Verify Xray didn't crash immediately on startup (e.g. port bind error or bad config)
        thread::sleep(Duration::from_millis(180));
        match child.try_wait() {
            Ok(Some(status)) => {
                let captured = early_errors
                    .lock()
                    .ok()
                    .and_then(|buf| buf.back().cloned())
                    .unwrap_or_else(|| format!("exit status {}", status));
                error!(
                    target: "xray",
                    "Xray #{} terminated immediately after launch ({}): {}",
                    run_id, status, captured
                );
                return Err(format!("Xray exited immediately: {}", captured));
            }
            Ok(None) => {}
            Err(e) => {
                warn!(target: "xray", "Could not check startup state for Xray #{}: {}", run_id, e);
            }
        }

        if let Ok(mut lock) = self.inner.child_process.lock() {
            *lock = Some((run_id, child));
        }

        // Background exit monitor while connected
        let inner_weak = Arc::downgrade(&self.inner);
        thread::spawn(move || {
            loop {
                thread::sleep(Duration::from_millis(400));
                let Some(inner) = inner_weak.upgrade() else {
                    break;
                };

                let exit_status = {
                    let Ok(mut lock) = inner.child_process.lock() else {
                        break;
                    };
                    let Some((cur_id, ref mut child)) = *lock else {
                        break;
                    };
                    if cur_id != run_id {
                        break;
                    }
                    match child.try_wait() {
                        Ok(None) => None,
                        Ok(Some(status)) => {
                            *lock = None;
                            Some(format!("Process exited unexpectedly ({})", status))
                        }
                        Err(e) => {
                            *lock = None;
                            Some(format!("Process wait error: {}", e))
                        }
                    }
                };

                if let Some(reason) = exit_status {
                    error!(target: "xray", "Xray #{} stopped unexpectedly: {}", run_id, reason);
                    if let Some(ref tx) = inner.event_tx {
                        let _ = tx.send_blocking(UiEvent::XrayCrashed { run_id, reason });
                    }
                    break;
                }
            }
        });

        info!(target: "xray", "Xray #{} is running", run_id);
        Ok(run_id)
    }

    pub fn stop(&self) -> bool {
        let taken = self
            .inner
            .child_process
            .lock()
            .ok()
            .and_then(|mut lock| lock.take());

        let Some((run_id, mut child)) = taken else {
            return false;
        };

        info!(target: "xray", "Stopping Xray #{} (pid={})...", run_id, child.id());

        // Try graceful SIGTERM first
        let pid_str = child.id().to_string();
        let _ = Command::new("kill").args(["-TERM", &pid_str]).status();

        let deadline = Instant::now() + Duration::from_millis(400);
        let mut exited_cleanly = false;
        while Instant::now() < deadline {
            match child.try_wait() {
                Ok(Some(_)) => {
                    exited_cleanly = true;
                    break;
                }
                Ok(None) => thread::sleep(Duration::from_millis(25)),
                Err(_) => break,
            }
        }

        if !exited_cleanly {
            debug!(target: "xray", "Xray #{} did not exit on SIGTERM; sending SIGKILL", run_id);
            let _ = child.kill();
            let _ = child.wait();
        }

        info!(target: "xray", "Xray #{} stopped", run_id);
        true
    }

    #[allow(dead_code)]
    pub fn is_running(&self) -> bool {
        let Ok(mut lock) = self.inner.child_process.lock() else {
            return false;
        };
        if let Some((_, ref mut child)) = *lock {
            match child.try_wait() {
                Ok(None) => true,
                Ok(Some(status)) => {
                    info!(target: "xray", "Xray process exited with status: {}", status);
                    *lock = None;
                    false
                }
                Err(e) => {
                    error!(target: "xray", "Error checking Xray process status: {}", e);
                    *lock = None;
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

fn log_xray_line(is_stderr: bool, raw: &str, early_errors: &Arc<Mutex<VecDeque<String>>>) {
    let cleaned = strip_ansi(raw).trim().to_string();
    if cleaned.is_empty() {
        return;
    }

    let lc = cleaned.to_lowercase();
    if is_stderr
        || lc.contains("failed")
        || lc.contains("error")
        || lc.contains("panic")
        || lc.contains("invalid")
    {
        if let Ok(mut buf) = early_errors.lock() {
            if buf.len() >= 8 {
                buf.pop_front();
            }
            buf.push_back(cleaned.clone());
        }
        if lc.contains("[warning]") || lc.starts_with("warning") {
            warn!(target: "xray", "{}", cleaned);
        } else {
            error!(target: "xray", "{}", cleaned);
        }
    } else if lc.contains("[warning]") || lc.contains("warning:") {
        warn!(target: "xray", "{}", cleaned);
    } else {
        info!(target: "xray", "{}", cleaned);
    }
}

fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for next in chars.by_ref() {
                if ('@'..='~').contains(&next) {
                    break;
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

impl Drop for XrayManager {
    fn drop(&mut self) {
        if Arc::strong_count(&self.inner) == 1 {
            self.stop();
        }
    }
}
