use crate::config::Config;
use log::{info, warn};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Watches a configuration file via mtime polling.
pub struct ConfigWatcher {
    path: PathBuf,
    mtime: Option<SystemTime>,
}

impl ConfigWatcher {
    pub fn new(path: PathBuf) -> Self {
        let mtime = fs::metadata(&path).and_then(|m| m.modified()).ok();
        Self { path, mtime }
    }

    /// Checks if the configuration file has been modified on disk.
    ///
    /// If modified and successfully parsed, returns `Some(Config)` and commits the new mtime.
    /// If parsing fails, logs a warning and returns `None` without updating mtime,
    /// so subsequent polls will retry when corrected.
    pub fn poll(&mut self) -> Option<Config> {
        let metadata = fs::metadata(&self.path).ok()?;
        let mtime = metadata.modified().ok()?;

        if self.mtime.is_none_or(|last| mtime != last) {
            match Config::load_from_file(&self.path) {
                Ok(new_config) => {
                    self.mtime = Some(mtime);
                    info!("Config file reload detected from {}", self.path.display());
                    Some(new_config)
                }
                Err(e) => {
                    warn!(
                        "Failed to reload modified config {}: {e}",
                        self.path.display()
                    );
                    None
                }
            }
        } else {
            None
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn mtime(&self) -> Option<SystemTime> {
        self.mtime
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn test_poll_non_existent_path_returns_none() {
        let mut watcher = ConfigWatcher::new(PathBuf::from("nonexistent_test_config.toml"));
        assert!(watcher.poll().is_none());
    }

    #[test]
    fn test_poll_detects_change_and_retries_on_error() {
        let unique_name = format!(
            "test_config_{}.toml",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let config_file = std::env::temp_dir().join(unique_name);

        // Write initial valid config
        fs::write(&config_file, "").unwrap();
        let mut watcher = ConfigWatcher::new(config_file.clone());

        // Without modification, poll returns None
        assert!(watcher.poll().is_none());

        // Wait a bit or rewrite with invalid toml
        std::thread::sleep(std::time::Duration::from_millis(15));
        let mut f = fs::OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(&config_file)
            .unwrap();
        writeln!(f, "[invalid toml").unwrap();
        drop(f);

        // Poll should fail to parse and return None, keeping old mtime
        assert!(watcher.poll().is_none());

        // Fix toml
        std::thread::sleep(std::time::Duration::from_millis(15));
        fs::write(&config_file, "[device]\nheadless = true\n").unwrap();
        let loaded = watcher.poll();
        assert!(loaded.is_some());
        assert!(loaded.unwrap().device.headless);

        let _ = fs::remove_file(config_file);
    }
}
