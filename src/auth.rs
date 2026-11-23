use log::info;
use regex::Regex;
use reqwest::header::{HeaderMap, HeaderValue, COOKIE, SET_COOKIE, USER_AGENT};
use std::time::Duration;

const LOGIN_URL: &str = "https://hirovpn.com/en/login";
const ACCOUNT_URL: &str = "https://hirovpn.com/en/account";

const ACTION_OTP: &str = "7f94cc407da098ffa27e80177c31e6764ea6e25833";
const ACTION_SIGN_IN: &str = "7fbf347c7706fa832b31c9a4355909b49f48ac6364";

const UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36";

pub async fn send_otp_code(email: &str) -> Result<(), String> {
    let email = email.trim();
    if email.is_empty() || !email.contains('@') {
        return Err("Please enter a valid email address".to_string());
    }

    info!("Solving captcha and requesting OTP code for: {}", email);

    // 1. Automated captcha solving via our contour matching solver
    let solver_paths = [
        std::path::PathBuf::from("src/auth_solver.py"),
        std::path::PathBuf::from("/home/vptr/RustroverProjects/untitled2/src/auth_solver.py"),
    ];

    let solver_path = solver_paths.iter().find(|p| p.exists());

    if let Some(solver) = solver_path {
        let output = tokio::process::Command::new("python3")
            .arg(solver)
            .arg(email)
            .output()
            .await;

        if let Ok(out) = output {
            let stdout = String::from_utf8_lossy(&out.stdout);
            info!("Captcha solver output: {}", stdout.trim());
            if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&stdout) {
                if parsed.get("success").and_then(|s| s.as_bool()).unwrap_or(false) {
                    info!("Successfully solved captcha and sent official OTP code!");
                    return Ok(());
                } else if let Some(err) = parsed.get("error").and_then(|e| e.as_str()) {
                    info!("Solver error: {}, trying direct fallback", err);
                }
            }
        }
    }

    // 2. Fallback to direct HTTP request (otpAnalytics)
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .danger_accept_invalid_certs(true)
        .build()
        .map_err(|e| format!("Failed to create HTTP client: {}", e))?;

    let payload = serde_json::json!([
        {
            "email": email
        }
    ]);

    let resp = client
        .post(LOGIN_URL)
        .header("Next-Action", ACTION_OTP)
        .header("Content-Type", "text/plain;charset=UTF-8")
        .header(USER_AGENT, UA)
        .body(payload.to_string())
        .send()
        .await
        .map_err(|e| format!("Network error while requesting code: {}", e))?;

    let status = resp.status();
    let body = resp
        .text()
        .await
        .map_err(|e| format!("Failed to read response body: {}", e))?;

    info!("Server response to direct OTP request (status {}): {}", status, body);

    if body.contains("\"success\":true") || status.is_success() {
        Ok(())
    } else if let Some(err_msg) = extract_json_field(&body, "error") {
        Err(err_msg)
    } else if body.contains("Captcha ID is required") {
        Err("Captcha verification is required on the website. Please confirm login on hirovpn.com".to_string())
    } else {
        Err(format!("Error sending confirmation code (HTTP {}): {}", status, body))
    }
}

pub async fn verify_otp_code(email: &str, code: &str) -> Result<(String, Option<String>), String> {
    let email = email.trim();
    let code = code.trim();

    if code.len() < 4 {
        return Err("Verification code must be at least 4-6 digits".to_string());
    }

    info!("Verifying OTP code for {}: {}", email, code);

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .danger_accept_invalid_certs(true)
        .build()
        .map_err(|e| format!("Failed to create HTTP client: {}", e))?;

    let form = reqwest::multipart::Form::new()
        .text("code", code.to_string())
        .text("email", email.to_string())
        .text("isHiro", "")
        .text("isOrder", "")
        .text("isAnalitics", "");

    let resp = client
        .post(LOGIN_URL)
        .header("Next-Action", ACTION_SIGN_IN)
        .header(USER_AGENT, UA)
        .multipart(form)
        .send()
        .await
        .map_err(|e| format!("Network error during sign-in: {}", e))?;

    let headers = resp.headers().clone();
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();

    info!("Server response to signIn action (status {}): {}", status, body);

    let cookies = extract_cookies(&headers);
    if cookies.is_empty() && (body.contains("\"digest\"") || status.is_server_error()) {
        return Err("Invalid or expired verification code".to_string());
    }

    let mut discovered_sub: Option<String> = None;
    if !cookies.is_empty() {
        if let Ok(account_resp) = client
            .get(ACCOUNT_URL)
            .header(COOKIE, &cookies)
            .header(USER_AGENT, UA)
            .send()
            .await
        {
            if let Ok(account_html) = account_resp.text().await {
                discovered_sub = extract_subscription_url(&account_html);
            }
        }
    }

    Ok((cookies, discovered_sub))
}

fn extract_cookies(headers: &HeaderMap<HeaderValue>) -> String {
    let mut cookies = Vec::new();
    for val in headers.get_all(SET_COOKIE) {
        if let Ok(s) = val.to_str() {
            if let Some(cookie_pair) = s.split(';').next() {
                let trimmed = cookie_pair.trim();
                if !trimmed.is_empty() {
                    cookies.push(trimmed.to_string());
                }
            }
        }
    }
    cookies.join("; ")
}

fn extract_subscription_url(html: &str) -> Option<String> {
    let re = Regex::new(r#"https?://downloadhiro\.app/xray-subscription/[a-zA-Z0-9_-]+"#).ok()?;
    re.find(html).map(|m| m.as_str().to_string())
}

fn extract_json_field(json_str: &str, field: &str) -> Option<String> {
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(json_str) {
        if let Some(f) = val.get(field) {
            if let Some(s) = f.as_str() {
                return Some(s.to_string());
            }
        }
    }
    None
}
