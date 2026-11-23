use log::{info, warn};
use std::process::Command;

pub fn set_system_proxy(http_port: u16, socks_port: u16) {
    info!(
        "Enabling GNOME system proxy on HTTP: 127.0.0.1:{}, SOCKS5: 127.0.0.1:{}",
        http_port, socks_port
    );
    let http_port_str = http_port.to_string();
    let socks_port_str = socks_port.to_string();

    let commands: [(&str, &[&str]); 8] = [
        ("set", &["org.gnome.system.proxy", "mode", "'manual'"]),
        ("set", &["org.gnome.system.proxy.http", "host", "'127.0.0.1'"]),
        ("set", &["org.gnome.system.proxy.http", "port", &http_port_str]),
        ("set", &["org.gnome.system.proxy.http", "enabled", "true"]),
        ("set", &["org.gnome.system.proxy.https", "host", "'127.0.0.1'"]),
        ("set", &["org.gnome.system.proxy.https", "port", &http_port_str]),
        ("set", &["org.gnome.system.proxy.socks", "host", "'127.0.0.1'"]),
        ("set", &["org.gnome.system.proxy.socks", "port", &socks_port_str]),
    ];

    for (cmd, args) in commands {
        if let Err(e) = Command::new("gsettings").arg(cmd).args(args).status() {
            warn!("Failed to execute gsettings {} {:?}: {}", cmd, args, e);
        }
    }
}

pub fn disable_system_proxy() {
    info!("Disabling GNOME system proxy");
    let commands: [(&str, &[&str]); 2] = [
        ("set", &["org.gnome.system.proxy", "mode", "'none'"]),
        ("set", &["org.gnome.system.proxy.http", "enabled", "false"]),
    ];

    for (cmd, args) in commands {
        if let Err(e) = Command::new("gsettings").arg(cmd).args(args).status() {
            warn!("Failed to reset gsettings {} {:?}: {}", cmd, args, e);
        }
    }
}
