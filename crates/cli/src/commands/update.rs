use anyhow::{Context, Result};
use clap::Parser;
use log::{info, warn};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use gatomia_analyzer::CallGraphAnalyzer;
use gatomia_core::Config;
use gatomia_llm::create_llm_client;

#[derive(Parser, Debug, Clone)]
pub struct UpdateArgs {
    /// Partial filename to identify the document (e.g., 'wallet_domain')
    pub pattern: String,

    /// What to change (e.g., 'Add a diagram showing x'). If not provided, you will be prompted.
    pub instruction: Option<String>,

    /// Output directory containing the documentation
    #[arg(short, long, default_value = "docs")]
    pub output: String,

    /// Show detailed progress and debug information
    #[arg(short, long)]
    pub verbose: bool,

    /// Force re-analysis of dependencies before updating
    #[arg(short, long)]
    pub refresh: bool,
}

pub async fn execute(args: UpdateArgs, _config: &Config) -> Result<()> {
    let mut instruction = args.instruction;

    let config_mgr = gatomia_core::ConfigManager::new();
    let config = config_mgr
        .load_config(None)
        .unwrap_or_else(|_| Config::default());

    if config.llm_api_key.is_empty() {
        anyhow::bail!(
            "LLM API key is not configured. Run `mia config set llm_api_key <key>` first."
        );
    }

    config
        .validate()
        .context("Configuration validation failed")?;

    // Prompt for instruction if missing
    if instruction.is_none() {
        print!("Please enter your update instruction: ");
        io::stdout().flush()?;
        let mut input = String::new();
        io::stdin().read_line(&mut input)?;
        let trimmed = input.trim();
        if trimmed.is_empty() {
            warn!("No instruction provided. Exiting.");
            return Ok(());
        }
        instruction = Some(trimmed.to_string());
    }

    let instruction = instruction.unwrap();
    let repo_path = std::env::current_dir()?;
    let output_dir = repo_path.join(&args.output);

    info!("Target pattern: '{}'", args.pattern);
    info!("Instruction: '{}'", instruction);

    if args.refresh {
        info!("Refresh enabled: Dependencies will be re-analyzed.");
        let mut analyzer = CallGraphAnalyzer::new(repo_path.clone());
        let repo_analyzer =
            gatomia_analyzer::RepoAnalyzer::new(None, None).map_err(|e| anyhow::anyhow!(e))?;
        if let Ok(Some(ref tree)) = repo_analyzer.build_file_tree(&repo_path, &repo_path) {
            let code_files = analyzer.extract_code_files(tree);
            let _ = analyzer.analyze_code_files(&code_files);
        }
    }

    let (repo_structure, dependency_graph) = load_context(&output_dir);
    let repo_context = "(Context loaded from graphs)";

    let (target_file, mode) = resolve_file(&output_dir, &args.pattern)?;
    let current_content = if mode == "update" {
        std::fs::read_to_string(&target_file).unwrap_or_default()
    } else {
        String::new()
    };

    let prompt_engine = gatomia_llm::prompts::PromptEngine::new();
    let repo_structure_str = serde_json::to_string_pretty(&repo_structure).unwrap_or_default();
    let dependency_graph_str = serde_json::to_string_pretty(&dependency_graph).unwrap_or_default();

    let system_prompt = if mode == "update" {
        prompt_engine.render_update_doc_prompt(
            &current_content,
            &instruction,
            &repo_structure_str,
            &dependency_graph_str,
            repo_context,
        )
    } else {
        prompt_engine.render_create_doc_prompt(
            &instruction,
            &repo_structure_str,
            &dependency_graph_str,
            repo_context,
        )
    }
    .map_err(|e| anyhow::anyhow!("Failed to render prompt: {}", e))?;

    info!("Sending {} request to LLM...", mode.to_uppercase());

    let full_prompt = format!(
        "{}\n\nPlease {} the documentation as requested.",
        system_prompt, mode
    );

    let llm_client = create_llm_client(&config).map_err(|e| anyhow::anyhow!(e))?;
    let response = llm_client
        .generate_completion(&full_prompt, None, Some(0.2))
        .await
        .map_err(|e| anyhow::anyhow!(e))?;

    if response.len() < 10 {
        return Err(anyhow::anyhow!("LLM returned empty or invalid response"));
    }

    if let Some(parent) = target_file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&target_file, &response)?;

    println!("Successfully updated: {}", target_file.display());

    Ok(())
}

fn resolve_file(output_dir: &Path, pattern: &str) -> Result<(PathBuf, &'static str)> {
    if !output_dir.exists() {
        warn!(
            "Output directory {} does not exist. Switching to CREATION mode.",
            output_dir.display()
        );
        let mut new_pattern = pattern.to_string();
        if !new_pattern.ends_with(".md") {
            new_pattern.push_str(".md");
        }
        return Ok((output_dir.join(new_pattern), "create"));
    }

    let mut matches = Vec::new();
    for entry in walkdir::WalkDir::new(output_dir)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if entry.file_type().is_file() {
            let path = entry.path();
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.to_lowercase().contains(&pattern.to_lowercase()) && name.ends_with(".md") {
                    matches.push(path.to_path_buf());
                }
            }
        }
    }

    if matches.is_empty() {
        warn!(
            "File pattern '{}' not found. Switching to CREATION mode.",
            pattern
        );
        let mut new_pattern = pattern.to_string();
        if !new_pattern.ends_with(".md") {
            new_pattern.push_str(".md");
        }
        return Ok((output_dir.join(new_pattern), "create"));
    }

    if matches.len() > 1 {
        let exact_matches: Vec<_> = matches
            .iter()
            .filter(|f| {
                if let Some(name) = f.file_name().and_then(|n| n.to_str()) {
                    name == pattern || name == format!("{}.md", pattern)
                } else {
                    false
                }
            })
            .cloned()
            .collect();

        if exact_matches.len() == 1 {
            return Ok((exact_matches[0].clone(), "update"));
        }

        let match_names: Vec<_> = matches
            .iter()
            .take(5)
            .filter_map(|f| f.file_name().and_then(|n| n.to_str()))
            .collect();
        return Err(anyhow::anyhow!(
            "Multiple files match '{}': {}...\nPlease be more specific.",
            pattern,
            match_names.join(", ")
        ));
    }

    Ok((matches[0].clone(), "update"))
}

fn load_context(output_dir: &Path) -> (serde_json::Value, serde_json::Value) {
    let temp_dir = output_dir.join("temp");
    let mut repo_structure = serde_json::json!({});
    let mut dependency_graph = serde_json::json!({});

    let module_tree_path = temp_dir.join("module_tree.json");
    if module_tree_path.exists() {
        if let Ok(content) = std::fs::read_to_string(&module_tree_path) {
            if let Ok(json) = serde_json::from_str(&content) {
                repo_structure = json;
            }
        }
    }

    let dep_graph_dir = temp_dir.join("dependency_graphs");
    if dep_graph_dir.exists() {
        for entry in walkdir::WalkDir::new(dep_graph_dir)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            if entry.file_type().is_file()
                && entry.path().extension().and_then(|s| s.to_str()) == Some("json")
            {
                if let Ok(content) = std::fs::read_to_string(entry.path()) {
                    if let Ok(serde_json::Value::Object(map)) = serde_json::from_str(&content) {
                        if let serde_json::Value::Object(ref mut existing_map) = dependency_graph {
                            for (k, v) in map {
                                let mut simplified_node = serde_json::Map::new();
                                if let Some(v_obj) = v.as_object() {
                                    simplified_node.insert(
                                        "id".to_string(),
                                        v_obj.get("id").cloned().unwrap_or(serde_json::Value::Null),
                                    );
                                    simplified_node.insert(
                                        "name".to_string(),
                                        v_obj
                                            .get("name")
                                            .cloned()
                                            .unwrap_or(serde_json::Value::Null),
                                    );
                                    simplified_node.insert(
                                        "type".to_string(),
                                        v_obj
                                            .get("component_type")
                                            .cloned()
                                            .unwrap_or(serde_json::Value::Null),
                                    );
                                    simplified_node.insert(
                                        "depends_on".to_string(),
                                        v_obj
                                            .get("depends_on")
                                            .cloned()
                                            .unwrap_or(serde_json::json!([])),
                                    );
                                }
                                existing_map.insert(k, serde_json::Value::Object(simplified_node));
                            }
                        }
                    }
                }
            }
        }
    }

    (repo_structure, dependency_graph)
}
