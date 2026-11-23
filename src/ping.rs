use std::net::{SocketAddr, ToSocketAddrs};
use std::time::{Duration, Instant};

pub async fn ping_server(address: &str, port: u16) -> Option<u64> {
    let host_port = format!("{}:{}", address, port);
    tokio::task::spawn_blocking(move || {
        let addrs: Vec<SocketAddr> = match host_port.to_socket_addrs() {
            Ok(iter) => iter.collect(),
            Err(_) => return None,
        };

        if addrs.is_empty() {
            return None;
        }

        let timeout = Duration::from_millis(1500);
        let start = Instant::now();
        match std::net::TcpStream::connect_timeout(&addrs[0], timeout) {
            Ok(_) => {
                let duration = start.elapsed().as_millis() as u64;
                Some(duration)
            }
            Err(_) => None,
        }
    })
    .await
    .ok()?
}
