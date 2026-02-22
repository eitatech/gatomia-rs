use crate::Config;
use anyhow::{Context, Result};
use figment::{
    providers::{Env, Format, Json, Toml, Yaml},
    Figment,
};
use std::path::PathBuf;

pub struct ConfigManager {
    pub base_path: PathBuf,
}

impl ConfigManager {
    pub fn new() -> Self {
        let base_path = dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(".gatomia");
        Self { base_path }
    }

    pub fn config_file_path(&self) -> PathBuf {
        self.base_path.join("config.json")
    }

    pub fn load_config(&self, overrides: Option<Config>) -> Result<Config> {
        let mut figment = Figment::new()
            .merge(figment::providers::Serialized::defaults(Config::default()))
            .merge(Toml::file("gatomia.toml"))
            .merge(Yaml::file("gatomia.yaml"))
            .merge(Json::file(self.config_file_path()))
            .merge(Env::prefixed("GATOMIA_"));

        if let Some(cfg) = overrides {
            figment = figment.merge(figment::providers::Serialized::defaults(cfg));
        }

        let config: Config = figment.extract().context("Failed to parse configuration")?;
        Ok(config)
    }

    pub fn save_config(&self, config: &Config) -> Result<()> {
        std::fs::create_dir_all(&self.base_path)?;
        let json = serde_json::to_string_pretty(config)?;
        std::fs::write(self.config_file_path(), json)?;
        Ok(())
    }
}
