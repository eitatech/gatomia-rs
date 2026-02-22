use clap::{Args, Subcommand};
use colored::*;
use gatomia_core::ConfigManager;

#[derive(Args)]
pub struct ConfigCommand {
    #[command(subcommand)]
    pub command: ConfigSubcommands,
}

#[derive(Subcommand)]
pub enum ConfigSubcommands {
    /// Show current configuration
    Show,
    /// Set a configuration value
    Set {
        /// LLM API key (stored securely in system keychain)
        #[arg(long)]
        api_key: Option<String>,
        /// LLM API base URL (e.g., https://api.anthropic.com)
        #[arg(long)]
        base_url: Option<String>,
        /// Primary model for documentation generation
        #[arg(long)]
        main_model: Option<String>,
        /// Model for module clustering (recommend top-tier)
        #[arg(long)]
        cluster_model: Option<String>,
        /// Fallback model for documentation generation
        #[arg(long)]
        fallback_model: Option<String>,
        /// LLM provider (default: openai)
        #[arg(long)]
        llm_provider: Option<String>,
        /// GitHub Copilot token (required if using copilot provider and not authenticated via CLI)
        #[arg(long)]
        copilot_token: Option<String>,
        /// Maximum tokens for LLM response
        #[arg(long)]
        max_tokens: Option<usize>,
        /// Maximum tokens per module for clustering
        #[arg(long)]
        max_token_per_module: Option<usize>,
        /// Maximum tokens per leaf module
        #[arg(long)]
        max_token_per_leaf_module: Option<usize>,
        /// Maximum depth for hierarchical decomposition
        #[arg(long)]
        max_depth: Option<usize>,
        /// Enable OpenRouter reasoning tokens
        #[arg(long)]
        include_reasoning: bool,
    },
    /// Validate configuration and test LLM API connectivity
    Validate {
        /// Quick validation (skip API connectivity test)
        #[arg(long)]
        quick: bool,
        /// Show detailed validation steps
        #[arg(short, long)]
        verbose: bool,
    },
}

pub async fn execute(args: &ConfigCommand) -> anyhow::Result<()> {
    let manager = ConfigManager::new();

    match &args.command {
        ConfigSubcommands::Show => show_config(&manager),
        ConfigSubcommands::Set {
            api_key,
            base_url,
            main_model,
            cluster_model,
            fallback_model,
            llm_provider,
            copilot_token,
            max_tokens,
            max_token_per_module,
            max_token_per_leaf_module,
            max_depth,
            include_reasoning,
        } => set_config(
            &manager,
            api_key.as_deref(),
            base_url.as_deref(),
            main_model.as_deref(),
            cluster_model.as_deref(),
            fallback_model.as_deref(),
            llm_provider.as_deref(),
            copilot_token.as_deref(),
            *max_tokens,
            *max_token_per_module,
            *max_token_per_leaf_module,
            *max_depth,
            *include_reasoning,
        ),
        ConfigSubcommands::Validate { quick, verbose } => {
            validate_config(&manager, *quick, *verbose).await
        }
    }
}

fn show_config(manager: &ConfigManager) -> anyhow::Result<()> {
    let config = manager.load_config(None)?;
    let path = manager.config_file_path();

    println!("{}", "GatomIA Configuration".bold());
    println!("{}", "━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━".dimmed());
    println!();

    println!("{}", "Credentials".bold());
    let mut api_key_display = "(not set)".to_string();
    let mut api_key_source = "".to_string();

    // Check keychain vs config
    if let Some(key) = manager.get_secret("llm_api_key") {
        api_key_display = gatomia_core::validation::mask_api_key(&key);
        api_key_source = " (in system keychain)".to_string();
    } else if !config.llm_api_key.is_empty() {
        api_key_display = gatomia_core::validation::mask_api_key(&config.llm_api_key);
        api_key_source = " (in config file)".to_string();
    }

    println!(
        "  {:<18} {}{}",
        "API Key:",
        api_key_display,
        api_key_source.dimmed()
    );
    println!();

    println!("{}", "API Settings".bold());
    println!("  {:<18} {}", "Provider:", config.llm_provider);
    println!("  {:<18} {}", "Base URL:", config.llm_base_url);
    println!("  {:<18} {}", "Main Model:", config.main_model);
    println!("  {:<18} {}", "Cluster Model:", config.cluster_model);
    println!("  {:<18} {}", "Fallback Model:", config.fallback_model);
    println!(
        "  {:<18} {}",
        "Include Reasoning:",
        if config.include_reasoning {
            "True"
        } else {
            "False"
        }
    );
    println!();

    println!("{}", "Output Settings".bold());
    println!("  {:<18} {}", "Default Output:", config.docs_dir);
    println!();

    println!("{}", "Token Settings".bold());
    println!("  {:<24} {}", "Max Tokens:", config.max_tokens);
    println!(
        "  {:<24} {}",
        "Max Token/Module:", config.max_token_per_module
    );
    println!(
        "  {:<24} {}",
        "Max Token/Leaf Module:", config.max_token_per_leaf_module
    );
    println!();

    println!("{}", "Decomposition Settings".bold());
    println!("  {:<24} {}", "Max Depth:", config.max_depth);
    println!();

    println!("{}", "Agent Instructions".bold());
    if config.agent_instructions.is_some() {
        println!("  Custom instructions active");
    } else {
        println!("  Using defaults (no custom settings)");
    }
    println!();

    println!("Configuration file: {}", path.display());

    Ok(())
}

fn set_config(
    manager: &ConfigManager,
    api_key: Option<&str>,
    base_url: Option<&str>,
    main_model: Option<&str>,
    cluster_model: Option<&str>,
    fallback_model: Option<&str>,
    llm_provider: Option<&str>,
    copilot_token: Option<&str>,
    max_tokens: Option<usize>,
    max_token_per_module: Option<usize>,
    max_token_per_leaf_module: Option<usize>,
    max_depth: Option<usize>,
    include_reasoning: bool,
) -> anyhow::Result<()> {
    if let Some(key) = api_key {
        manager.set_secret("llm_api_key", key)?;
        println!("{} API key saved to system keychain", "✓".green());
    }
    if let Some(token) = copilot_token {
        manager.set_secret("copilot_token", token)?;
        println!("{} Copilot token saved to system keychain", "✓".green());
    }

    let mut config = manager.load_config(None).unwrap_or_default();

    if let Some(v) = base_url {
        config.llm_base_url = v.to_string();
    }
    if let Some(v) = main_model {
        config.main_model = v.to_string();
    }
    if let Some(v) = cluster_model {
        config.cluster_model = v.to_string();
    }
    if let Some(v) = fallback_model {
        config.fallback_model = v.to_string();
    }
    if let Some(v) = llm_provider {
        config.llm_provider = v.to_string();
    }
    if let Some(v) = max_tokens {
        config.max_tokens = v;
    }
    if let Some(v) = max_token_per_module {
        config.max_token_per_module = v;
    }
    if let Some(v) = max_token_per_leaf_module {
        config.max_token_per_leaf_module = v;
    }
    if let Some(v) = max_depth {
        config.max_depth = v;
    }
    if include_reasoning {
        config.include_reasoning = true;
    }

    manager.save_config(&config)?;
    println!("\nConfiguration updated successfully.");

    if !gatomia_core::validation::is_top_tier_model(&config.cluster_model) {
        println!();
        println!(
            "{} Cluster model '{}' is not a top-tier LLM. Documentation quality may be suboptimal.",
            "⚠️".yellow(),
            config.cluster_model
        );
        println!("   Recommended models: claude-opus, claude-sonnet, gpt-4, gpt-5, gemini-2.5");
    }

    Ok(())
}

async fn validate_config(
    manager: &ConfigManager,
    quick: bool,
    verbose: bool,
) -> anyhow::Result<()> {
    println!();
    println!("{}", "Validating configuration...".blue().bold());
    println!();

    // Step 1: Check config file
    if verbose {
        println!("[1/5] Checking configuration file...");
        println!("      Path: {}", manager.config_file_path().display());
    }

    let config = match manager.load_config(None) {
        Ok(c) => {
            if verbose {
                println!("      {} File exists", "✓".green());
                println!("      {} Valid JSON format", "✓".green());
            } else {
                println!("{} Configuration file exists", "✓".green());
            }
            c
        }
        Err(_) => {
            println!("{} Configuration file not found", "✗".red());
            println!();
            println!("Error: Configuration is incomplete. Run 'mia config set --help' for setup instructions.");
            std::process::exit(1);
        }
    };

    // Step 2: Check API key
    if verbose {
        println!();
        println!("[2/5] Checking API key...");
        let storage = if manager.get_secret("llm_api_key").is_some() {
            "system keychain"
        } else {
            "config file"
        };
        println!("      Storage: {}", storage);
    }

    let api_key = manager
        .get_secret("llm_api_key")
        .unwrap_or_else(|| config.llm_api_key.clone());

    if api_key.is_empty() && config.llm_provider != "copilot" {
        println!("{} API key missing", "✗".red());
        println!();
        println!("Error: API key not set. Run 'mia config set --api-key <key>'");
        std::process::exit(1);
    }

    if !api_key.is_empty() {
        if verbose {
            println!("      {} API key retrieved", "✓".green());
            println!("      {} Length: {} characters", "✓".green(), api_key.len());
        } else {
            println!("{} API key present", "✓".green());
        }
    } else if config.llm_provider == "copilot" {
        println!("{} API key not required for Copilot", "✓".green());
    }

    // Step 3: Check base URL
    if verbose {
        println!();
        println!("[3/5] Checking base URL...");
        println!("      URL: {}", config.llm_base_url);
    }

    if config.llm_base_url.is_empty() && config.llm_provider == "openai" {
        println!("{} Base URL not set", "✗".red());
        std::process::exit(1);
    }

    if !config.llm_base_url.is_empty() {
        match gatomia_core::validation::validate_url(&config.llm_base_url, false, true) {
            Ok(_) => {
                if verbose {
                    println!("      {} Valid HTTPS URL", "✓".green());
                } else {
                    println!("{} Base URL valid: {}", "✓".green(), config.llm_base_url);
                }
            }
            Err(e) => {
                println!("{} Invalid base URL: {:?}", "✗".red(), e);
                std::process::exit(1);
            }
        }
    } else if config.llm_provider == "copilot" {
        if verbose {
            println!("      {} Base URL not required for Copilot", "✓".green());
        }
    }

    // Step 4: Check models
    if verbose {
        println!();
        println!("[4/5] Checking model configuration...");
        println!("      Main model: {}", config.main_model);
        println!("      Cluster model: {}", config.cluster_model);
        println!("      Fallback model: {}", config.fallback_model);
    }

    if config.main_model.is_empty()
        || config.cluster_model.is_empty()
        || config.fallback_model.is_empty()
    {
        println!("{} Models not configured", "✗".red());
        std::process::exit(1);
    }

    if verbose {
        println!("      {} Models configured", "✓".green());
    } else {
        println!(
            "{} Main model configured: {}",
            "✓".green(),
            config.main_model
        );
        println!(
            "{} Cluster model configured: {}",
            "✓".green(),
            config.cluster_model
        );
        println!(
            "{} Fallback model configured: {}",
            "✓".green(),
            config.fallback_model
        );
    }

    if !gatomia_core::validation::is_top_tier_model(&config.cluster_model) {
        println!(
            "{} Cluster model is not top-tier. Consider using claude-sonnet-4 or gpt-4.",
            "⚠️".yellow()
        );
    }

    // Step 5: API connectivity test (unless --quick)
    if !quick {
        if verbose {
            println!();
            println!("[5/5] Testing API connectivity...");
        }

        if config.llm_provider == "copilot" {
            if verbose {
                println!(
                    "      {} Connectivity test skipped for Copilot (not yet implemented)",
                    "ℹ".yellow()
                );
            }
        } else {
            match gatomia_llm::create_llm_client(&config) {
                Ok(client) => {
                    // Try to generate a tiny completion to test connectivity
                    match client
                        .generate_completion("Test connection. Reply with 'ok'.", None, Some(0.1))
                        .await
                    {
                        Ok(_) => {
                            println!("{} API connectivity test successful", "✓".green());
                        }
                        Err(e) => {
                            println!("{} API connectivity test failed", "✗".red());
                            if verbose {
                                println!("      {} Error details: {:?}", "⚠️".yellow(), e);
                            }
                            std::process::exit(1);
                        }
                    }
                }
                Err(e) => {
                    println!(
                        "{} API connectivity test failed (client creation error)",
                        "✗".red()
                    );
                    if verbose {
                        println!("      {} Error details: {:?}", "⚠️".yellow(), e);
                    }
                    std::process::exit(1);
                }
            }
        }
    }

    println!();
    println!("{}", "✓ Configuration is valid!".green().bold());
    println!();

    Ok(())
}
