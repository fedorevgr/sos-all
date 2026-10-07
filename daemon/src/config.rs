use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("I/O error reading config file {0}: {1}")]
    Io(PathBuf, std::io::Error),
    #[error("Failed to parse TOML config: {0}")]
    Parse(#[from] toml::de::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Config {
    #[serde(default)]
    pub daemon: DaemonConfig,
    #[serde(default)]
    pub theme: ThemeConfig,
    #[serde(default)]
    pub pages: Vec<PageConfig>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            daemon: DaemonConfig::default(),
            theme: ThemeConfig::default(),
            pages: vec![
                PageConfig {
                    id: "dashboard".to_string(),
                    name: "System Dashboard".to_string(),
                    enabled: true,
                    refresh_rate_ms: 1000,
                },
                PageConfig {
                    id: "tasks".to_string(),
                    name: "Process Audit".to_string(),
                    enabled: true,
                    refresh_rate_ms: 1000,
                },
            ],
        }
    }
}

impl Config {
    pub fn load_from_file(path: &Path) -> Result<Self, ConfigError> {
        let content =
            fs::read_to_string(path).map_err(|e| ConfigError::Io(path.to_path_buf(), e))?;
        let cfg: Config = toml::from_str(&content)?;
        Ok(cfg)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DaemonConfig {
    #[serde(default = "default_device_path")]
    pub device_path: PathBuf,
    #[serde(default = "default_update_interval")]
    pub update_interval_sec: u64,
    #[serde(default = "default_true")]
    pub time_sync_on_startup: bool,
    #[serde(default = "default_time_sync_interval")]
    pub time_sync_interval_hours: u64,
    #[serde(default = "default_page_id")]
    pub default_page: String,
    #[serde(default = "default_socket_path")]
    pub socket_path: PathBuf,
    #[serde(default)]
    pub debug_graphics: bool,
    #[serde(default)]
    pub debug_telemetry: bool,
}

impl Default for DaemonConfig {
    fn default() -> Self {
        Self {
            device_path: default_device_path(),
            update_interval_sec: default_update_interval(),
            time_sync_on_startup: default_true(),
            time_sync_interval_hours: default_time_sync_interval(),
            default_page: default_page_id(),
            socket_path: default_socket_path(),
            debug_graphics: false,
            debug_telemetry: false,
        }
    }
}

fn default_device_path() -> PathBuf {
    PathBuf::from("/dev/ajazz_display")
}

fn default_update_interval() -> u64 {
    1
}

fn default_true() -> bool {
    true
}

fn default_time_sync_interval() -> u64 {
    1
}

fn default_page_id() -> String {
    "dashboard".to_string()
}

fn default_socket_path() -> PathBuf {
    PathBuf::from("/tmp/ajazz-daemon.sock")
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ThemeConfig {
    #[serde(default = "default_font_path")]
    pub font_path: PathBuf,
    #[serde(default = "default_bg")]
    pub background_rgb: [u8; 3],
    #[serde(default = "default_primary")]
    pub text_primary_rgb: [u8; 3],
    #[serde(default = "default_accent")]
    pub accent_rgb: [u8; 3],
    #[serde(default = "default_warning")]
    pub warning_rgb: [u8; 3],
    #[serde(default = "default_critical")]
    pub critical_rgb: [u8; 3],
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            font_path: default_font_path(),
            background_rgb: default_bg(),
            text_primary_rgb: default_primary(),
            accent_rgb: default_accent(),
            warning_rgb: default_warning(),
            critical_rgb: default_critical(),
        }
    }
}

fn default_font_path() -> PathBuf {
    PathBuf::from("assets/font.ttf")
}

fn default_bg() -> [u8; 3] {
    [16, 18, 26]
}
fn default_primary() -> [u8; 3] {
    [240, 242, 245]
}
fn default_accent() -> [u8; 3] {
    [0, 230, 118]
}
fn default_warning() -> [u8; 3] {
    [255, 179, 0]
}
fn default_critical() -> [u8; 3] {
    [255, 59, 48]
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PageConfig {
    pub id: String,
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_refresh_ms")]
    pub refresh_rate_ms: u64,
}

fn default_refresh_ms() -> u64 {
    1000
}
