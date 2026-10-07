mod config;
mod core;
mod graphics;
mod pages;
mod protocol;

use crate::config::Config;
use crate::core::{ConfigWatcher, Core, IpcServer};
use log::{info, warn};
use std::env;
use std::path::{Path, PathBuf};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    info!("Ajazz Daemon initializing");

    let mut args = env::args().skip(1);
    let config_path = if let Some(flag) = args.next() {
        if flag == "-c" || flag == "--config" {
            args.next().map(PathBuf::from)
        } else {
            Some(PathBuf::from(flag))
        }
    } else {
        None
    };

    let config_path = config_path.unwrap_or_else(|| {
        let candidates = [
            Path::new("/etc/ajazz/config.toml"),
            Path::new("docs/examples/config.toml"),
            Path::new("../docs/examples/config.toml"),
            Path::new("config.toml"),
        ];
        for candidate in candidates {
            if candidate.exists() {
                return candidate.to_path_buf();
            }
        }
        PathBuf::from("config.toml")
    });

    info!("Using config path: {}", config_path.display());
    let config = match Config::load_from_file(&config_path) {
        Ok(cfg) => {
            info!(
                "Successfully loaded configuration from {}",
                config_path.display()
            );
            cfg
        }
        Err(e) => {
            warn!(
                "Could not load {}: {}. Using default configuration.",
                config_path.display(),
                e
            );
            Config::default()
        }
    };

    let socket_path = config.daemon.socket_path.clone();
    let mut core = Core::new(config)?;

    core.register_update_source(Box::new(ConfigWatcher::new(config_path)));
    core.register_update_source(Box::new(IpcServer::new(socket_path)));

    core.run().await?;

    Ok(())
}
