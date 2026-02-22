use clap::Args;
use gt_core::ConfigManager;

#[derive(Args)]
pub struct ConfigCommand {
    /// Show current configuration
    #[arg(short, long)]
    pub show: bool,
}

pub fn execute(args: &ConfigCommand) -> anyhow::Result<()> {
    let manager = ConfigManager::new();
    let config = manager.load_config(None)?;

    if args.show {
        println!("Current Configuration:");
        println!("{:#?}", config);
    } else {
        println!("Config command called. Use --show to see the configuration or update ~/.gatomia/config.json");
        let path = manager.config_file_path();
        println!("Configuration file path: {}", path.display());
    }

    Ok(())
}
