use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const DEFAULT_MAX_TOKENS: usize = 32_768;
pub const DEFAULT_MAX_TOKEN_PER_MODULE: usize = 36_369;
pub const DEFAULT_MAX_TOKEN_PER_LEAF_MODULE: usize = 16_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default = "default_version")]
    pub version: String,

    #[serde(default, skip_serializing)]
    pub repo_path: String,
    #[serde(default, skip_serializing)]
    pub output_dir: String,
    #[serde(default, skip_serializing)]
    pub dependency_graph_dir: String,

    #[serde(rename = "default_output")]
    pub docs_dir: String,
    pub max_depth: usize,

    // LLM configuration
    #[serde(rename = "base_url")]
    pub llm_base_url: String,
    pub main_model: String,
    pub cluster_model: String,
    pub fallback_model: String,

    #[serde(default, skip_serializing)]
    pub llm_api_key: String,

    pub llm_provider: String,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copilot_token: Option<String>,

    // Max token settings
    pub max_tokens: usize,
    pub max_token_per_module: usize,
    pub max_token_per_leaf_module: usize,

    // Agent instructions
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_instructions: Option<HashMap<String, serde_json::Value>>,
    pub include_reasoning: bool,

    // Additional API keys for multi-provider support
    #[serde(default, skip_serializing)]
    pub google_api_key: String,
}

fn default_version() -> String {
    "1.0".to_string()
}

impl Default for Config {
    fn default() -> Self {
        Self {
            version: default_version(),
            repo_path: ".".to_string(),
            output_dir: "output/temp".to_string(),
            dependency_graph_dir: "output/temp/dependency_graphs".to_string(),
            docs_dir: "docs".to_string(),
            max_depth: 2,
            llm_base_url: "https://api.openai.com/v1".to_string(),
            main_model: "gpt-4o".to_string(),
            cluster_model: "gpt-4o".to_string(),
            fallback_model: "deepseek-chat".to_string(),
            llm_api_key: "".to_string(),
            llm_provider: "openai".to_string(),
            copilot_token: None,
            max_tokens: DEFAULT_MAX_TOKENS,
            max_token_per_module: DEFAULT_MAX_TOKEN_PER_MODULE,
            max_token_per_leaf_module: DEFAULT_MAX_TOKEN_PER_LEAF_MODULE,
            agent_instructions: None,
            include_reasoning: false,
            google_api_key: "".to_string(),
        }
    }
}

impl Config {
    /// Validate all configuration fields
    pub fn validate(&self) -> Result<(), crate::validation::ValidationError> {
        if self.llm_provider == "openai" {
            crate::validation::validate_url(&self.llm_base_url, false, true)?;
        }

        crate::validation::validate_model_name(&self.main_model)?;
        crate::validation::validate_model_name(&self.cluster_model)?;
        crate::validation::validate_model_name(&self.fallback_model)?;

        Ok(())
    }

    /// Check if all required fields are set
    pub fn is_complete(&self) -> bool {
        let base_complete = !self.main_model.is_empty()
            && !self.cluster_model.is_empty()
            && !self.fallback_model.is_empty();

        if self.llm_provider == "openai" {
            base_complete && !self.llm_base_url.is_empty()
        } else {
            base_complete
        }
    }
}
