use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const DEFAULT_SOCKS_PORT: u16 = 10808;
pub const DEFAULT_HTTP_PORT: u16 = 10809;

pub fn app_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    Vless,
    Vmess,
    Trojan,
    Shadowsocks,
}

impl Protocol {
    pub fn badge(&self) -> &'static str {
        match self {
            Protocol::Vless => "VLESS",
            Protocol::Vmess => "VMESS",
            Protocol::Trojan => "TROJAN",
            Protocol::Shadowsocks => "SS",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum RoutingMode {
    #[default]
    BypassIran,
    Global,
}

impl RoutingMode {
    pub fn label_fa(&self) -> &'static str {
        match self {
            RoutingMode::BypassIran => "دور زدن سایت‌های ایرانی (Bypass Iran)",
            RoutingMode::Global => "اتصال کامل (Global)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PingState {
    #[default]
    Untested,
    Testing,
    Ok(u32),
    Failed,
}

impl PingState {
    pub fn sort_key(&self) -> u32 {
        match self {
            PingState::Ok(ms) => *ms,
            PingState::Testing => u32::MAX - 2,
            PingState::Untested => u32::MAX - 1,
            PingState::Failed => u32::MAX,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Subscription {
    pub id: String,
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub id: String,
    #[serde(default)]
    pub subscription_id: Option<String>,
    #[serde(default = "default_manual_group")]
    pub subscription_name: String,
    pub protocol: Protocol,
    pub remark: String,
    pub address: String,
    pub port: u16,
    pub uuid_or_password: String,
    #[serde(default)]
    pub flow: Option<String>,
    #[serde(default)]
    pub encryption: Option<String>,
    #[serde(default)]
    pub method: Option<String>,
    #[serde(default = "default_network")]
    pub network: String,
    #[serde(default = "default_security")]
    pub security: String,
    #[serde(default)]
    pub sni: Option<String>,
    #[serde(default)]
    pub alpn: Option<Vec<String>>,
    #[serde(default)]
    pub fingerprint: Option<String>,
    #[serde(default)]
    pub allow_insecure: bool,
    #[serde(default)]
    pub host: Option<String>,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub service_name: Option<String>,
    #[serde(default)]
    pub header_type: Option<String>,
    #[serde(default)]
    pub pbk: Option<String>,
    #[serde(default)]
    pub sid: Option<String>,
    #[serde(default)]
    pub spx: Option<String>,
    #[serde(default)]
    pub xhttp_mode: Option<String>,
    #[serde(default)]
    pub xhttp_extra: Option<String>,
    #[serde(skip)]
    pub ping: PingState,
}

fn default_manual_group() -> String {
    "دستی".to_string()
}

fn default_network() -> String {
    "tcp".to_string()
}

fn default_security() -> String {
    "none".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppData {
    #[serde(default)]
    pub subscriptions: Vec<Subscription>,
    #[serde(default)]
    pub servers: Vec<ServerConfig>,
    #[serde(default)]
    pub active_server_id: Option<String>,
    #[serde(default)]
    pub routing_mode: RoutingMode,
    #[serde(default = "default_true")]
    pub auto_sysproxy: bool,
    #[serde(default = "default_socks_port")]
    pub socks_port: u16,
    #[serde(default = "default_http_port")]
    pub http_port: u16,
}

fn default_true() -> bool {
    true
}

fn default_socks_port() -> u16 {
    DEFAULT_SOCKS_PORT
}

fn default_http_port() -> u16 {
    DEFAULT_HTTP_PORT
}

impl Default for AppData {
    fn default() -> Self {
        Self {
            subscriptions: Vec::new(),
            servers: Vec::new(),
            active_server_id: None,
            routing_mode: RoutingMode::BypassIran,
            auto_sysproxy: true,
            socks_port: DEFAULT_SOCKS_PORT,
            http_port: DEFAULT_HTTP_PORT,
        }
    }
}

impl AppData {
    pub fn data_path() -> PathBuf {
        app_dir().join("stellar_data.json")
    }

    pub fn load() -> Self {
        let path = Self::data_path();
        if let Ok(raw) = std::fs::read_to_string(&path) {
            if let Ok(data) = serde_json::from_str::<AppData>(&raw) {
                return data;
            }
        }
        Self::default()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::data_path();
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("خطا در ذخیره‌سازی داده‌ها: {e}"))?;
        std::fs::write(&path, json)
            .map_err(|e| format!("خطا در نوشتن فایل stellar_data.json: {e}"))
    }
}
