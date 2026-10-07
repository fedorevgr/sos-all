use crate::config::Config;
use crate::core::events::{
    ConfigReloadedEvent, ConfigUpdateEvent, ConfigUpdateInterface, IpcCommand, IpcCommandEvent,
    UpdateError,
};
use log::{info, warn};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::PathBuf;
use std::sync::mpsc as std_mpsc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixListener;
use tokio::sync::{mpsc, oneshot};

pub struct ConfigWatcher {
    config_path: PathBuf,
    _watcher: Option<RecommendedWatcher>,
}

impl ConfigWatcher {
    pub fn new(path: PathBuf) -> Self {
        Self {
            config_path: path,
            _watcher: None,
        }
    }
}

impl ConfigUpdateInterface for ConfigWatcher {
    fn start(&mut self, tx: mpsc::Sender<Box<dyn ConfigUpdateEvent>>) -> Result<(), UpdateError> {
        let (std_tx, std_rx) = std_mpsc::channel();
        let mut watcher = RecommendedWatcher::new(
            move |res: notify::Result<Event>| {
                if let Ok(event) = res {
                    let _ = std_tx.send(event);
                }
            },
            notify::Config::default(),
        )
        .map_err(|e| UpdateError::Watch(e.to_string()))?;

        if self.config_path.exists() {
            watcher
                .watch(&self.config_path, RecursiveMode::NonRecursive)
                .map_err(|e| UpdateError::Watch(e.to_string()))?;
        } else if let Some(parent) = self.config_path.parent() {
            let _ = std::fs::create_dir_all(parent);
            watcher
                .watch(parent, RecursiveMode::NonRecursive)
                .map_err(|e| UpdateError::Watch(e.to_string()))?;
        }

        self._watcher = Some(watcher);
        let path = self.config_path.clone();

        tokio::task::spawn_blocking(move || {
            while let Ok(_event) = std_rx.recv() {
                // Throttle / debounce quick edits
                std::thread::sleep(std::time::Duration::from_millis(50));
                while std_rx.try_recv().is_ok() {}

                info!("Config file event detected: {}", path.display());
                match Config::load_from_file(&path) {
                    Ok(new_cfg) => {
                        let _ = tx.blocking_send(Box::new(ConfigReloadedEvent::new(new_cfg)));
                    }
                    Err(e) => {
                        warn!("Failed to reload modified config {}: {}", path.display(), e);
                    }
                }
            }
        });

        Ok(())
    }

    fn name(&self) -> &'static str {
        "ConfigWatcher"
    }
}

pub struct IpcServer {
    socket_path: PathBuf,
}

impl IpcServer {
    pub fn new(socket_path: PathBuf) -> Self {
        Self { socket_path }
    }
}

impl ConfigUpdateInterface for IpcServer {
    fn start(&mut self, tx: mpsc::Sender<Box<dyn ConfigUpdateEvent>>) -> Result<(), UpdateError> {
        if self.socket_path.exists() {
            let _ = std::fs::remove_file(&self.socket_path);
        }

        if let Some(parent) = self.socket_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }

        let listener = UnixListener::bind(&self.socket_path)?;
        info!("IPC server listening on {}", self.socket_path.display());

        let socket_path = self.socket_path.clone();
        tokio::spawn(async move {
            loop {
                match listener.accept().await {
                    Ok((stream, _addr)) => {
                        let tx_clone = tx.clone();
                        tokio::spawn(async move {
                            let (reader, mut writer) = stream.into_split();
                            let mut buf_reader = BufReader::new(reader);
                            let mut line = String::new();

                            while let Ok(n) = buf_reader.read_line(&mut line).await {
                                if n == 0 {
                                    break;
                                }

                                let trimmed = line.trim();
                                if trimmed.is_empty() {
                                    line.clear();
                                    continue;
                                }

                                let cmd = match trimmed {
                                    "next" => Some(IpcCommand::NextPage),
                                    "prev" => Some(IpcCommand::PrevPage),
                                    "pause" => Some(IpcCommand::Pause),
                                    "resume" => Some(IpcCommand::Resume),
                                    "sync_time" => Some(IpcCommand::TriggerTimeSync),
                                    "status" => Some(IpcCommand::GetStatus),
                                    s if s.starts_with("page ") => {
                                        Some(IpcCommand::SetPage(s[5..].trim().to_string()))
                                    }
                                    _ => None,
                                };

                                match cmd {
                                    Some(command) => {
                                        let (resp_tx, resp_rx) = oneshot::channel();
                                        let ev =
                                            Box::new(IpcCommandEvent::new(command, Some(resp_tx)));

                                        if tx_clone.send(ev).await.is_ok() {
                                            if let Ok(resp) = resp_rx.await {
                                                let resp_str = format!("{:?}\n", resp);
                                                let _ = writer.write_all(resp_str.as_bytes()).await;
                                            }
                                        }
                                    }
                                    None => {
                                        let _ =
                                            writer.write_all(b"Error(\"Unknown command\")\n").await;
                                    }
                                }

                                line.clear();
                            }
                        });
                    }
                    Err(e) => {
                        warn!(
                            "IPC listener accept error on {}: {}",
                            socket_path.display(),
                            e
                        );
                    }
                }
            }
        });

        Ok(())
    }

    fn name(&self) -> &'static str {
        "IpcServer"
    }
}
