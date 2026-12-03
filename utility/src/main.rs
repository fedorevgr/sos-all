use ajazz_utility::app::UtilityApp;
use ajazz_utility::config::Config;
use clap::Parser;
use log::{info, warn};
use std::path::PathBuf;

const DEFAULT_CONFIG_PATH: &str = "/etc/ajazz/config.toml";

#[derive(Debug, Parser)]
#[command(name = "ajazz-utility", version, about)]
struct Args {
    #[arg(
        value_name = "CONFIG",
        env = "AJAZZ_CONFIG",
        default_value = DEFAULT_CONFIG_PATH
    )]
    config: PathBuf,

    #[arg(short = 'H', long)]
    headless: bool,

    #[arg(short = '1', long)]
    once: bool,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let args = Args::parse();
    let config_path = args.config;

    let mut config = Config::load_from_file(&config_path).unwrap_or_else(|e| {
        warn!(
            "Could not load {}: {e}. Using default configuration.",
            config_path.display()
        );
        Config::default()
    });

    if args.headless || std::env::var("AJAZZ_HEADLESS").is_ok() {
        config.device.headless = true;
    }

    info!(
        "Ajazz Utility starting with config {}",
        config_path.display()
    );

    let mut app = UtilityApp::new(config, config_path)?;

    if args.once {
        info!("Running in single-tick mode (--once)");
        app.dispatch_tick()?;
        info!("Single tick completed.");
    } else {
        app.run().await?;
    }

    Ok(())
}
