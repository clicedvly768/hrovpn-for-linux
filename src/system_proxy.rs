use log::{info, warn};
use std::process::Command;

fn run_gsettings(args: &[&str]) -> Result<(), String> {
    let output = Command::new("gsettings")
        .arg("set")
        .args(args)
        .output()
        .map_err(|e| format!("Failed to execute gsettings: {}", e))?;

    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(format!(
            "gsettings set {} exited with {}: {}",
            args.join(" "),
            output.status,
            if stderr.is_empty() { "unknown error" } else { &stderr }
        ))
    }
}

pub fn set_system_proxy(http_port: u16, socks_port: u16) -> Result<(), String> {
    info!(
        target: "proxy",
        "Enabling GNOME system proxy (HTTP 127.0.0.1:{}, SOCKS5 127.0.0.1:{})",
        http_port, socks_port
    );

    let http_port_str = http_port.to_string();
    let socks_port_str = socks_port.to_string();

    let entries: [&[&str]; 8] = [
        &["org.gnome.system.proxy", "mode", "'manual'"],
        &["org.gnome.system.proxy.http", "host", "'127.0.0.1'"],
        &["org.gnome.system.proxy.http", "port", &http_port_str],
        &["org.gnome.system.proxy.http", "enabled", "true"],
        &["org.gnome.system.proxy.https", "host", "'127.0.0.1'"],
        &["org.gnome.system.proxy.https", "port", &http_port_str],
        &["org.gnome.system.proxy.socks", "host", "'127.0.0.1'"],
        &["org.gnome.system.proxy.socks", "port", &socks_port_str],
    ];

    let mut last_err = None;
    for args in entries {
        if let Err(e) = run_gsettings(args) {
            warn!(target: "proxy", "{}", e);
            last_err = Some(e);
        }
    }

    if let Some(err) = last_err {
        Err(err)
    } else {
        info!(target: "proxy", "GNOME system proxy enabled");
        Ok(())
    }
}

pub fn disable_system_proxy() -> Result<(), String> {
    info!(target: "proxy", "Disabling GNOME system proxy");

    let entries: [&[&str]; 2] = [
        &["org.gnome.system.proxy", "mode", "'none'"],
        &["org.gnome.system.proxy.http", "enabled", "false"],
    ];

    let mut last_err = None;
    for args in entries {
        if let Err(e) = run_gsettings(args) {
            warn!(target: "proxy", "{}", e);
            last_err = Some(e);
        }
    }

    if let Some(err) = last_err {
        Err(err)
    } else {
        info!(target: "proxy", "GNOME system proxy disabled");
        Ok(())
    }
}
