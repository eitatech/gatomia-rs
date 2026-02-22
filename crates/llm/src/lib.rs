use gatomia_core::Config;
use log::info;

pub mod models;
pub mod prompts;
pub mod token_counter;

pub use models::{AnthropicClient, CopilotClient, GeminiClient, LlmClient, OpenAiClient};

/// Known base URLs for OpenAI-compatible providers.
fn get_provider_base_url(provider: &str) -> Option<&'static str> {
    match provider {
        "openrouter" => Some("https://openrouter.ai/api/v1"),
        "groq" => Some("https://api.groq.com/openai/v1"),
        "mistral" => Some("https://api.mistral.ai/v1"),
        "deepseek" => Some("https://api.deepseek.com/v1"),
        "together" => Some("https://api.together.xyz/v1"),
        "moonshot" => Some("https://api.moonshot.cn/v1"),
        "grok" | "xai" => Some("https://api.x.ai/v1"),
        _ => None,
    }
}

/// Main factory to instantiate the desired LLM Client based on application configuration.
///
/// Supported providers:
/// - `openai`      — OpenAI API (default)
/// - `anthropic`   — Anthropic Claude API
/// - `gemini` / `google` — Google Gemini API
/// - `copilot`     — GitHub Copilot (requires Copilot CLI)
/// - `openrouter`  — OpenRouter (OpenAI-compatible)
/// - `groq`        — Groq (OpenAI-compatible)
/// - `mistral`     — Mistral AI (OpenAI-compatible)
/// - `deepseek`    — DeepSeek (OpenAI-compatible)
/// - `together`    — Together AI (OpenAI-compatible)
/// - `moonshot`    — Moonshot AI (OpenAI-compatible)
/// - `grok` / `xai` — xAI Grok (OpenAI-compatible)
pub fn create_llm_client(config: &Config) -> Result<Box<dyn LlmClient>, String> {
    let provider = config.llm_provider.to_lowercase();
    info!("Creating LLM client for provider: {}", provider);

    match provider.as_str() {
        // Native providers with dedicated SDK support
        "anthropic" => Ok(Box::new(AnthropicClient::new(config)?)),
        "gemini" | "google" => Ok(Box::new(GeminiClient::new(config)?)),
        "copilot" => Ok(Box::new(CopilotClient::new(config)?)),

        // OpenAI-compatible providers with known base URLs
        "openrouter" | "groq" | "mistral" | "deepseek" | "together" | "moonshot" | "grok"
        | "xai" => {
            if let Some(base_url) = get_provider_base_url(&provider) {
                Ok(Box::new(OpenAiClient::new_with_base_url(config, base_url)?))
            } else {
                Ok(Box::new(OpenAiClient::new(config)?))
            }
        }

        // Default: OpenAI or any custom OpenAI-compatible endpoint
        _ => Ok(Box::new(OpenAiClient::new(config)?)),
    }
}
