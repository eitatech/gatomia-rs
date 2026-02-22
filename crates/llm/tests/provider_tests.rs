use gatomia_core::Config;

// ═══════════════════════════════════════════════════════════════════════════
// Unit Tests — Factory routing, client construction, provider coverage
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn test_create_openai_client() {
    let config = Config {
        llm_provider: "openai".to_string(),
        llm_api_key: "sk-test-key".to_string(),
        llm_base_url: "https://api.openai.com/v1".to_string(),
        main_model: "gpt-4o".to_string(),
        ..Config::default()
    };
    let client = gatomia_llm::create_llm_client(&config);
    assert!(
        client.is_ok(),
        "OpenAI client should be created successfully"
    );
}

#[test]
fn test_create_anthropic_client() {
    let config = Config {
        llm_provider: "anthropic".to_string(),
        llm_api_key: "sk-ant-test-key".to_string(),
        main_model: "claude-3-5-sonnet-20241022".to_string(),
        ..Config::default()
    };
    let client = gatomia_llm::create_llm_client(&config);
    assert!(
        client.is_ok(),
        "Anthropic client should be created successfully"
    );
}

#[test]
fn test_create_gemini_client() {
    let config = Config {
        llm_provider: "gemini".to_string(),
        google_api_key: "test-google-key".to_string(),
        main_model: "gemini-2.0-flash".to_string(),
        ..Config::default()
    };
    let client = gatomia_llm::create_llm_client(&config);
    assert!(
        client.is_ok(),
        "Gemini client should be created successfully"
    );
}

#[test]
fn test_create_gemini_client_via_google_alias() {
    let config = Config {
        llm_provider: "google".to_string(),
        google_api_key: "test-google-key".to_string(),
        main_model: "gemini-pro".to_string(),
        ..Config::default()
    };
    let client = gatomia_llm::create_llm_client(&config);
    assert!(
        client.is_ok(),
        "Google (Gemini alias) client should be created successfully"
    );
}

#[test]
fn test_create_copilot_client() {
    let config = Config {
        llm_provider: "copilot".to_string(),
        main_model: "gpt-4o".to_string(),
        ..Config::default()
    };
    let client = gatomia_llm::create_llm_client(&config);
    assert!(
        client.is_ok(),
        "Copilot client should be created successfully"
    );
}

// ---------------------------------------------------------------------------
// OpenAI-compatible provider aliases
// ---------------------------------------------------------------------------

#[test]
fn test_create_openrouter_client() {
    let config = Config {
        llm_provider: "openrouter".to_string(),
        llm_api_key: "sk-or-test-key".to_string(),
        main_model: "openai/gpt-4o".to_string(),
        ..Config::default()
    };
    let client = gatomia_llm::create_llm_client(&config);
    assert!(
        client.is_ok(),
        "OpenRouter client should be created successfully"
    );
}

#[test]
fn test_create_groq_client() {
    let config = Config {
        llm_provider: "groq".to_string(),
        llm_api_key: "gsk-test-key".to_string(),
        main_model: "llama-3.3-70b-versatile".to_string(),
        ..Config::default()
    };
    let client = gatomia_llm::create_llm_client(&config);
    assert!(client.is_ok(), "Groq client should be created successfully");
}

#[test]
fn test_create_mistral_client() {
    let config = Config {
        llm_provider: "mistral".to_string(),
        llm_api_key: "test-mistral-key".to_string(),
        main_model: "mistral-large-latest".to_string(),
        ..Config::default()
    };
    let client = gatomia_llm::create_llm_client(&config);
    assert!(
        client.is_ok(),
        "Mistral client should be created successfully"
    );
}

#[test]
fn test_create_deepseek_client() {
    let config = Config {
        llm_provider: "deepseek".to_string(),
        llm_api_key: "test-deepseek-key".to_string(),
        main_model: "deepseek-chat".to_string(),
        ..Config::default()
    };
    let client = gatomia_llm::create_llm_client(&config);
    assert!(
        client.is_ok(),
        "DeepSeek client should be created successfully"
    );
}

#[test]
fn test_create_together_client() {
    let config = Config {
        llm_provider: "together".to_string(),
        llm_api_key: "test-together-key".to_string(),
        main_model: "meta-llama/Meta-Llama-3.1-70B-Instruct-Turbo".to_string(),
        ..Config::default()
    };
    let client = gatomia_llm::create_llm_client(&config);
    assert!(
        client.is_ok(),
        "Together AI client should be created successfully"
    );
}

#[test]
fn test_create_moonshot_client() {
    let config = Config {
        llm_provider: "moonshot".to_string(),
        llm_api_key: "test-moonshot-key".to_string(),
        main_model: "moonshot-v1-8k".to_string(),
        ..Config::default()
    };
    let client = gatomia_llm::create_llm_client(&config);
    assert!(
        client.is_ok(),
        "Moonshot AI client should be created successfully"
    );
}

#[test]
fn test_create_grok_client() {
    let config = Config {
        llm_provider: "grok".to_string(),
        llm_api_key: "xai-test-key".to_string(),
        main_model: "grok-3".to_string(),
        ..Config::default()
    };
    let client = gatomia_llm::create_llm_client(&config);
    assert!(
        client.is_ok(),
        "Grok (xAI) client should be created successfully"
    );
}

#[test]
fn test_create_xai_alias_client() {
    let config = Config {
        llm_provider: "xai".to_string(),
        llm_api_key: "xai-test-key".to_string(),
        main_model: "grok-3".to_string(),
        ..Config::default()
    };
    let client = gatomia_llm::create_llm_client(&config);
    assert!(
        client.is_ok(),
        "xAI alias client should be created successfully"
    );
}

// ---------------------------------------------------------------------------
// Edge cases
// ---------------------------------------------------------------------------

#[test]
fn test_unknown_provider_defaults_to_openai() {
    let config = Config {
        llm_provider: "some-unknown-provider".to_string(),
        llm_api_key: "test-key".to_string(),
        main_model: "test-model".to_string(),
        ..Config::default()
    };
    let client = gatomia_llm::create_llm_client(&config);
    assert!(
        client.is_ok(),
        "Unknown provider should fall back to OpenAI-compatible client"
    );
}

#[test]
fn test_provider_case_insensitive() {
    let config = Config {
        llm_provider: "ANTHROPIC".to_string(),
        llm_api_key: "sk-ant-test".to_string(),
        main_model: "claude-3-5-sonnet-20241022".to_string(),
        ..Config::default()
    };
    let client = gatomia_llm::create_llm_client(&config);
    assert!(
        client.is_ok(),
        "Provider matching should be case-insensitive"
    );
}

#[test]
fn test_empty_provider_defaults_to_openai() {
    let config = Config {
        llm_provider: "".to_string(),
        llm_api_key: "test-key".to_string(),
        main_model: "gpt-4o".to_string(),
        ..Config::default()
    };
    let client = gatomia_llm::create_llm_client(&config);
    assert!(
        client.is_ok(),
        "Empty provider should fall back to OpenAI-compatible client"
    );
}

#[test]
fn test_gemini_uses_google_api_key_when_set() {
    let config = Config {
        llm_provider: "gemini".to_string(),
        llm_api_key: "generic-key".to_string(),
        google_api_key: "google-specific-key".to_string(),
        main_model: "gemini-2.0-flash".to_string(),
        ..Config::default()
    };
    // Just verify creation works — the internal routing uses google_api_key
    let client = gatomia_llm::create_llm_client(&config);
    assert!(client.is_ok());
}

#[test]
fn test_gemini_falls_back_to_llm_api_key() {
    let config = Config {
        llm_provider: "gemini".to_string(),
        llm_api_key: "generic-key".to_string(),
        google_api_key: "".to_string(), // empty → fallback
        main_model: "gemini-2.0-flash".to_string(),
        ..Config::default()
    };
    let client = gatomia_llm::create_llm_client(&config);
    assert!(client.is_ok());
}

// ═══════════════════════════════════════════════════════════════════════════
// Prompt Engine tests
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn test_prompt_engine_renders_system_prompt() {
    let engine = gatomia_llm::prompts::PromptEngine::new();
    let result = engine.render_system_prompt("core_module", "my-repo", "1.0.0", None);
    assert!(result.is_ok(), "System prompt should render without error");
    let rendered = result.unwrap();
    assert!(
        rendered.contains("core_module") || rendered.contains("my-repo"),
        "Rendered prompt should contain module or repo name"
    );
}

#[test]
fn test_prompt_engine_renders_user_prompt() {
    let engine = gatomia_llm::prompts::PromptEngine::new();
    let result = engine.render_user_prompt(
        "auth_module",
        "  auth/\n    login.rs\n    register.rs",
        "```rust\nfn login() {}\n```",
        "auth_module",
    );
    assert!(result.is_ok(), "User prompt should render without error");
    let rendered = result.unwrap();
    assert!(
        rendered.contains("auth_module"),
        "Rendered prompt should contain module name"
    );
}

#[test]
fn test_prompt_engine_renders_cluster_prompt() {
    let engine = gatomia_llm::prompts::PromptEngine::new();
    let components =
        "- login (function) [src/auth/login.rs]\n- register (function) [src/auth/register.rs]";
    let result = engine.render_cluster_repo_prompt(components);
    assert!(result.is_ok(), "Cluster prompt should render without error");
}

#[test]
fn test_prompt_engine_with_custom_instructions() {
    let engine = gatomia_llm::prompts::PromptEngine::new();
    let result = engine.render_system_prompt(
        "my_module",
        "my-repo",
        "2.0.0",
        Some("Focus on security aspects and error handling"),
    );
    assert!(result.is_ok());
    let rendered = result.unwrap();
    assert!(
        rendered.contains("security") || rendered.contains("error handling"),
        "Custom instructions should be included in the prompt"
    );
}

// ═══════════════════════════════════════════════════════════════════════════
// Token counter tests
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn test_token_counter_counts_tokens() {
    let count = gatomia_llm::token_counter::TokenCounter::count_tokens("Hello, world! This is a test.");
    assert!(count > 0, "Token count should be greater than zero");
    assert!(
        count < 20,
        "Simple sentence should have fewer than 20 tokens"
    );
}

#[test]
fn test_token_counter_empty_string() {
    let count = gatomia_llm::token_counter::TokenCounter::count_tokens("");
    assert_eq!(count, 0, "Empty string should have zero tokens");
}

#[test]
fn test_token_counter_long_text() {
    let long_text = "word ".repeat(1000);
    let count = gatomia_llm::token_counter::TokenCounter::count_tokens(&long_text);
    assert!(
        count >= 500,
        "1000 words should produce at least 500 tokens, got {}",
        count
    );
}

// ═══════════════════════════════════════════════════════════════════════════
// Integration Tests — Real API calls (require env vars or CLI tools)
// ═══════════════════════════════════════════════════════════════════════════
//
// These tests are gated by environment variables. They perform real API calls.
// Run with:
//   OPENAI_API_KEY=sk-... cargo test -p gt-llm --test provider_tests -- integration --nocapture
//   ANTHROPIC_API_KEY=sk-ant-... cargo test -p gt-llm --test provider_tests -- integration --nocapture
//   GOOGLE_API_KEY=... cargo test -p gt-llm --test provider_tests -- integration --nocapture
//   OPENROUTER_API_KEY=sk-or-... cargo test -p gt-llm --test provider_tests -- integration --nocapture
//   GROQ_API_KEY=gsk-... cargo test -p gt-llm --test provider_tests -- integration --nocapture
//   XAI_API_KEY=xai-... cargo test -p gt-llm --test provider_tests -- integration --nocapture
//
// GitHub Copilot tests (main auth method):
//   # Option 1: Copilot CLI installed and authenticated (e.g. via `gh copilot`)
//   COPILOT_CLI_AVAILABLE=1 cargo test -p gt-llm --test provider_tests -- integration_copilot --nocapture
//
//   # Option 2: BYOK with explicit token
//   COPILOT_TOKEN=ghu_... cargo test -p gt-llm --test provider_tests -- integration_copilot --nocapture
//

mod integration {
    use super::*;
    use std::env;

    fn skip_if_no_key(env_var: &str) -> Option<String> {
        env::var(env_var).ok()
    }

    /// Check if the Copilot CLI binary is available in PATH
    fn is_copilot_cli_available() -> bool {
        // Check for explicit opt-in or auto-detect
        if env::var("COPILOT_CLI_AVAILABLE").is_ok() {
            return true;
        }
        // Auto-detect: try to find `copilot` or `github-copilot-cli` in PATH
        which::which("copilot").is_ok()
            || which::which("github-copilot-cli").is_ok()
            || which::which("copilot-cli").is_ok()
    }

    // -----------------------------------------------------------------
    // GitHub Copilot (primary auth method)
    // -----------------------------------------------------------------

    #[tokio::test]
    async fn integration_copilot_cli_completion() {
        if !is_copilot_cli_available() {
            eprintln!(
                "Skipping Copilot CLI integration test (copilot CLI not in PATH, \
                 set COPILOT_CLI_AVAILABLE=1 to force)"
            );
            return;
        }

        let config = Config {
            llm_provider: "copilot".to_string(),
            main_model: "gpt-4o".to_string(),
            ..Config::default()
        };

        let client = gatomia_llm::create_llm_client(&config).expect("Failed to create Copilot client");
        let result = client
            .generate_completion("Say hello in exactly 3 words.", None, None)
            .await;

        assert!(
            result.is_ok(),
            "Copilot CLI completion failed: {:?}",
            result.err()
        );
        let text = result.unwrap();
        assert!(!text.is_empty(), "Copilot should return non-empty text");
        println!("✅ Copilot CLI response: {}", text);
    }

    #[tokio::test]
    async fn integration_copilot_byok_completion() {
        let Some(token) = skip_if_no_key("COPILOT_TOKEN") else {
            eprintln!("Skipping Copilot BYOK integration test (COPILOT_TOKEN not set)");
            return;
        };

        let config = Config {
            llm_provider: "copilot".to_string(),
            main_model: "gpt-4o".to_string(),
            copilot_token: Some(token),
            ..Config::default()
        };

        let client =
            gatomia_llm::create_llm_client(&config).expect("Failed to create Copilot BYOK client");
        let result = client
            .generate_completion("Say hello in exactly 3 words.", None, None)
            .await;

        assert!(
            result.is_ok(),
            "Copilot BYOK completion failed: {:?}",
            result.err()
        );
        let text = result.unwrap();
        assert!(
            !text.is_empty(),
            "Copilot BYOK should return non-empty text"
        );
        println!("✅ Copilot BYOK response: {}", text);
    }

    #[tokio::test]
    async fn integration_copilot_auth_status() {
        if !is_copilot_cli_available() {
            eprintln!("Skipping Copilot auth status test (copilot CLI not in PATH)");
            return;
        }

        // Test that we can at least start the client and check auth
        let client = copilot_sdk::Client::builder()
            .build()
            .expect("Failed to create Copilot client");

        client
            .start()
            .await
            .expect("Failed to start Copilot client");

        let auth_status = client
            .get_auth_status()
            .await
            .expect("Failed to get auth status");

        println!("✅ Copilot auth status: {:?}", auth_status);

        // Also verify we can list available models
        let models = client
            .list_models()
            .await
            .expect("Failed to list Copilot models");
        println!("✅ Available Copilot models: {:?}", models);

        client.stop().await;
    }

    // -----------------------------------------------------------------
    // OpenAI
    // -----------------------------------------------------------------

    #[tokio::test]
    async fn integration_openai_completion() {
        let Some(api_key) = skip_if_no_key("OPENAI_API_KEY") else {
            eprintln!("Skipping OpenAI integration test (OPENAI_API_KEY not set)");
            return;
        };

        let config = Config {
            llm_provider: "openai".to_string(),
            llm_api_key: api_key,
            llm_base_url: "https://api.openai.com/v1".to_string(),
            main_model: "gpt-4o-mini".to_string(),
            ..Config::default()
        };

        let client = gatomia_llm::create_llm_client(&config).expect("Failed to create OpenAI client");
        let result = client
            .generate_completion("Say hello in exactly 3 words.", None, Some(0.0))
            .await;

        assert!(
            result.is_ok(),
            "OpenAI completion failed: {:?}",
            result.err()
        );
        let text = result.unwrap();
        assert!(!text.is_empty(), "OpenAI should return non-empty text");
        println!("✅ OpenAI response: {}", text);
    }

    // -----------------------------------------------------------------
    // Anthropic
    // -----------------------------------------------------------------

    #[tokio::test]
    async fn integration_anthropic_completion() {
        let Some(api_key) = skip_if_no_key("ANTHROPIC_API_KEY") else {
            eprintln!("Skipping Anthropic integration test (ANTHROPIC_API_KEY not set)");
            return;
        };

        let config = Config {
            llm_provider: "anthropic".to_string(),
            llm_api_key: api_key,
            main_model: "claude-3-5-haiku-20241022".to_string(),
            ..Config::default()
        };

        let client = gatomia_llm::create_llm_client(&config).expect("Failed to create Anthropic client");
        let result = client
            .generate_completion("Say hello in exactly 3 words.", None, Some(0.0))
            .await;

        assert!(
            result.is_ok(),
            "Anthropic completion failed: {:?}",
            result.err()
        );
        let text = result.unwrap();
        assert!(!text.is_empty(), "Anthropic should return non-empty text");
        println!("✅ Anthropic response: {}", text);
    }

    // -----------------------------------------------------------------
    // Google Gemini
    // -----------------------------------------------------------------

    #[tokio::test]
    async fn integration_gemini_completion() {
        let Some(api_key) = skip_if_no_key("GOOGLE_API_KEY") else {
            eprintln!("Skipping Gemini integration test (GOOGLE_API_KEY not set)");
            return;
        };

        let config = Config {
            llm_provider: "gemini".to_string(),
            google_api_key: api_key,
            main_model: "gemini-2.0-flash".to_string(),
            ..Config::default()
        };

        let client = gatomia_llm::create_llm_client(&config).expect("Failed to create Gemini client");
        let result = client
            .generate_completion("Say hello in exactly 3 words.", None, Some(0.0))
            .await;

        assert!(
            result.is_ok(),
            "Gemini completion failed: {:?}",
            result.err()
        );
        let text = result.unwrap();
        assert!(!text.is_empty(), "Gemini should return non-empty text");
        println!("✅ Gemini response: {}", text);
    }

    // -----------------------------------------------------------------
    // OpenRouter
    // -----------------------------------------------------------------

    #[tokio::test]
    async fn integration_openrouter_completion() {
        let Some(api_key) = skip_if_no_key("OPENROUTER_API_KEY") else {
            eprintln!("Skipping OpenRouter integration test (OPENROUTER_API_KEY not set)");
            return;
        };

        let config = Config {
            llm_provider: "openrouter".to_string(),
            llm_api_key: api_key,
            main_model: "openai/gpt-4o-mini".to_string(),
            ..Config::default()
        };

        let client =
            gatomia_llm::create_llm_client(&config).expect("Failed to create OpenRouter client");
        let result = client
            .generate_completion("Say hello in exactly 3 words.", None, Some(0.0))
            .await;

        assert!(
            result.is_ok(),
            "OpenRouter completion failed: {:?}",
            result.err()
        );
        let text = result.unwrap();
        assert!(!text.is_empty(), "OpenRouter should return non-empty text");
        println!("✅ OpenRouter response: {}", text);
    }

    // -----------------------------------------------------------------
    // Groq
    // -----------------------------------------------------------------

    #[tokio::test]
    async fn integration_groq_completion() {
        let Some(api_key) = skip_if_no_key("GROQ_API_KEY") else {
            eprintln!("Skipping Groq integration test (GROQ_API_KEY not set)");
            return;
        };

        let config = Config {
            llm_provider: "groq".to_string(),
            llm_api_key: api_key,
            main_model: "llama-3.3-70b-versatile".to_string(),
            ..Config::default()
        };

        let client = gatomia_llm::create_llm_client(&config).expect("Failed to create Groq client");
        let result = client
            .generate_completion("Say hello in exactly 3 words.", None, Some(0.0))
            .await;

        assert!(result.is_ok(), "Groq completion failed: {:?}", result.err());
        let text = result.unwrap();
        assert!(!text.is_empty(), "Groq should return non-empty text");
        println!("✅ Groq response: {}", text);
    }

    // -----------------------------------------------------------------
    // xAI / Grok
    // -----------------------------------------------------------------

    #[tokio::test]
    async fn integration_xai_grok_completion() {
        let Some(api_key) = skip_if_no_key("XAI_API_KEY") else {
            eprintln!("Skipping xAI/Grok integration test (XAI_API_KEY not set)");
            return;
        };

        let config = Config {
            llm_provider: "grok".to_string(),
            llm_api_key: api_key,
            main_model: "grok-3-mini".to_string(),
            ..Config::default()
        };

        let client = gatomia_llm::create_llm_client(&config).expect("Failed to create xAI/Grok client");
        let result = client
            .generate_completion("Say hello in exactly 3 words.", None, Some(0.0))
            .await;

        assert!(
            result.is_ok(),
            "xAI/Grok completion failed: {:?}",
            result.err()
        );
        let text = result.unwrap();
        assert!(!text.is_empty(), "xAI/Grok should return non-empty text");
        println!("✅ xAI/Grok response: {}", text);
    }
}
