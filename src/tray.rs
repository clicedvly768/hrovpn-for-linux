use log::{error, info};
use std::io::Write;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};

pub struct TrayManager {
    child: Arc<Mutex<Option<(Child, ChildStdin)>>>,
}

impl TrayManager {
    pub fn new() -> Self {
        let child_arc = Arc::new(Mutex::new(None));
        let manager = Self {
            child: child_arc.clone(),
        };

        // Resolve path to src/tray_service.py
        let script_path = std::env::current_exe()
            .unwrap_or_default()
            .parent()
            .unwrap_or(std::path::Path::new("."))
            .to_path_buf();

        let possible_paths = [
            std::path::PathBuf::from("./src/tray_service.py"),
            script_path.join("../src/tray_service.py"),
            script_path.join("src/tray_service.py"),
            script_path.join("../../src/tray_service.py"),
            std::path::PathBuf::from("/home/vptr/RustroverProjects/untitled2/src/tray_service.py"),
        ];

        let script = possible_paths
            .into_iter()
            .find(|p| p.exists())
            .unwrap_or_else(|| std::path::PathBuf::from("src/tray_service.py"));

        info!("Starting HiroVPN Tray Service with script: {:?}", script);

        match Command::new("python3")
            .arg(&script)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
        {
            Ok(mut child) => {
                if let Some(stdin) = child.stdin.take() {
                    let mut lock = child_arc.lock().unwrap();
                    *lock = Some((child, stdin));
                    info!("HiroVPN System Tray service spawned successfully");
                }
            }
            Err(e) => {
                error!("Failed to spawn HiroVPN System Tray service: {}", e);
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
                let _ = stdin.write_all(status_str.as_bytes());
                let _ = stdin.flush();
            }
        }
    }

    pub fn stop(&self) {
        if let Ok(mut lock) = self.child.lock() {
            if let Some((mut child, mut stdin)) = lock.take() {
                let _ = stdin.write_all(b"QUIT\n");
                let _ = stdin.flush();
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}

impl Drop for TrayManager {
    fn drop(&mut self) {
        self.stop();
    }
}
