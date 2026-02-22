use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const DEFAULT_MAX_TOKENS: usize = 32_768;
pub const DEFAULT_MAX_TOKEN_PER_MODULE: usize = 36_369;
pub const DEFAULT_MAX_TOKEN_PER_LEAF_MODULE: usize = 16_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub repo_path: String,
    pub output_dir: String,
    pub dependency_graph_dir: String,
    pub docs_dir: String,
    pub max_depth: usize,

    // LLM configuration
    pub llm_base_url: String,
    pub main_model: String,
    pub cluster_model: String,
    pub fallback_model: String,
    pub llm_api_key: String,
    pub llm_provider: String,
    pub copilot_token: Option<String>,

    // Max token settings
    pub max_tokens: usize,
    pub max_token_per_module: usize,
    pub max_token_per_leaf_module: usize,

    // Agent instructions
    pub agent_instructions: Option<HashMap<String, serde_json::Value>>,
    pub include_reasoning: bool,

    // Additional API keys for multi-provider support
    pub google_api_key: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            repo_path: ".".to_string(),
            output_dir: "output/temp".to_string(),
            dependency_graph_dir: "output/temp/dependency_graphs".to_string(),
            docs_dir: "output/docs".to_string(),
            max_depth: 2,
            llm_base_url: "https://api.openai.com/v1".to_string(),
            main_model: "gpt-4o".to_string(),
            cluster_model: "gpt-4o".to_string(),
            fallback_model: "gpt-4o-mini".to_string(),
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
