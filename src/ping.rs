use log::debug;
use std::net::{SocketAddr, ToSocketAddrs};
use std::time::{Duration, Instant};

pub async fn ping_server(address: &str, port: u16) -> Option<u64> {
    let addr_owned = address.to_string();
    let host_port = format!("{}:{}", addr_owned, port);

    tokio::task::spawn_blocking(move || {
        let mut addrs: Vec<SocketAddr> = match host_port.to_socket_addrs() {
            Ok(iter) => iter.collect(),
            Err(e) => {
                debug!(target: "ping", "DNS resolution failed for {}: {}", host_port, e);
                return None;
            }
        };

        if addrs.is_empty() {
            debug!(target: "ping", "No addresses resolved for {}", host_port);
            return None;
        }

        // Prefer IPv4 endpoints first to avoid false timeouts when IPv6 routing is unavailable
        addrs.sort_by_key(|a| if a.is_ipv4() { 0 } else { 1 });

        let timeout = Duration::from_millis(1500);
        for target_addr in addrs.iter().take(4) {
            let start = Instant::now();
            match std::net::TcpStream::connect_timeout(target_addr, timeout) {
                Ok(_) => {
                    let duration = start.elapsed().as_millis().max(1) as u64;
                    debug!(target: "ping", "TCP ping {} ({}) -> {} ms", host_port, target_addr, duration);
                    return Some(duration);
                }
                Err(e) => {
                    debug!(target: "ping", "TCP ping {} ({}) failed: {}", host_port, target_addr, e);
                }
            }
        }

        None
    })
    .await
    .ok()?
}
