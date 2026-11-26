use crate::settings::{resolve_app_icons_dir, resolve_app_script};
use crate::types::UiEvent;
use log::{debug, error, info, warn};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub struct TrayManager {
    child: Arc<Mutex<Option<(Child, ChildStdin)>>>,
}

impl TrayManager {
    pub fn new(event_tx: Option<async_channel::Sender<UiEvent>>) -> Self {
        let child_arc = Arc::new(Mutex::new(None));
        let manager = Self {
            child: child_arc.clone(),
        };

        let Some(script) = resolve_app_script("tray_service.py") else {
            warn!(target: "tray", "tray_service.py not found; system tray indicator disabled");
            return manager;
        };

        let mut cmd = Command::new("python3");
        cmd.arg(&script)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        if let Some(icons_dir) = resolve_app_icons_dir() {
            debug!(target: "tray", "Using local icon theme path: {:?}", icons_dir);
            cmd.env("HIROVPN_ICON_THEME_PATH", icons_dir);
        }

        info!(target: "tray", "Launching tray indicator service: {:?}", script);

        match cmd.spawn() {
            Ok(mut child) => {
                let stdout = child.stdout.take();
                let stderr = child.stderr.take();
                let stdin = child.stdin.take();

                if let Some(stdin) = stdin {
                    if let Ok(mut lock) = child_arc.lock() {
                        *lock = Some((child, stdin));
                    }
                } else {
                    warn!(target: "tray", "Tray child spawned without stdin pipe");
                    let _ = child.kill();
                    let _ = child.wait();
                    return manager;
                }

                if let Some(stdout) = stdout {
                    let tx = event_tx.clone();
                    thread::spawn(move || {
                        let reader = BufReader::new(stdout);
                        for line in reader.lines().map_while(Result::ok) {
                            let cmd = line.trim();
                            match cmd {
                                "READY" => {
                                    info!(target: "tray", "D-Bus StatusNotifierItem service ready");
                                }
                                "ACTION:ACTIVATE" => {
                                    info!(target: "tray", "Tray icon activated (raise window)");
                                    if let Some(ref tx) = tx {
                                        let _ = tx.send_blocking(UiEvent::TrayActivate);
                                    }
                                }
                                "ACTION:TOGGLE" => {
                                    info!(target: "tray", "Tray secondary action (toggle VPN)");
                                    if let Some(ref tx) = tx {
                                        let _ = tx.send_blocking(UiEvent::TrayToggle);
                                    }
                                }
                                other if !other.is_empty() => {
                                    debug!(target: "tray", "Tray event: {}", other);
                                }
                                _ => {}
                            }
                        }
                    });
                }

                if let Some(stderr) = stderr {
                    thread::spawn(move || {
                        let reader = BufReader::new(stderr);
                        for line in reader.lines().map_while(Result::ok) {
                            let trimmed = line.trim();
                            if !trimmed.is_empty() {
                                warn!(target: "tray", "{}", trimmed);
                            }
                        }
                    });
                }
            }
            Err(e) => {
                error!(target: "tray", "Failed to spawn tray service: {}", e);
            }
        }

        manager
    }

    pub fn set_status(&self, connected: bool) {
        let status_str = if connected {
            "STATUS connected\n"
        } else {
            "STATUS disconnected\n"
        };

        if let Ok(mut lock) = self.child.lock() {
            if let Some((_, ref mut stdin)) = *lock {
                if let Err(e) = stdin.write_all(status_str.as_bytes()).and_then(|_| stdin.flush()) {
                    warn!(target: "tray", "Failed to update tray status: {}", e);
                } else {
                    debug!(
                        target: "tray",
                        "Tray icon updated -> {}",
                        if connected { "connected" } else { "disconnected" }
                    );
                }
            }
        }
    }

    pub fn stop(&self) {
        let taken = self.child.lock().ok().and_then(|mut lock| lock.take());
        let Some((mut child, mut stdin)) = taken else {
            return;
        };

        debug!(target: "tray", "Stopping tray indicator service");
        let _ = stdin.write_all(b"QUIT\n");
        let _ = stdin.flush();
        drop(stdin);

        let deadline = Instant::now() + Duration::from_millis(350);
        loop {
            match child.try_wait() {
                Ok(Some(_)) => return,
                Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(25)),
                _ => break,
            }
        }

        let _ = child.kill();
        let _ = child.wait();
    }
}

impl Drop for TrayManager {
    fn drop(&mut self) {
        self.stop();
    }
}
