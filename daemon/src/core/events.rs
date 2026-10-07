use crate::config::Config;
use crate::core::dispatcher::CoreError;
use crate::pages::PageManager;
use crate::protocol::command::SyncTimeCommand;
use crate::protocol::device::KeyboardDevice;
use log::info;
use serde::{Deserialize, Serialize};
use std::time::Instant;
use thiserror::Error;
use tokio::sync::{mpsc, oneshot};

#[derive(Debug, Error)]
pub enum UpdateError {
    #[error("Source initialization error: {0}")]
    Init(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Watch error: {0}")]
    Watch(String),
}

pub struct CoreContext<'a> {
    pub page_manager: &'a mut PageManager,
    pub keyboard: &'a mut KeyboardDevice,
    pub paused: &'a mut bool,
    pub start_time: Instant,
    pub request_tick: &'a mut bool,
}

pub trait ConfigUpdateEvent: Send + 'static {
    fn has_update(&self) -> bool {
        false
    }

    fn get_new_config(&self, old_config: &Config) -> Config {
        old_config.clone()
    }

    fn execute(&mut self, ctx: &mut CoreContext) -> Result<(), CoreError> {
        let _ = ctx;
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct ConfigReloadedEvent {
    pub new_config: Config,
}

impl ConfigReloadedEvent {
    pub fn new(new_config: Config) -> Self {
        Self { new_config }
    }
}

impl ConfigUpdateEvent for ConfigReloadedEvent {
    fn has_update(&self) -> bool {
        true
    }

    fn get_new_config(&self, _old_config: &Config) -> Config {
        self.new_config.clone()
    }

    fn execute(&mut self, ctx: &mut CoreContext) -> Result<(), CoreError> {
        info!("Applying reloaded configuration pages...");
        *ctx.page_manager = PageManager::from_configs(&self.new_config.pages);
        *ctx.request_tick = true;
        Ok(())
    }
}

#[derive(Debug)]
pub struct IpcCommandEvent {
    pub command: IpcCommand,
    pub responder: Option<oneshot::Sender<IpcResponse>>,
}

impl IpcCommandEvent {
    pub fn new(command: IpcCommand, responder: Option<oneshot::Sender<IpcResponse>>) -> Self {
        Self { command, responder }
    }
}

impl ConfigUpdateEvent for IpcCommandEvent {
    fn has_update(&self) -> bool {
        false
    }

    fn execute(&mut self, ctx: &mut CoreContext) -> Result<(), CoreError> {
        let resp = match &self.command {
            IpcCommand::SetPage(id) => {
                if ctx.page_manager.switch_to(id) {
                    *ctx.request_tick = true;
                    IpcResponse::Ok
                } else {
                    IpcResponse::Error(format!("Page '{}' not found", id))
                }
            }
            IpcCommand::NextPage => {
                ctx.page_manager.next_page();
                *ctx.request_tick = true;
                IpcResponse::Ok
            }
            IpcCommand::PrevPage => {
                ctx.page_manager.prev_page();
                *ctx.request_tick = true;
                IpcResponse::Ok
            }
            IpcCommand::Pause => {
                *ctx.paused = true;
                info!("Daemon updates paused via IPC");
                IpcResponse::Ok
            }
            IpcCommand::Resume => {
                *ctx.paused = false;
                info!("Daemon updates resumed via IPC");
                *ctx.request_tick = true;
                IpcResponse::Ok
            }
            IpcCommand::TriggerTimeSync => {
                let cmd = SyncTimeCommand::now();
                match ctx.keyboard.sync(&cmd) {
                    Ok(_) => {
                        info!("Manual RTC time sync dispatched via IPC");
                        IpcResponse::Ok
                    }
                    Err(e) => IpcResponse::Error(e.to_string()),
                }
            }
            IpcCommand::GetStatus => {
                let active = ctx
                    .page_manager
                    .current_page()
                    .map(|p| p.name.clone())
                    .unwrap_or_else(|| "none".to_string());

                IpcResponse::Status {
                    active_page: active,
                    uptime_sec: ctx.start_time.elapsed().as_secs(),
                    is_paused: *ctx.paused,
                }
            }
        };

        if let Some(resp_tx) = self.responder.take() {
            let _ = resp_tx.send(resp);
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum IpcCommand {
    SetPage(String),
    NextPage,
    PrevPage,
    Pause,
    Resume,
    TriggerTimeSync,
    GetStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum IpcResponse {
    Ok,
    Error(String),
    Status {
        active_page: String,
        uptime_sec: u64,
        is_paused: bool,
    },
}

pub trait ConfigUpdateInterface: Send + Sync {
    fn start(&mut self, tx: mpsc::Sender<Box<dyn ConfigUpdateEvent>>) -> Result<(), UpdateError>;
    fn name(&self) -> &'static str;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_reloaded_event() {
        let mut cfg = Config::default();
        cfg.daemon.update_interval_sec = 42;

        let mut event = ConfigReloadedEvent::new(cfg.clone());
        assert!(event.has_update());
        let applied = event.get_new_config(&Config::default());
        assert_eq!(applied.daemon.update_interval_sec, 42);

        let mut page_mgr = PageManager::from_configs(&Config::default().pages);
        let mut kbd = KeyboardDevice::new_debug_graphics(&cfg);
        let mut paused = false;
        let mut request_tick = false;
        let mut ctx = CoreContext {
            page_manager: &mut page_mgr,
            keyboard: &mut kbd,
            paused: &mut paused,
            start_time: Instant::now(),
            request_tick: &mut request_tick,
        };

        assert!(event.execute(&mut ctx).is_ok());
        assert!(request_tick);
    }

    #[tokio::test]
    async fn test_ipc_command_event_pause_resume() {
        let cfg = Config::default();
        let mut page_mgr = PageManager::from_configs(&cfg.pages);
        let mut kbd = KeyboardDevice::new_debug_graphics(&cfg);
        let mut paused = false;
        let mut request_tick = false;

        let (tx, rx) = oneshot::channel();
        let mut pause_ev = IpcCommandEvent::new(IpcCommand::Pause, Some(tx));
        assert!(!pause_ev.has_update());

        {
            let mut ctx = CoreContext {
                page_manager: &mut page_mgr,
                keyboard: &mut kbd,
                paused: &mut paused,
                start_time: Instant::now(),
                request_tick: &mut request_tick,
            };
            assert!(pause_ev.execute(&mut ctx).is_ok());
        }

        assert!(paused);
        let resp = rx.await.unwrap();
        assert_eq!(resp, IpcResponse::Ok);

        let (tx2, rx2) = oneshot::channel();
        let mut resume_ev = IpcCommandEvent::new(IpcCommand::Resume, Some(tx2));
        {
            let mut ctx = CoreContext {
                page_manager: &mut page_mgr,
                keyboard: &mut kbd,
                paused: &mut paused,
                start_time: Instant::now(),
                request_tick: &mut request_tick,
            };
            assert!(resume_ev.execute(&mut ctx).is_ok());
        }
        assert!(!paused);
        assert!(request_tick);
        let resp2 = rx2.await.unwrap();
        assert_eq!(resp2, IpcResponse::Ok);
    }

    #[tokio::test]
    async fn test_ipc_command_event_status() {
        let cfg = Config::default();
        let mut page_mgr = PageManager::from_configs(&cfg.pages);
        let mut kbd = KeyboardDevice::new_debug_graphics(&cfg);
        let mut paused = true;
        let mut request_tick = false;

        let (tx, rx) = oneshot::channel();
        let mut status_ev = IpcCommandEvent::new(IpcCommand::GetStatus, Some(tx));

        let mut ctx = CoreContext {
            page_manager: &mut page_mgr,
            keyboard: &mut kbd,
            paused: &mut paused,
            start_time: Instant::now(),
            request_tick: &mut request_tick,
        };
        assert!(status_ev.execute(&mut ctx).is_ok());

        let resp = rx.await.unwrap();
        match resp {
            IpcResponse::Status { is_paused, .. } => {
                assert!(is_paused);
            }
            _ => panic!("Expected Status response"),
        }
    }
}
