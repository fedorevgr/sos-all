use ajazz_daemon::app::DaemonApp;
use ajazz_daemon::config::Config;
use log::{info, warn};
use std::path::{Path, PathBuf};

const DEFAULT_CONFIG_PATH: &str = "/etc/ajazz/config.toml";

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let mut custom_config_path: Option<PathBuf> = None;
    let mut force_headless = false;
    let mut run_once = false;

    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--headless" | "-H" => force_headless = true,
            "--once" | "-1" => run_once = true,
            path if !path.starts_with('-') => custom_config_path = Some(PathBuf::from(path)),
            unknown => warn!("Ignoring unknown argument: {unknown}"),
        }
    }

    let config_path = custom_config_path
        .or_else(|| std::env::var_os("AJAZZ_CONFIG").map(PathBuf::from))
        .unwrap_or_else(|| {
            let default_path = PathBuf::from(DEFAULT_CONFIG_PATH);
            if !default_path.exists() && Path::new("config.toml").exists() {
                PathBuf::from("config.toml")
            } else if !default_path.exists() && Path::new("docs/examples/config.toml").exists() {
                PathBuf::from("docs/examples/config.toml")
            } else {
                default_path
            }
        });

    let mut config = Config::load_from_file(&config_path).unwrap_or_else(|e| {
        warn!(
            "Could not load {}: {e}. Using default configuration.",
            config_path.display()
        );
        Config::default()
    });

    if force_headless || std::env::var("AJAZZ_HEADLESS").is_ok() {
        config.device.headless = true;
    }

    info!(
        "Ajazz Daemon starting with config {}",
        config_path.display()
    );

    let mut app = DaemonApp::new(config, config_path)?;

    if run_once {
        info!("Running in single-tick mode (--once)");
        app.dispatch_tick()?;
        info!("Single tick completed.");
    } else {
        app.run().await?;
    }

    Ok(())
}
