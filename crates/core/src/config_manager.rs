use crate::Config;
use anyhow::{Context, Result};
use figment::{
    providers::{Env, Format, Json, Toml, Yaml},
    Figment,
};
use keyring::Entry;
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

        let mut config: Config = figment.extract().context("Failed to parse configuration")?;

        // Try to override with secrets from keychain
        if let Some(key) = self.get_secret("llm_api_key") {
            config.llm_api_key = key;
        }
        if let Some(key) = self.get_secret("copilot_token") {
            config.copilot_token = Some(key);
        }
        if let Some(key) = self.get_secret("google_api_key") {
            config.google_api_key = key;
        }

        Ok(config)
    }

    pub fn save_config(&self, config: &Config) -> Result<()> {
        std::fs::create_dir_all(&self.base_path)?;

        // Strip secrets before saving to JSON so they aren't stored in plaintext
        let mut saveable_config = config.clone();
        saveable_config.llm_api_key = "".to_string();
        saveable_config.copilot_token = None;
        saveable_config.google_api_key = "".to_string();

        let json = serde_json::to_string_pretty(&saveable_config)?;
        std::fs::write(self.config_file_path(), json)?;
        Ok(())
    }

    fn get_keyring_name(key: &str) -> &str {
        if key == "llm_api_key" {
            "api_key"
        } else {
            key
        }
    }

    pub fn get_secret(&self, key: &str) -> Option<String> {
        let keyring_key = Self::get_keyring_name(key);
        let entry = match Entry::new("gatomia", keyring_key) {
            Ok(e) => e,
            Err(e) => {
                eprintln!("Failed to create keychain entry for '{}': {}", key, e);
                return None;
            }
        };
        match entry.get_password() {
            Ok(pw) => Some(pw),
            Err(keyring::Error::NoEntry) => None,
            Err(e) => {
                eprintln!("get_secret warning for '{}': {:?}", key, e);
                None
            }
        }
    }

    pub fn set_secret(&self, key: &str, value: &str) -> Result<()> {
        let keyring_key = Self::get_keyring_name(key);
        let entry = Entry::new("gatomia", keyring_key)
            .map_err(|e| anyhow::anyhow!("Keychain error: {}", e))?;
        entry
            .set_password(value)
            .map_err(|e| anyhow::anyhow!("Failed to set secret: {}", e))
    }

    pub fn delete_secret(&self, key: &str) -> Result<()> {
        let keyring_key = Self::get_keyring_name(key);
        let entry = Entry::new("gatomia", keyring_key)
            .map_err(|e| anyhow::anyhow!("Keychain error: {}", e))?;
        entry
            .delete_credential()
            .map_err(|e| anyhow::anyhow!("Failed to delete secret: {}", e))
    }
}
