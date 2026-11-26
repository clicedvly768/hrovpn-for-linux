use crate::logger::redact_url;
use gtk4::gio;
use log::{error, info, warn};
use regex::Regex;
use std::process::Command;

pub const HIROVPN_LOGIN_URL: &str = "https://hirovpn.com/en/login";
pub const HIROVPN_ACCOUNT_URL: &str = "https://hirovpn.com/en/account";

pub fn open_in_browser(url: &str) -> Result<(), String> {
    info!(target: "auth", "Opening external browser at {}", url);

    if let Err(gio_err) = gio::AppInfo::launch_default_for_uri(url, gio::AppLaunchContext::NONE) {
        warn!(
            target: "auth",
            "gio::AppInfo::launch_default_for_uri failed ({}); falling back to xdg-open",
            gio_err
        );
        Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map_err(|e| {
                let msg = format!("Failed to open browser: {}", e);
                error!(target: "auth", "{}", msg);
                msg
            })?;
    }

    Ok(())
}

pub fn extract_subscription_from_text(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }

    if let Ok(re) = Regex::new(r#"https?://downloadhiro\.app/xray-subscription/[a-zA-Z0-9_-]+"#) {
        if let Some(m) = re.find(trimmed) {
            let found = m.as_str().to_string();
            info!(
                target: "auth",
                "Extracted HiroVPN subscription URL: {}",
                redact_url(&found)
            );
            return Some(found);
        }
    }

    if let Ok(re) = Regex::new(r#"https?://[^\s"'<>]+"#) {
        if let Some(m) = re.find(trimmed) {
            let found = m.as_str().to_string();
            info!(
                target: "auth",
                "Extracted URL from clipboard/text: {}",
                redact_url(&found)
            );
            return Some(found);
        }
    }

    if trimmed.starts_with("vless://") {
        info!(target: "auth", "Detected direct VLESS link import");
        return Some(trimmed.to_string());
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_hiro_subscription_from_text() {
        let snippet = "Your link: https://downloadhiro.app/xray-subscription/abc123_XYZ-99 (copy)";
        assert_eq!(
            extract_subscription_from_text(snippet).as_deref(),
            Some("https://downloadhiro.app/xray-subscription/abc123_XYZ-99")
        );
    }

    #[test]
    fn test_extract_generic_url_or_vless() {
        assert_eq!(
            extract_subscription_from_text("  https://example.com/sub/token  ").as_deref(),
            Some("https://example.com/sub/token")
        );
        assert!(extract_subscription_from_text("random text without link").is_none());
    }
}
