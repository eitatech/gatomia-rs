use anyhow::{Context, Result};
use clap::Args;
use gt_core::{Config, ConfigManager};
use indicatif::{MultiProgress, ProgressBar, ProgressStyle};
use log::{debug, info, warn};
use std::collections::HashMap;
use std::env;
use std::path::PathBuf;

#[derive(Args, Debug, Clone)]
pub struct GenerateArgs {
    /// Output directory for generated documentation (default: ./docs)
    #[arg(short, long, default_value = "docs")]
    pub output: String,

    /// Create a new git branch for documentation changes
    #[arg(long)]
    pub create_branch: bool,

    /// Generate index.html for GitHub Pages deployment
    #[arg(long)]
    pub github_pages: bool,

    /// Force full regeneration, ignoring cache
    #[arg(long)]
    pub no_cache: bool,

    /// Comma-separated file patterns to include (e.g., '*.cs,*.py'). Overrides defaults.
    #[arg(short, long)]
    pub include: Option<String>,

    /// Comma-separated patterns to exclude (e.g., '*Tests*,*Specs*,test_*')
    #[arg(short, long)]
    pub exclude: Option<String>,

    /// Comma-separated modules/paths to focus on (e.g., 'src/core,src/api')
    #[arg(short, long)]
    pub focus: Option<String>,

    /// Type of documentation to generate
    #[arg(short = 't', long, value_parser = ["api", "architecture", "user-guide", "developer"])]
    pub doc_type: Option<String>,

    /// Custom instructions for the documentation agent
    #[arg(long)]
    pub instructions: Option<String>,

    /// Show detailed progress and debug information
    #[arg(short, long)]
    pub verbose: bool,

    /// Fallback model to use (overrides config)
    #[arg(long)]
    pub fallback_model: Option<String>,

    /// Maximum tokens for LLM response (overrides config)
    #[arg(long)]
    pub max_tokens: Option<u32>,

    /// Maximum tokens per module for clustering (overrides config)
    #[arg(long)]
    pub max_token_per_module: Option<u32>,

    /// Maximum tokens per leaf module (overrides config)
    #[arg(long)]
    pub max_token_per_leaf_module: Option<u32>,

    /// Maximum depth for hierarchical decomposition (overrides config)
    #[arg(long)]
    pub max_depth: Option<u32>,
}

pub async fn execute(args: GenerateArgs, _config: &Config) -> Result<()> {
    // -------------------------------------------------------------------
    // 0. Load persisted config, apply CLI overrides
    // -------------------------------------------------------------------
    let config_mgr = ConfigManager::new();
    let mut config = config_mgr
        .load_config(None)
        .unwrap_or_else(|_| Config::default());

    let repo_path = env::current_dir().context("Failed to get current directory")?;
    config.repo_path = repo_path.to_string_lossy().to_string();

    let output_dir = PathBuf::from(&args.output);
    std::fs::create_dir_all(&output_dir)?;
    let output_dir = std::fs::canonicalize(&output_dir).unwrap_or(PathBuf::from(&args.output));
    config.output_dir = output_dir.to_string_lossy().to_string();

    // Apply CLI overrides
    if let Some(fb) = &args.fallback_model {
        config.fallback_model = fb.clone();
    }
    if let Some(mt) = args.max_tokens {
        config.max_tokens = mt as usize;
    }
    if let Some(mtm) = args.max_token_per_module {
        config.max_token_per_module = mtm as usize;
    }
    if let Some(mtlm) = args.max_token_per_leaf_module {
        config.max_token_per_leaf_module = mtlm as usize;
    }
    if let Some(md) = args.max_depth {
        config.max_depth = md as usize;
    }

    // Validate that LLM is configured
    if config.llm_api_key.is_empty() {
        anyhow::bail!(
            "LLM API key is not configured. Run `mia config set llm_api_key <key>` first."
        );
    }

    // -------------------------------------------------------------------
    // 1. Setup progress
    // -------------------------------------------------------------------
    let multi = MultiProgress::new();
    let overall_style =
        ProgressStyle::with_template("{prefix:.bold.dim} [{bar:40.cyan/blue}] {pos}/{len} {msg}")
            .unwrap()
            .progress_chars("█▉▊▋▌▍▎▏  ");

    let spinner_style = ProgressStyle::with_template("{prefix:.bold.dim} {spinner} {wide_msg}")
        .unwrap()
        .tick_chars("⠁⠂⠄⡀⢀⠠⠐⠈ ");

    let overall_pb = multi.add(ProgressBar::new(5));
    overall_pb.set_style(overall_style.clone());
    overall_pb.set_prefix("Overall");

    // -------------------------------------------------------------------
    // 2. Git branch (optional)
    // -------------------------------------------------------------------
    if args.create_branch {
        let branch_pb = multi.add(ProgressBar::new_spinner());
        branch_pb.set_style(spinner_style.clone());
        branch_pb.set_prefix("Git");
        branch_pb.set_message("Creating documentation branch...");

        if let Ok(git_manager) = gt_git::GitManager::new(&repo_path) {
            match git_manager.create_documentation_branch(false) {
                Ok(name) => {
                    branch_pb.finish_with_message(format!("Created branch: {}", name));
                }
                Err(e) => {
                    branch_pb.finish_with_message(format!("Failed: {}", e));
                    anyhow::bail!("Git operations failed: {}", e);
                }
            }
        } else {
            branch_pb.finish_with_message("Not a git repository, skipping branch creation.");
            warn!("Not a valid git repository; skipping branch creation.");
        }
    }

    // -------------------------------------------------------------------
    // 3. Stage 1 – Repository analysis
    // -------------------------------------------------------------------
    overall_pb.set_message("Analyzing repository...");
    let stage1_pb = multi.add(ProgressBar::new_spinner());
    stage1_pb.set_style(spinner_style.clone());
    stage1_pb.set_prefix("Stage 1");
    stage1_pb.set_message("Scanning file tree...");

    let includes = args.include.as_deref().map(|s| {
        s.split(',')
            .map(|p| p.trim().to_string())
            .collect::<Vec<_>>()
    });
    let excludes = args.exclude.as_deref().map(|s| {
        s.split(',')
            .map(|p| p.trim().to_string())
            .collect::<Vec<_>>()
    });

    let repo_analyzer = gt_analyzer::RepoAnalyzer::new(includes.clone(), excludes.clone())
        .context("Failed to create repo analyzer")?;

    let repo_structure = repo_analyzer
        .analyze_repository_structure(&repo_path)
        .context("Failed to analyze repository structure")?;

    // Save repo structure
    let structure_path = output_dir.join("repo_structure.json");
    std::fs::write(
        &structure_path,
        serde_json::to_string_pretty(&repo_structure)?,
    )?;

    stage1_pb.set_message("Building call graph...");

    let file_tree_value = &repo_structure["file_tree"];
    let file_tree: Option<gt_analyzer::FileTreeNode> =
        serde_json::from_value(file_tree_value.clone()).ok();

    let mut components: HashMap<String, gt_analyzer::Node> = HashMap::new();

    if let Some(ref tree) = file_tree {
        let mut call_graph = gt_analyzer::CallGraphAnalyzer::new(repo_path.clone());
        let code_files = call_graph.extract_code_files(tree);

        stage1_pb.set_message(format!("Analyzing {} code files...", code_files.len()));

        if let Err(e) = call_graph.analyze_code_files(&code_files) {
            warn!("Call graph analysis encountered errors: {}", e);
        }

        for (id, node) in &call_graph.functions {
            components.insert(id.clone(), node.clone());
        }

        // Save dependency graph
        let dep_graph = gt_analyzer::build_graph_from_components(&components);
        let dep_graph_path = output_dir.join("dependency_graph.json");
        std::fs::write(&dep_graph_path, serde_json::to_string_pretty(&dep_graph)?)?;
    }

    stage1_pb.finish_with_message(format!("Found {} components", components.len()));
    overall_pb.inc(1);

    // -------------------------------------------------------------------
    // 4. Stage 2 – Identify leaf nodes & clustering
    // -------------------------------------------------------------------
    overall_pb.set_message("Clustering modules...");
    let stage2_pb = multi.add(ProgressBar::new_spinner());
    stage2_pb.set_style(spinner_style.clone());
    stage2_pb.set_prefix("Stage 2");
    stage2_pb.set_message("Building dependency graph...");

    let dep_graph = gt_analyzer::build_graph_from_components(&components);
    let leaf_nodes = gt_analyzer::get_leaf_nodes(&dep_graph, &components);

    stage2_pb.set_message(format!("Identified {} leaf nodes", leaf_nodes.len()));

    // Save leaf nodes list
    let leaf_nodes_path = output_dir.join("leaf_nodes.json");
    std::fs::write(&leaf_nodes_path, serde_json::to_string_pretty(&leaf_nodes)?)?;

    // Cluster modules using LLM
    stage2_pb.set_message("Clustering modules via LLM...");

    let module_tree_path = output_dir.join("module_tree.json");

    // Check cache first
    let module_tree: serde_json::Value = if !args.no_cache && module_tree_path.exists() {
        stage2_pb.set_message("Loading cached module tree...");
        let cached = std::fs::read_to_string(&module_tree_path)?;
        serde_json::from_str(&cached)?
    } else {
        // Build a prompt with leaf nodes for the LLM to cluster
        let llm_client = gt_llm::create_llm_client(&config)
            .map_err(|e| anyhow::anyhow!("Failed to create LLM client: {}", e))?;
        let prompt_engine = gt_llm::prompts::PromptEngine::new();

        let leaf_components_summary: String = leaf_nodes
            .iter()
            .filter_map(|id| {
                components.get(id).map(|node| {
                    format!(
                        "- {} ({}) [{}]",
                        node.get_display_name(),
                        node.component_type,
                        node.relative_path
                    )
                })
            })
            .collect::<Vec<_>>()
            .join("\n");

        let cluster_prompt = prompt_engine
            .render_cluster_repo_prompt(&leaf_components_summary)
            .map_err(|e| anyhow::anyhow!("Failed to render cluster prompt: {}", e))?;

        let response = llm_client
            .generate_completion(&cluster_prompt, Some(&config.cluster_model), Some(0.0))
            .await
            .map_err(|e| anyhow::anyhow!("LLM clustering failed: {}", e))?;

        // Try to parse the LLM response as JSON
        let tree: serde_json::Value = extract_json_from_response(&response)
            .map(|val| {
                if let Some(obj) = val.as_object() {
                    if obj.contains_key("modules") && obj["modules"].is_array() {
                        return val;
                    }
                    let modules: Vec<serde_json::Value> = obj
                        .into_iter()
                        .map(|(k, v)| {
                            let mut new_v = v.clone();
                            new_v["name"] = serde_json::json!(k);
                            new_v
                        })
                        .collect();
                    serde_json::json!({ "modules": modules })
                } else {
                    val
                }
            })
            .unwrap_or_else(|| {
                // Fallback: build a flat module tree
                serde_json::json!({
                    "modules": leaf_nodes.iter().map(|id| {
                        serde_json::json!({
                            "name": id,
                            "components": [id]
                        })
                    }).collect::<Vec<_>>()
                })
            });

        // Cache the result
        std::fs::write(&module_tree_path, serde_json::to_string_pretty(&tree)?)?;

        tree
    };

    stage2_pb.finish_with_message("Module clustering complete");
    overall_pb.inc(1);

    // -------------------------------------------------------------------
    // 5. Stage 3 – Documentation generation via LLM
    // -------------------------------------------------------------------
    overall_pb.set_message("Generating documentation...");

    let modules = module_tree
        .get("modules")
        .and_then(|m| m.as_array())
        .cloned()
        .unwrap_or_default();

    let mut state_manager = gt_core::StateManager::new(&output_dir);
    if args.no_cache {
        let _ = state_manager.clear_state();
    }

    let current_structure_hash = state_manager.calculate_structure_hash(&leaf_nodes);
    let last_structure_hash = state_manager.get_last_structure_hash();
    if last_structure_hash.as_deref() != Some(current_structure_hash.as_str()) {
        info!("File structure changed. Cached generation state might be invalidated.");
    }
    let _ = state_manager.set_structure_hash(&current_structure_hash);

    let doc_pb = multi.add(ProgressBar::new(modules.len() as u64));
    doc_pb.set_style(overall_style.clone());
    doc_pb.set_prefix("Stage 3");
    doc_pb.set_message("Generating docs...");

    let llm_client = gt_llm::create_llm_client(&config)
        .map_err(|e| anyhow::anyhow!("Failed to create LLM client: {}", e))?;
    let prompt_engine = gt_llm::prompts::PromptEngine::new();

    let docs_dir = output_dir.join("modules");
    std::fs::create_dir_all(&docs_dir)?;

    let repo_name = repo_path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();

    let mut repo_structure_for_overview = serde_json::Map::new();

    for module_value in &modules {
        let module_name = module_value
            .get("name")
            .and_then(|n| n.as_str())
            .unwrap_or("unknown");

        let module_components = module_value
            .get("components")
            .and_then(|c| c.as_array())
            .cloned()
            .unwrap_or_default();

        doc_pb.set_message(format!("{}", module_name));

        let module_components_str = module_components
            .iter()
            .filter_map(|c| c.as_str())
            .map(|s| s.to_string())
            .collect::<Vec<_>>();
        let module_hash = state_manager.calculate_structure_hash(&module_components_str);

        let doc_file = docs_dir.join(format!("{}.md", sanitize_filename(module_name)));

        // Check cache with StateManager
        let up_to_date = !args.no_cache
            && state_manager.is_module_up_to_date(module_name, &module_hash)
            && doc_file.exists();
        if up_to_date {
            doc_pb.inc(1);
            debug!("Skipping cached module: {}", module_name);
            let content = std::fs::read_to_string(&doc_file).unwrap_or_default();
            let summary = content.lines().take(50).collect::<Vec<_>>().join("\n");

            let mut summary_info = serde_json::Map::new();
            summary_info.insert("docs".to_string(), serde_json::json!(summary));
            repo_structure_for_overview
                .insert(module_name.to_string(), serde_json::json!(summary_info));
            continue;
        }

        // Gather source code for module components
        let formatted_code: String = module_components
            .iter()
            .filter_map(|comp_id| comp_id.as_str())
            .filter_map(|comp_id| components.get(comp_id))
            .map(|node| {
                let source = node
                    .source_code
                    .as_deref()
                    .unwrap_or("[source not available]");
                let docstring_part = if node.has_docstring && !node.docstring.trim().is_empty() {
                    format!("\nDocstring/Comments:\n{}\n", node.docstring)
                } else {
                    "".to_string()
                };
                format!(
                    "### {} ({}){}\n```\n{}\n```\n",
                    node.get_display_name(),
                    node.component_type,
                    docstring_part,
                    source
                )
            })
            .collect::<Vec<_>>()
            .join("\n");

        let module_tree_str =
            serde_json::to_string_pretty(&module_value).unwrap_or_else(|_| "{}".to_string());

        // Build prompt
        let system_prompt = prompt_engine
            .render_system_prompt(
                module_name,
                &repo_name,
                "0.1.0",
                args.instructions.as_deref(),
            )
            .map_err(|e| anyhow::anyhow!("Failed to render system prompt: {}", e))?;

        let user_prompt = prompt_engine
            .render_user_prompt(module_name, &module_tree_str, &formatted_code)
            .map_err(|e| anyhow::anyhow!("Failed to render user prompt: {}", e))?;

        let full_prompt = format!("{}\n\n{}", system_prompt, user_prompt);

        // Call LLM
        let mut generated = false;
        let mut final_content = String::new();

        match llm_client
            .generate_completion(&full_prompt, None, Some(0.2))
            .await
        {
            Ok(doc_content) => {
                let cleaned_content = clean_markdown_response(&doc_content);
                std::fs::write(&doc_file, &cleaned_content)?;
                final_content = cleaned_content;
                generated = true;
                if args.verbose {
                    info!("Generated docs for module: {}", module_name);
                }
            }
            Err(e) => {
                warn!("Failed to generate docs for {}: {}", module_name, e);
                // Try fallback model
                if !config.fallback_model.is_empty() {
                    match llm_client
                        .generate_completion(&full_prompt, Some(&config.fallback_model), Some(0.2))
                        .await
                    {
                        Ok(doc_content) => {
                            let cleaned_content = clean_markdown_response(&doc_content);
                            std::fs::write(&doc_file, &cleaned_content)?;
                            final_content = cleaned_content;
                            generated = true;
                            info!("Generated docs for {} using fallback model", module_name);
                        }
                        Err(e2) => {
                            warn!("Fallback also failed for {}: {}", module_name, e2);
                        }
                    }
                }
            }
        }

        if generated {
            let _ = state_manager.update_module_state(module_name, &module_hash, "completed");
            let summary = final_content
                .lines()
                .take(50)
                .collect::<Vec<_>>()
                .join("\n");
            let mut summary_info = serde_json::Map::new();
            summary_info.insert("docs".to_string(), serde_json::json!(summary));
            repo_structure_for_overview
                .insert(module_name.to_string(), serde_json::json!(summary_info));
        }

        doc_pb.inc(1);
    }

    // Generate Repo Overview
    doc_pb.set_message("Generating Repo Overview...");
    let repo_structure_str =
        serde_json::to_string_pretty(&repo_structure_for_overview).unwrap_or_default();

    let author_name = "Unknown".to_string();
    let version = "0.1.0".to_string();

    if let Ok(repo_overview_prompt) = prompt_engine.render_repo_overview_prompt(
        &repo_name,
        &repo_structure_str,
        &author_name,
        &version,
    ) {
        let overview_file = output_dir.join("overview.md");
        match llm_client
            .generate_completion(&repo_overview_prompt, None, Some(0.2))
            .await
        {
            Ok(content) => {
                let parsed_content = if let Some(start) = content.find("<OVERVIEW>") {
                    if let Some(end) = content.find("</OVERVIEW>") {
                        content[start + 10..end].trim()
                    } else {
                        content.trim()
                    }
                } else {
                    content.trim()
                };

                let _ = std::fs::write(&overview_file, parsed_content);
                let _ = std::fs::copy(&overview_file, output_dir.join("README.md"));
                info!("Generated repository overview");
            }
            Err(e) => warn!("Failed to generate repository overview: {}", e),
        }
    }

    doc_pb.finish_with_message("Documentation generated");
    overall_pb.inc(1);

    // -------------------------------------------------------------------
    // 6. Stage 4 – Finalization & metadata
    // -------------------------------------------------------------------
    overall_pb.set_message("Finalizing...");
    let stage4_pb = multi.add(ProgressBar::new_spinner());
    stage4_pb.set_style(spinner_style.clone());
    stage4_pb.set_prefix("Stage 4");
    stage4_pb.set_message("Writing metadata...");

    let metadata = serde_json::json!({
        "repository": repo_name,
        "output_dir": output_dir.to_string_lossy(),
        "total_components": components.len(),
        "total_leaf_nodes": leaf_nodes.len(),
        "total_modules": modules.len(),
        "generated_at": chrono::Local::now().to_rfc3339(),
    });

    std::fs::write(
        output_dir.join("metadata.json"),
        serde_json::to_string_pretty(&metadata)?,
    )?;

    stage4_pb.finish_with_message("Done!");
    overall_pb.inc(1);

    // -------------------------------------------------------------------
    // 7. Stage 5 – HTML Generation (optional)
    // -------------------------------------------------------------------
    overall_pb.set_message("Post-processing...");
    let stage5_pb = multi.add(ProgressBar::new_spinner());
    stage5_pb.set_style(spinner_style);
    stage5_pb.set_prefix("Stage 5");

    if args.github_pages {
        stage5_pb.set_message("Generating GitHub Pages index.html...");
        generate_html_index(&output_dir, &module_tree, &repo_name, &metadata)?;
        stage5_pb.finish_with_message("HTML index generated");
    } else {
        stage5_pb.finish_with_message("HTML generation skipped");
    }
    overall_pb.inc(1);
    overall_pb.finish_with_message("Generation complete ✓");

    println!();
    println!("📄 Documentation generated to: {}", output_dir.display());
    println!("   • {} components analyzed", components.len());
    println!("   • {} leaf nodes identified", leaf_nodes.len());
    println!("   • {} modules documented", modules.len());

    Ok(())
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Clean markdown response from LLM that might be wrapped in ```markdown fences
fn clean_markdown_response(mut content: &str) -> String {
    content = content.trim();
    if content.starts_with("```markdown") {
        content = &content["```markdown".len()..];
    } else if content.starts_with("```") {
        content = &content["```".len()..];
    }
    content = content.trim_start();

    if content.ends_with("```") {
        content = &content[..content.len() - 3];
    }
    content.trim().to_string()
}

/// Extract JSON from an LLM response that may contain markdown fences
fn extract_json_from_response(response: &str) -> Option<serde_json::Value> {
    // Try direct parse
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(response) {
        return Some(v);
    }

    // Try to extract from ```json ... ``` blocks
    if let Some(start) = response.find("```json") {
        let rest = &response[start + 7..];
        if let Some(end) = rest.find("```") {
            let json_str = &rest[..end].trim();
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(json_str) {
                return Some(v);
            }
        }
    }

    // Try to find first { ... } block
    if let Some(start) = response.find('{') {
        if let Some(end) = response.rfind('}') {
            let json_str = &response[start..=end];
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(json_str) {
                return Some(v);
            }
        }
    }

    None
}

/// Sanitize a module name for use as a filename
fn sanitize_filename(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn generate_html_index(
    output_dir: &PathBuf,
    module_tree: &serde_json::Value,
    repo_name: &str,
    metadata: &serde_json::Value,
) -> Result<()> {
    // We convert the flat modules array into a tree object format that the frontend viewer expects:
    // { "module_name": { "components": [...] }, ... }
    let mut tree_map = serde_json::Map::new();
    if let Some(modules) = module_tree.get("modules").and_then(|m| m.as_array()) {
        for m in modules {
            if let Some(name) = m.get("name").and_then(|n| n.as_str()) {
                let mut data = serde_json::Map::new();
                data.insert(
                    "components".to_string(),
                    m.get("components")
                        .cloned()
                        .unwrap_or_else(|| serde_json::json!([])),
                );
                tree_map.insert(name.to_string(), serde_json::Value::Object(data));
            }
        }
    }
    let tree_json = serde_json::to_string(&tree_map).unwrap_or_else(|_| "{}".to_string());
    let metadata_json = serde_json::to_string(&metadata).unwrap_or_else(|_| "{}".to_string());

    let info_content = format!(
        r#"
        <div class="info-row"><strong>Generated:</strong> {}</div>
        <div class="info-row"><strong>Components:</strong> {}</div>
        <div class="info-row"><strong>Modules:</strong> {}</div>
        "#,
        metadata
            .get("generated_at")
            .and_then(|v| v.as_str())
            .unwrap_or("Unknown"),
        metadata
            .get("total_components")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        metadata
            .get("total_modules")
            .and_then(|v| v.as_u64())
            .unwrap_or(0)
    );

    let template = include_str!("../../templates/viewer_template.html");

    let html = template
        .replace("{{TITLE}}", &format!("{} Documentation", repo_name))
        .replace("{{REPO_LINK}}", "")
        .replace("{{SHOW_INFO}}", "block")
        .replace("{{INFO_CONTENT}}", &info_content)
        .replace("{{CONFIG_JSON}}", "{}")
        .replace("{{MODULE_TREE_JSON}}", &tree_json)
        .replace("{{METADATA_JSON}}", &metadata_json)
        .replace("{{DOCS_BASE_PATH}}", "modules");

    std::fs::write(output_dir.join("index.html"), html)?;
    Ok(())
}
