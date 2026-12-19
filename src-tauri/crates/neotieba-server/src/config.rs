use serde::{Deserialize, Serialize};
use std::fs;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub const DEFAULT_CORS_ORIGIN: &str = "https://tieba.vkango.top";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub token: String,
    pub cors_origins: Vec<String>,
    pub data_dir: PathBuf,
    pub static_dir: Option<PathBuf>,
    pub proxy_url: Option<String>,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port: 8080,
            token: String::new(),
            cors_origins: vec![DEFAULT_CORS_ORIGIN.to_string()],
            data_dir: PathBuf::from("./data"),
            static_dir: Some(PathBuf::from("./web")),
            proxy_url: None,
        }
    }
}

impl ServerConfig {
    /// Load configuration with precedence: defaults < TOML file < env vars.
    pub fn load(config_path: Option<&Path>) -> Result<Self, String> {
        let mut cfg = Self::default();

        let candidate = config_path
            .map(PathBuf::from)
            .or_else(|| {
                let default_path = PathBuf::from("config.toml");
                default_path.exists().then_some(default_path)
            });

        if let Some(path) = candidate {
            let content = fs::read_to_string(&path)
                .map_err(|e| format!("无法读取配置文件 {}: {e}", path.display()))?;
            cfg = toml::from_str(&content)
                .map_err(|e| format!("配置文件 {} 格式错误: {e}", path.display()))?;
        }

        cfg.apply_env_overrides();
        cfg.normalize();
        Ok(cfg)
    }

    fn apply_env_overrides(&mut self) {
        if let Ok(v) = std::env::var("NEOTIEBA_HOST") {
            if !v.trim().is_empty() {
                self.host = v.trim().to_string();
            }
        }
        if let Ok(v) = std::env::var("NEOTIEBA_PORT") {
            if let Ok(port) = v.trim().parse::<u16>() {
                self.port = port;
            }
        }
        if let Ok(v) = std::env::var("NEOTIEBA_TOKEN") {
            self.token = v.trim().to_string();
        }
        if let Ok(v) = std::env::var("NEOTIEBA_CORS_ORIGINS") {
            let origins: Vec<String> = v
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect();
            if !origins.is_empty() {
                self.cors_origins = origins;
            }
        }
        if let Ok(v) = std::env::var("NEOTIEBA_DATA_DIR") {
            if !v.trim().is_empty() {
                self.data_dir = PathBuf::from(v.trim());
            }
        }
        if let Ok(v) = std::env::var("NEOTIEBA_STATIC_DIR") {
            let trimmed = v.trim();
            self.static_dir = if trimmed.is_empty() {
                None
            } else {
                Some(PathBuf::from(trimmed))
            };
        }
        if let Ok(v) = std::env::var("NEOTIEBA_PROXY_URL") {
            let trimmed = v.trim();
            self.proxy_url = if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            };
        }
    }

    pub fn normalize(&mut self) {
        self.cors_origins = self
            .cors_origins
            .iter()
            .map(|o| o.trim().trim_end_matches('/').to_string())
            .filter(|o| !o.is_empty())
            .collect();
        self.token = self.token.trim().to_string();
        self.proxy_url = self
            .proxy_url
            .take()
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty());
    }

    /// Returns true if the server listens on a non-loopback address.
    pub fn is_exposed(&self) -> bool {
        match self.host.parse::<IpAddr>() {
            Ok(ip) => !ip.is_loopback(),
            Err(_) => !self.host.eq_ignore_ascii_case("localhost"),
        }
    }

    /// Ensures non-loopback servers always have a token.
    /// Returns true if a random token was auto-generated.
    pub fn ensure_token_if_exposed(&mut self) -> bool {
        if self.is_exposed() && self.token.is_empty() {
            self.token = Uuid::new_v4().simple().to_string();
            true
        } else {
            false
        }
    }

    pub fn bind_addr(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}
