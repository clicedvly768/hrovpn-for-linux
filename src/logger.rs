use chrono::Local;
use log::{Level, LevelFilter, Log, Metadata, Record};
use std::collections::VecDeque;
use std::io::{IsTerminal, Write};
use std::sync::{Mutex, OnceLock};

const MAX_BUFFERED_LOGS: usize = 500;
pub const MAX_UI_LOG_LINES: i32 = 2000;

const APP_TARGETS: &[&str] = &[
    "hirovpn",
    "app",
    "ui",
    "auth",
    "subscription",
    "xray",
    "tray",
    "proxy",
    "settings",
    "ping",
];

struct LoggerState {
    ui_sender: Option<async_channel::Sender<String>>,
    backlog: VecDeque<String>,
}

static LOGGER_STATE: OnceLock<Mutex<LoggerState>> = OnceLock::new();
static WRITE_LOCK: Mutex<()> = Mutex::new(());
static LOGGER_INSTANCE: OnceLock<UnifiedLogger> = OnceLock::new();

fn state_mutex() -> &'static Mutex<LoggerState> {
    LOGGER_STATE.get_or_init(|| {
        Mutex::new(LoggerState {
            ui_sender: None,
            backlog: VecDeque::with_capacity(MAX_BUFFERED_LOGS),
        })
    })
}

struct LogFilter {
    default_level: LevelFilter,
    rules: Vec<(String, LevelFilter)>,
}

impl LogFilter {
    fn from_spec(spec: &str) -> Self {
        let mut default_level = LevelFilter::Warn;
        let mut rules = Vec::new();

        for part in spec.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            if let Some((target, lvl)) = part.split_once('=') {
                if let Some(filter) = parse_level_filter(lvl) {
                    rules.push((target.trim().to_string(), filter));
                }
            } else if let Some(filter) = parse_level_filter(part) {
                default_level = filter;
            }
        }

        // Longest prefixes first so specific rules win over broad prefixes
        rules.sort_by_key(|a| std::cmp::Reverse(a.0.len()));

        Self {
            default_level,
            rules,
        }
    }

    fn default_client() -> Self {
        let mut rules = Vec::with_capacity(APP_TARGETS.len());
        for &target in APP_TARGETS {
            rules.push((target.to_string(), LevelFilter::Info));
        }
        Self {
            default_level: LevelFilter::Warn,
            rules,
        }
    }

    fn allows(&self, target: &str, level: Level) -> bool {
        for (prefix, limit) in &self.rules {
            if target == prefix
                || target
                    .strip_prefix(prefix)
                    .is_some_and(|rest| rest.starts_with("::"))
            {
                return level <= *limit;
            }
        }
        level <= self.default_level
    }
}

fn parse_level_filter(s: &str) -> Option<LevelFilter> {
    match s.trim().to_ascii_lowercase().as_str() {
        "off" => Some(LevelFilter::Off),
        "error" => Some(LevelFilter::Error),
        "warn" | "warning" => Some(LevelFilter::Warn),
        "info" => Some(LevelFilter::Info),
        "debug" => Some(LevelFilter::Debug),
        "trace" => Some(LevelFilter::Trace),
        _ => None,
    }
}

pub struct UnifiedLogger {
    filter: LogFilter,
}

impl UnifiedLogger {
    fn new() -> Self {
        let filter = match std::env::var("RUST_LOG") {
            Ok(spec) if !spec.trim().is_empty() => LogFilter::from_spec(&spec),
            _ => LogFilter::default_client(),
        };
        Self { filter }
    }

    fn format_target(target: &str) -> &str {
        target
            .strip_prefix("hirovpn::")
            .unwrap_or(if target == "hirovpn" { "app" } else { target })
    }

    fn level_color(level: Level) -> &'static str {
        match level {
            Level::Error => "\x1b[31;1m",
            Level::Warn => "\x1b[33;1m",
            Level::Info => "\x1b[32m",
            Level::Debug => "\x1b[36m",
            Level::Trace => "\x1b[90m",
        }
    }
}

impl Log for UnifiedLogger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        self.filter.allows(metadata.target(), metadata.level())
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }

        let timestamp = Local::now().format("%H:%M:%S%.3f");
        let level = record.level();
        let tag = Self::format_target(record.target());
        let msg = record.args().to_string();

        let plain_line = format!("[{}] [{:<5}] [{}] {}", timestamp, level, tag, msg);

        {
            let _guard = WRITE_LOCK.lock().ok();
            let mut stderr = std::io::stderr();
            if stderr.is_terminal() {
                let color = Self::level_color(level);
                let _ = writeln!(
                    stderr,
                    "\x1b[90m[{}]\x1b[0m {}[{:<5}]\x1b[0m \x1b[34m[{}]\x1b[0m {}",
                    timestamp, color, level, tag, msg
                );
            } else {
                let _ = writeln!(stderr, "{}", plain_line);
            }
        }

        if let Ok(mut st) = state_mutex().lock() {
            if let Some(ref sender) = st.ui_sender {
                if sender.try_send(plain_line.clone()).is_err() {
                    st.ui_sender = None;
                } else {
                    return;
                }
            }

            if st.backlog.len() >= MAX_BUFFERED_LOGS {
                st.backlog.pop_front();
            }
            st.backlog.push_back(plain_line);
        }
    }

    fn flush(&self) {
        let _ = std::io::stderr().flush();
    }
}

pub fn init() {
    let logger = LOGGER_INSTANCE.get_or_init(UnifiedLogger::new);
    if log::set_logger(logger).is_ok() {
        log::set_max_level(LevelFilter::Trace);
    }
}

pub fn attach_ui_sender(sender: async_channel::Sender<String>) {
    if let Ok(mut st) = state_mutex().lock() {
        while let Some(line) = st.backlog.pop_front() {
            if sender.try_send(line).is_err() {
                return;
            }
        }
        st.ui_sender = Some(sender);
    }
}

pub fn detach_ui_sender() {
    if let Ok(mut st) = state_mutex().lock() {
        st.ui_sender = None;
    }
}

pub fn mask_secret(value: &str) -> String {
    let chars: Vec<char> = value.trim().chars().collect();
    if chars.len() <= 4 {
        "***".to_string()
    } else {
        let head: String = chars.iter().take(2).collect();
        let tail: String = chars.iter().skip(chars.len() - 2).collect();
        format!("{}***{}", head, tail)
    }
}

pub fn redact_url(raw: &str) -> String {
    let trimmed = raw.trim();
    match url::Url::parse(trimmed) {
        Ok(parsed) => {
            let scheme = parsed.scheme();
            let host = parsed.host_str().unwrap_or("unknown");
            let port_part = parsed
                .port()
                .map(|p| format!(":{}", p))
                .unwrap_or_default();
            let segments: Vec<&str> = parsed
                .path_segments()
                .map(|s| s.filter(|seg| !seg.is_empty()).collect())
                .unwrap_or_default();

            let redacted_path = if segments.is_empty() {
                String::new()
            } else if segments.len() == 1 {
                format!("/{}", mask_secret(segments[0]))
            } else {
                let prefix = &segments[..segments.len() - 1];
                let last = mask_secret(segments[segments.len() - 1]);
                format!("/{}/{}", prefix.join("/"), last)
            };

            let query_part = if parsed.query().is_some() {
                "?***"
            } else {
                ""
            };

            format!("{}://{}{}{}{}", scheme, host, port_part, redacted_path, query_part)
        }
        Err(_) => mask_secret(trimmed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_redact_url() {
        let url = "https://downloadhiro.app/xray-subscription/1234567890abcdef?token=secret";
        assert_eq!(
            redact_url(url),
            "https://downloadhiro.app/xray-subscription/12***ef?***"
        );
    }

    #[test]
    fn test_mask_secret() {
        assert_eq!(mask_secret("abc"), "***");
        assert_eq!(mask_secret("abcdefgh"), "ab***gh");
    }

    #[test]
    fn test_log_filter() {
        let default = LogFilter::default_client();
        assert!(default.allows("xray", Level::Info));
        assert!(!default.allows("xray", Level::Debug));
        assert!(!default.allows("reqwest::connect", Level::Info));
        assert!(default.allows("reqwest::connect", Level::Warn));

        let custom = LogFilter::from_spec("warn,xray=debug,hirovpn=info");
        assert!(custom.allows("xray", Level::Debug));
        assert!(custom.allows("hirovpn::auth", Level::Info));
        assert!(!custom.allows("hyper", Level::Info));
    }
}
