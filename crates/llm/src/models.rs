use async_trait::async_trait;
use gatomia_core::Config;
use log::info;

// Re-export llm-sdk types for downstream use
pub use llm_sdk::LanguageModel;
pub use llm_sdk::LanguageModel as LlmSdkLanguageModel;

/// Unified trait for all LLM providers used across the application.
#[async_trait]
pub trait LlmClient: Send + Sync {
    async fn generate_completion(
        &self,
        prompt: &str,
        model: Option<&str>,
        temperature: Option<f32>,
    ) -> Result<String, String>;
}

// ---------------------------------------------------------------------------
// Helper: extract text from an llm-sdk ModelResponse
// ---------------------------------------------------------------------------
fn extract_text_from_response(response: &llm_sdk::ModelResponse) -> String {
    let mut text = String::new();
    for part in &response.content {
        if let llm_sdk::Part::Text(t) = part {
            text.push_str(&t.text);
        }
    }
    text
}

// ═══════════════════════════════════════════════════════════════════════════
// 1. OpenAI-compatible client (OpenAI, OpenRouter, Groq, Mistral, etc.)
// ═══════════════════════════════════════════════════════════════════════════

pub struct OpenAiClient {
    model: llm_sdk::openai::OpenAIChatModel,
    default_model_id: String,
}

impl OpenAiClient {
    pub fn new(config: &Config) -> Result<Self, String> {
        let model = llm_sdk::openai::OpenAIChatModel::new(
            config.main_model.clone(),
            llm_sdk::openai::OpenAIChatModelOptions {
                api_key: config.llm_api_key.clone(),
                base_url: Some(config.llm_base_url.clone()),
                ..Default::default()
            },
        );

        Ok(Self {
            model,
            default_model_id: config.main_model.clone(),
        })
    }

    /// Create an OpenAI-compatible client with a custom base_url for other providers
    pub fn new_with_base_url(config: &Config, base_url: &str) -> Result<Self, String> {
        let model = llm_sdk::openai::OpenAIChatModel::new(
            config.main_model.clone(),
            llm_sdk::openai::OpenAIChatModelOptions {
                api_key: config.llm_api_key.clone(),
                base_url: Some(base_url.to_string()),
                ..Default::default()
            },
        );

        Ok(Self {
            model,
            default_model_id: config.main_model.clone(),
        })
    }
}

#[async_trait]
impl LlmClient for OpenAiClient {
    async fn generate_completion(
        &self,
        prompt: &str,
        model: Option<&str>,
        temperature: Option<f32>,
    ) -> Result<String, String> {
        let _target_model = model.unwrap_or(&self.default_model_id);

        let input = llm_sdk::LanguageModelInput {
            messages: vec![llm_sdk::Message::user(vec![llm_sdk::Part::text(prompt)])],
            temperature: temperature.map(|t| t as f64),
            ..Default::default()
        };

        let response = self
            .model
            .generate(input)
            .await
            .map_err(|e| format!("OpenAI API error: {}", e))?;

        Ok(extract_text_from_response(&response))
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// 2. Anthropic client
// ═══════════════════════════════════════════════════════════════════════════

pub struct AnthropicClient {
    model: llm_sdk::anthropic::AnthropicModel,
    default_model_id: String,
}

impl AnthropicClient {
    pub fn new(config: &Config) -> Result<Self, String> {
        let model = llm_sdk::anthropic::AnthropicModel::new(
            config.main_model.clone(),
            llm_sdk::anthropic::AnthropicModelOptions {
                api_key: config.llm_api_key.clone(),
                ..Default::default()
            },
        );

        Ok(Self {
            model,
            default_model_id: config.main_model.clone(),
        })
    }
}

#[async_trait]
impl LlmClient for AnthropicClient {
    async fn generate_completion(
        &self,
        prompt: &str,
        model: Option<&str>,
        temperature: Option<f32>,
    ) -> Result<String, String> {
        let _target_model = model.unwrap_or(&self.default_model_id);

        let input = llm_sdk::LanguageModelInput {
            messages: vec![llm_sdk::Message::user(vec![llm_sdk::Part::text(prompt)])],
            temperature: temperature.map(|t| t as f64),
            ..Default::default()
        };

        let response = self
            .model
            .generate(input)
            .await
            .map_err(|e| format!("Anthropic API error: {}", e))?;

        Ok(extract_text_from_response(&response))
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// 3. Google Gemini client
// ═══════════════════════════════════════════════════════════════════════════

pub struct GeminiClient {
    model: llm_sdk::google::GoogleModel,
    default_model_id: String,
}

impl GeminiClient {
    pub fn new(config: &Config) -> Result<Self, String> {
        let api_key = if !config.google_api_key.is_empty() {
            config.google_api_key.clone()
        } else {
            // Fall back to main API key if google-specific isn't set
            config.llm_api_key.clone()
        };

        let model = llm_sdk::google::GoogleModel::new(
            config.main_model.clone(),
            llm_sdk::google::GoogleModelOptions {
                api_key,
                ..Default::default()
            },
        );

        Ok(Self {
            model,
            default_model_id: config.main_model.clone(),
        })
    }
}

#[async_trait]
impl LlmClient for GeminiClient {
    async fn generate_completion(
        &self,
        prompt: &str,
        model: Option<&str>,
        temperature: Option<f32>,
    ) -> Result<String, String> {
        let _target_model = model.unwrap_or(&self.default_model_id);

        let input = llm_sdk::LanguageModelInput {
            messages: vec![llm_sdk::Message::user(vec![llm_sdk::Part::text(prompt)])],
            temperature: temperature.map(|t| t as f64),
            ..Default::default()
        };

        let response = self
            .model
            .generate(input)
            .await
            .map_err(|e| format!("Gemini API error: {}", e))?;

        Ok(extract_text_from_response(&response))
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// 4. GitHub Copilot client (via copilot-sdk)
// ═══════════════════════════════════════════════════════════════════════════

pub struct CopilotClient {
    _default_model_id: String,
    copilot_token: Option<String>,
}

impl CopilotClient {
    pub fn new(config: &Config) -> Result<Self, String> {
        Ok(Self {
            _default_model_id: config.main_model.clone(),
            copilot_token: config.copilot_token.clone(),
        })
    }
}

#[async_trait]
impl LlmClient for CopilotClient {
    async fn generate_completion(
        &self,
        prompt: &str,
        _model: Option<&str>,
        _temperature: Option<f32>,
    ) -> Result<String, String> {
        info!("Using GitHub Copilot provider");

        let client = copilot_sdk::Client::builder()
            .build()
            .map_err(|e| format!("Failed to create Copilot client: {}", e))?;

        client
            .start()
            .await
            .map_err(|e| format!("Failed to start Copilot client: {}", e))?;

        // Verify authentication
        let auth = client
            .get_auth_status()
            .await
            .map_err(|e| format!("Failed to check Copilot auth status: {}", e))?;
        info!("Copilot auth status: {:?}", auth);

        // Build session config, optionally with BYOK token
        let session_config = if let Some(ref token) = self.copilot_token {
            copilot_sdk::SessionConfig {
                provider: Some(copilot_sdk::ProviderConfig {
                    base_url: "https://api.githubcopilot.com".to_string(),
                    provider_type: None,
                    wire_api: None,
                    api_key: Some(token.clone()),
                    bearer_token: None,
                    azure: None,
                }),
                ..Default::default()
            }
        } else {
            copilot_sdk::SessionConfig::default()
        };

        let session = client
            .create_session(session_config)
            .await
            .map_err(|e| format!("Failed to create Copilot session: {}", e))?;

        let response = session
            .send_and_collect(prompt, None)
            .await
            .map_err(|e| format!("Copilot generation failed: {}", e))?;

        client.stop().await;

        Ok(response)
    }
}
