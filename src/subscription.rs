use crate::types::{ServerNode, SubscriptionData};
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use log::{info, warn};
use reqwest::header::HeaderMap;
use serde_json::Value;
use std::time::Duration;

pub async fn fetch_subscription(url: &str) -> Result<SubscriptionData, String> {
    let clean_url = sanitize_url(url);
    if clean_url.is_empty() {
        return Err("Subscription URL is empty".to_string());
    }

    info!("Requesting subscription: {}", clean_url);
    let (body, headers) = fetch_with_fallback(&clean_url).await?;

    let nodes = parse_subscription_body(&body)?;
    let (upload_bytes, download_bytes, expire_timestamp) = parse_userinfo_header(&headers);
    let announce = parse_announce_header(&headers);

    info!(
        "Subscription parsed successfully: {} nodes found, download: {} bytes, expire: {:?}",
        nodes.len(),
        download_bytes,
        expire_timestamp
    );

    Ok(SubscriptionData {
        nodes,
        upload_bytes,
        download_bytes,
        expire_timestamp,
        announce,
    })
}

pub fn sanitize_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(pos) = trimmed.find("http://").or_else(|| trimmed.find("https://")) {
        let rest = &trimmed[pos..];
        if let Some(space_pos) = rest.find(' ') {
            return rest[..space_pos].to_string();
        }
        return rest.to_string();
    }
    trimmed.to_string()
}

async fn fetch_with_fallback(primary_url: &str) -> Result<(String, HeaderMap), String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .danger_accept_invalid_certs(true)
        .build()
        .map_err(|e| format!("Failed to create HTTP client: {}", e))?;

    match do_request(&client, primary_url).await {
        Ok(res) => return Ok(res),
        Err(err) => {
            warn!("Primary request to {} failed: {}", primary_url, err);
        }
    }

    let fallback_url = if primary_url.starts_with("https://") {
        primary_url.replacen("https://", "http://", 1)
    } else if primary_url.starts_with("http://") {
        primary_url.replacen("http://", "https://", 1)
    } else {
        return Err("Unsupported URL protocol scheme".to_string());
    };

    info!("Attempting request via fallback URL: {}", fallback_url);
    do_request(&client, &fallback_url).await
}

async fn do_request(client: &reqwest::Client, url: &str) -> Result<(String, HeaderMap), String> {
    let response = client
        .get(url)
        .header("User-Agent", "v2rayN/6.23")
        .header("Accept", "application/json, text/plain, */*")
        .send()
        .await
        .map_err(|e| format!("Network error while requesting {}: {}", url, e))?;

    let status = response.status();
    if !status.is_success() {
        return Err(format!("Server returned HTTP status {}", status));
    }

    let headers = response.headers().clone();
    let text = response
        .text()
        .await
        .map_err(|e| format!("Failed to read response body: {}", e))?;

    Ok((text, headers))
}

fn parse_userinfo_header(headers: &HeaderMap) -> (u64, u64, Option<i64>) {
    let mut upload = 0u64;
    let mut download = 0u64;
    let mut expire: Option<i64> = None;

    if let Some(userinfo_val) = headers.get("subscription-userinfo") {
        if let Ok(info_str) = userinfo_val.to_str() {
            for part in info_str.split(';') {
                let mut kv = part.splitn(2, '=');
                let k = kv.next().unwrap_or("").trim();
                let v = kv.next().unwrap_or("").trim();
                match k {
                    "upload" => upload = v.parse::<u64>().unwrap_or(0),
                    "download" => download = v.parse::<u64>().unwrap_or(0),
                    "expire" => {
                        if let Ok(exp) = v.parse::<i64>() {
                            if exp > 0 {
                                expire = Some(exp);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    (upload, download, expire)
}

fn parse_announce_header(headers: &HeaderMap) -> Option<String> {
    if let Some(ann_val) = headers.get("announce") {
        if let Ok(ann_str) = ann_val.to_str() {
            let ann_trimmed = ann_str.trim();
            if let Some(stripped) = ann_trimmed.strip_prefix("base64:") {
                if let Ok(bytes) = BASE64_STANDARD.decode(stripped.as_bytes()) {
                    if let Ok(s) = String::from_utf8(bytes) {
                        return Some(s);
                    }
                }
            }
            return Some(ann_trimmed.to_string());
        }
    }
    None
}

pub fn parse_subscription_body(body: &str) -> Result<Vec<ServerNode>, String> {
    let trimmed = body.trim();

    // 1. Try directly parsing as JSON
    if let Ok(json_val) = serde_json::from_str::<Value>(trimmed) {
        if let Some(nodes) = parse_json_configs(json_val) {
            if !nodes.is_empty() {
                return Ok(nodes);
            }
        }
    }

    // 2. Try decoding as base64
    if let Ok(decoded_bytes) = BASE64_STANDARD.decode(trimmed.as_bytes()) {
        if let Ok(decoded_str) = String::from_utf8(decoded_bytes) {
            let dec_trim = decoded_str.trim();
            if let Ok(json_val) = serde_json::from_str::<Value>(dec_trim) {
                if let Some(nodes) = parse_json_configs(json_val) {
                    if !nodes.is_empty() {
                        return Ok(nodes);
                    }
                }
            }

            let nodes = parse_link_list(dec_trim);
            if !nodes.is_empty() {
                return Ok(nodes);
            }
        }
    }

    // 3. Try parsing as newline-separated links directly
    let nodes = parse_link_list(trimmed);
    if !nodes.is_empty() {
        return Ok(nodes);
    }

    Err("Failed to parse subscription format (expected HiroVPN JSON config array or base64 links)".to_string())
}

fn parse_json_configs(val: Value) -> Option<Vec<ServerNode>> {
    let array = match val {
        Value::Array(arr) => arr,
        Value::Object(map) => {
            if let Some(Value::Array(arr)) = map.get("configs").or_else(|| map.get("servers")) {
                arr.clone()
            } else {
                return None;
            }
        }
        _ => return None,
    };

    let mut nodes = Vec::new();
    for (idx, item) in array.into_iter().enumerate() {
        if !item.is_object() {
            continue;
        }

        let remarks = item
            .get("remarks")
            .and_then(|v| v.as_str())
            .unwrap_or(&format!("Server #{}", idx + 1))
            .to_string();

        let location = item
            .get("location")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        let (server_address, server_port) = extract_server_endpoint(&item);

        nodes.push(ServerNode {
            id: format!("node_{}_{}", location, idx),
            name: remarks,
            location,
            ping_ms: None,
            raw_config: item,
            server_address,
            server_port,
        });
    }

    Some(nodes)
}

fn extract_server_endpoint(config: &Value) -> (Option<String>, Option<u16>) {
    if let Some(outbounds) = config.get("outbounds").and_then(|o| o.as_array()) {
        for ob in outbounds {
            if let Some(vnext) = ob
                .get("settings")
                .and_then(|s| s.get("vnext"))
                .and_then(|v| v.as_array())
            {
                if let Some(first) = vnext.first() {
                    let addr = first
                        .get("address")
                        .and_then(|a| a.as_str())
                        .map(|s| s.to_string());
                    let port = first
                        .get("port")
                        .and_then(|p| p.as_u64())
                        .map(|p| p as u16);
                    if addr.is_some() {
                        return (addr, port);
                    }
                }
            }
        }
    }
    (None, None)
}

fn parse_link_list(content: &str) -> Vec<ServerNode> {
    let mut nodes = Vec::new();
    for (idx, line) in content.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        if line.starts_with("vless://") {
            if let Some(node) = parse_vless_uri(line, idx) {
                nodes.push(node);
            }
        }
    }
    nodes
}

fn parse_vless_uri(uri: &str, index: usize) -> Option<ServerNode> {
    let parsed_url = url::Url::parse(uri).ok()?;
    let host = parsed_url.host_str()?.to_string();
    let port = parsed_url.port().unwrap_or(443);
    let uuid = parsed_url.username().to_string();
    let fragment = parsed_url
        .fragment()
        .map(|f| urlencoding_decode(f))
        .unwrap_or_else(|| format!("VLESS {}", host));

    let pairs: std::collections::HashMap<_, _> = parsed_url.query_pairs().into_owned().collect();
    let security = pairs.get("security").cloned().unwrap_or_else(|| "none".to_string());
    let sni = pairs.get("sni").cloned().unwrap_or_default();
    let pbk = pairs.get("pbk").cloned().unwrap_or_default();
    let sid = pairs.get("sid").cloned().unwrap_or_default();
    let fp = pairs.get("fp").cloned().unwrap_or_else(|| "chrome".to_string());
    let flow = pairs.get("flow").cloned().unwrap_or_default();
    let net = pairs.get("type").cloned().unwrap_or_else(|| "tcp".to_string());

    let mut reality_settings = serde_json::json!({});
    if security == "reality" {
        reality_settings = serde_json::json!({
            "serverName": sni,
            "fingerprint": fp,
            "show": false,
            "publicKey": pbk,
            "shortId": sid
        });
    }

    let outbound = serde_json::json!({
        "protocol": "vless",
        "settings": {
            "vnext": [{
                "address": host,
                "port": port,
                "users": [{
                    "id": uuid,
                    "encryption": "none",
                    "flow": flow
                }]
            }]
        },
        "streamSettings": {
            "network": net,
            "security": security,
            "realitySettings": reality_settings
        },
        "tag": "proxy"
    });

    let config = serde_json::json!({
        "log": { "loglevel": "warning" },
        "inbounds": [
            {
                "tag": "socks",
                "port": 10808,
                "listen": "127.0.0.1",
                "protocol": "socks",
                "settings": { "auth": "noauth", "udp": true }
            },
            {
                "tag": "http",
                "port": 10809,
                "listen": "127.0.0.1",
                "protocol": "http",
                "settings": { "auth": "noauth", "udp": true }
            }
        ],
        "outbounds": [outbound, { "protocol": "freedom", "tag": "direct" }]
    });

    Some(ServerNode {
        id: format!("link_{}", index),
        name: fragment,
        location: host.clone(),
        ping_ms: None,
        raw_config: config,
        server_address: Some(host),
        server_port: Some(port),
    })
}

fn urlencoding_decode(s: &str) -> String {
    url::form_urlencoded::parse(s.as_bytes())
        .map(|(k, _)| k.into_owned())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_url() {
        let raw = "https://downloadhiro.app/xray-subscription/12345 /home/vptr/file.rs";
        assert_eq!(
            sanitize_url(raw),
            "https://downloadhiro.app/xray-subscription/12345"
        );
    }

    #[test]
    fn test_parse_vless_uri() {
        let uri = "vless://41086631-c6c0-4200-b52f-36dea3898edb@1.2.3.4:8443?security=reality&sni=apple.com&pbk=123&sid=abc&type=tcp&flow=xtls-rprx-vision#Finland%20Node";
        let node = parse_vless_uri(uri, 0).expect("failed to parse vless");
        assert_eq!(node.name, "Finland Node");
        assert_eq!(node.server_address.as_deref(), Some("1.2.3.4"));
        assert_eq!(node.server_port, Some(8443));
    }
}
