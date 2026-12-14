use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

pub const DEFAULT_DEVICE_PATH: &str = "/dev/ajazz_display";
pub const DEFAULT_OUTPUT_IMAGE_PATH: &str = "output.bmp";
pub const DEFAULT_UPDATE_INTERVAL_SEC: u64 = 1;
pub const DEFAULT_TIME_SYNC_INTERVAL_HOURS: u64 = 1;
pub const DEFAULT_PAGE_ID: &str = "dashboard";
pub const DEFAULT_BACKGROUND_RGB: [u8; 3] = [16, 18, 26];
pub const DEFAULT_TEXT_PRIMARY_RGB: [u8; 3] = [240, 242, 245];
pub const DEFAULT_ACCENT_RGB: [u8; 3] = [0, 230, 118];
pub const DEFAULT_WARNING_RGB: [u8; 3] = [255, 179, 0];
pub const DEFAULT_CRITICAL_RGB: [u8; 3] = [255, 59, 48];

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("I/O error reading config file {0}: {1}")]
    Io(PathBuf, std::io::Error),
    #[error("Failed to parse TOML config: {0}")]
    Parse(#[from] toml::de::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(default)]
pub struct Config {
    pub device: DeviceConfig,
    pub time_sync: TimeSyncConfig,
    pub display: DisplayConfig,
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
#[serde(default)]
pub struct DeviceConfig {
    pub path: PathBuf,
    pub headless: bool,
    pub output_image: Option<PathBuf>,
}

impl Default for DeviceConfig {
    fn default() -> Self {
        Self {
            path: PathBuf::from(DEFAULT_DEVICE_PATH),
            headless: false,
            output_image: Some(PathBuf::from(DEFAULT_OUTPUT_IMAGE_PATH)),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct TimeSyncConfig {
    pub on_startup: bool,
    pub interval_hours: u64,
}

impl Default for TimeSyncConfig {
    fn default() -> Self {
        Self {
            on_startup: true,
            interval_hours: DEFAULT_TIME_SYNC_INTERVAL_HOURS,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct DisplayConfig {
    pub update_interval_sec: u64,
    pub current_page: String,
    pub theme: ThemeConfig,
    pub pages: Vec<PageConfig>,
}

impl Default for DisplayConfig {
    fn default() -> Self {
        Self {
            update_interval_sec: DEFAULT_UPDATE_INTERVAL_SEC,
            current_page: DEFAULT_PAGE_ID.to_string(),
            theme: ThemeConfig::default(),
            pages: vec![
                PageConfig {
                    id: "dashboard".to_string(),
                    name: "System Dashboard".to_string(),
                    enabled: true,
                },
                PageConfig {
                    id: "tasks".to_string(),
                    name: "Process Audit".to_string(),
                    enabled: true,
                },
                PageConfig {
                    id: "memory".to_string(),
                    name: "Memory (MB)".to_string(),
                    enabled: true,
                },
                PageConfig {
                    id: "sched".to_string(),
                    name: "CPU & Sched".to_string(),
                    enabled: true,
                },
                PageConfig {
                    id: "keyboard".to_string(),
                    name: "Keyboard I/O".to_string(),
                    enabled: true,
                },
            ],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ThemeConfig {
    pub font_path: Option<PathBuf>,
    pub background_rgb: [u8; 3],
    pub text_primary_rgb: [u8; 3],
    pub accent_rgb: [u8; 3],
    pub warning_rgb: [u8; 3],
    pub critical_rgb: [u8; 3],
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            font_path: None,
            background_rgb: DEFAULT_BACKGROUND_RGB,
            text_primary_rgb: DEFAULT_TEXT_PRIMARY_RGB,
            accent_rgb: DEFAULT_ACCENT_RGB,
            warning_rgb: DEFAULT_WARNING_RGB,
            critical_rgb: DEFAULT_CRITICAL_RGB,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PageConfig {
    pub id: String,
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_true() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_toml_matches_default() {
        let parsed: Config = toml::from_str("").expect("empty toml should parse");
        assert_eq!(parsed, Config::default());
    }

    #[test]
    fn test_partial_toml_inherits_defaults() {
        let toml_str = r#"
        [device]
        headless = true

        [display]
        current_page = "tasks"

        [display.theme]
        background_rgb = [0, 255, 0]
        "#;
        let parsed: Config = toml::from_str(toml_str).expect("valid toml");
        assert!(parsed.device.headless);
        assert_eq!(parsed.device.path, PathBuf::from(DEFAULT_DEVICE_PATH));
        assert_eq!(parsed.display.current_page, "tasks");
        assert_eq!(parsed.display.theme.background_rgb, [0, 255, 0]);
        assert_eq!(parsed.display.theme.accent_rgb, DEFAULT_ACCENT_RGB);
        assert_eq!(parsed.display.pages.len(), 5);
    }
}
