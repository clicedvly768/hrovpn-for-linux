use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    #[default]
    En,
    Ru,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SubscriptionPlan {
    #[default]
    Legend,  // Up to 10 devices
    Premium, // Up to 5 devices
    Base,    // Up to 3 devices
}

impl SubscriptionPlan {
    pub fn max_devices(&self) -> u32 {
        match self {
            SubscriptionPlan::Legend => 10,
            SubscriptionPlan::Premium => 5,
            SubscriptionPlan::Base => 3,
        }
    }

    pub fn name(&self, lang: Language) -> &'static str {
        match (self, lang) {
            (SubscriptionPlan::Legend, Language::En) => "Legend",
            (SubscriptionPlan::Legend, Language::Ru) => "Легенда",
            (SubscriptionPlan::Premium, Language::En) => "Premium",
            (SubscriptionPlan::Premium, Language::Ru) => "Премиум",
            (SubscriptionPlan::Base, Language::En) => "Base",
            (SubscriptionPlan::Base, Language::Ru) => "Базовый",
        }
    }

    pub fn display_label(&self, lang: Language) -> &'static str {
        match (self, lang) {
            (SubscriptionPlan::Legend, Language::En) => "Legend (Up to 10 devices)",
            (SubscriptionPlan::Legend, Language::Ru) => "Легенда (до 10 устройств)",
            (SubscriptionPlan::Premium, Language::En) => "Premium (Up to 5 devices)",
            (SubscriptionPlan::Premium, Language::Ru) => "Премиум (до 5 устройств)",
            (SubscriptionPlan::Base, Language::En) => "Base (Up to 3 devices)",
            (SubscriptionPlan::Base, Language::Ru) => "Базовый (до 3 устройств)",
        }
    }

    pub fn features(&self, lang: Language) -> &'static str {
        match (self, lang) {
            (SubscriptionPlan::Legend, Language::En) => "All features • VPN for router • Ad blocking • Up to 10 devices",
            (SubscriptionPlan::Legend, Language::Ru) => "Все возможности • VPN для роутера • Антиреклама • до 10 устройств",
            (SubscriptionPlan::Premium, Language::En) => "Max speed • Kill Switch • Unlimited traffic • Up to 5 devices",
            (SubscriptionPlan::Premium, Language::Ru) => "Максимальная скорость • Kill Switch • Безлимитный трафик • до 5 устройств",
            (SubscriptionPlan::Base, Language::En) => "Standard speed • Unlimited traffic • Up to 3 devices",
            (SubscriptionPlan::Base, Language::Ru) => "Стандартная скорость • Безлимитный трафик • до 3 устройств",
        }
    }

    pub fn from_index(idx: u32) -> Self {
        match idx {
            0 => SubscriptionPlan::Legend,
            1 => SubscriptionPlan::Premium,
            _ => SubscriptionPlan::Base,
        }
    }

    pub fn to_index(self) -> u32 {
        match self {
            SubscriptionPlan::Legend => 0,
            SubscriptionPlan::Premium => 1,
            SubscriptionPlan::Base => 2,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerNode {
    pub id: String,
    pub name: String,
    pub location: String,
    pub ping_ms: Option<u64>,
    pub raw_config: serde_json::Value,
    #[serde(default)]
    pub server_address: Option<String>,
    #[serde(default)]
    pub server_port: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SubscriptionData {
    pub nodes: Vec<ServerNode>,
    pub upload_bytes: u64,
    pub download_bytes: u64,
    pub expire_timestamp: Option<i64>,
    pub announce: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceItem {
    pub id: String,
    pub name: String,
    pub platform: String,
    pub is_current: bool,
    pub added_at: String,
}

pub fn default_devices() -> Vec<DeviceItem> {
    vec![DeviceItem {
        id: "dev_linux_current".to_string(),
        name: "Linux PC (This Device)".to_string(),
        platform: "Linux".to_string(),
        is_current: true,
        added_at: "Active".to_string(),
    }]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub subscription_url: String,
    pub selected_node_id: Option<String>,
    pub auto_connect: bool,
    pub enable_system_proxy: bool,
    pub http_port: u16,
    pub socks_port: u16,
    #[serde(default)]
    pub language: Language,
    #[serde(default)]
    pub auth_email: Option<String>,
    #[serde(default)]
    pub auth_cookies: Option<String>,
    #[serde(default)]
    pub is_authenticated: bool,
    #[serde(default)]
    pub plan: SubscriptionPlan,
    #[serde(default = "default_connected_devices")]
    pub connected_devices: u32,
    #[serde(default = "default_max_devices")]
    pub max_devices: u32,
    #[serde(default = "default_devices")]
    pub devices: Vec<DeviceItem>,
    #[serde(default)]
    pub upload_bytes: u64,
    #[serde(default)]
    pub download_bytes: u64,
    #[serde(default)]
    pub expire_timestamp: Option<i64>,
}

fn default_connected_devices() -> u32 {
    1
}

fn default_max_devices() -> u32 {
    10
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            subscription_url: String::new(),
            selected_node_id: None,
            auto_connect: false,
            enable_system_proxy: true,
            http_port: 10809,
            socks_port: 10808,
            language: Language::En,
            auth_email: None,
            auth_cookies: None,
            is_authenticated: false,
            plan: SubscriptionPlan::Legend,
            connected_devices: 1,
            max_devices: 10,
            devices: default_devices(),
            upload_bytes: 0,
            download_bytes: 0,
            expire_timestamp: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VpnStatus {
    Disconnected,
    Connecting,
    Connected,
    Disconnecting,
    Error(String),
}

#[derive(Debug, Clone)]
pub enum UiEvent {
    SubscriptionFetched(Result<SubscriptionData, String>),
    PingUpdated { node_id: String, ping_ms: Option<u64> },
    ConnectFinished {
        run_id: u64,
        node_name: String,
        result: Result<(), String>,
    },
    DisconnectFinished {
        node_switched: bool,
    },
    XrayCrashed {
        run_id: u64,
        reason: String,
    },
    LoggedOut,
    LanguageChanged(Language),
    DevicesUpdated,
    TrayActivate,
    TrayToggle,
}
