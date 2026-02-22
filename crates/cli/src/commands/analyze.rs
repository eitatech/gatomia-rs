use anyhow::{Context, Result};
use clap::Args;
use gatomia_core::{Config, ConfigManager};
use std::collections::HashMap;
use std::path::PathBuf;
use tracing::{info, warn};

#[derive(Args, Debug, Clone)]
pub struct AnalyzeArgs {
    #[arg(
        short,
        long,
        help = "Path to the repository to analyze",
        default_value = "."
    )]
    pub path: PathBuf,

    #[arg(short, long, help = "Output directory", default_value = ".")]
    pub output: String,

    #[arg(
        short,
        long,
        help = "Files or directories to include (comma-separated)"
    )]
    pub include: Option<String>,

    #[arg(
        short = 'x',
        long,
        help = "Files or directories to exclude (comma-separated)"
    )]
    pub exclude: Option<String>,

    #[arg(
        long,
        help = "Maximum tokens per module cluster (controls module size)",
        default_value = "8000"
    )]
    pub max_token_per_module: Option<u32>,

    #[arg(
        long,
        help = "Maximum depth for clustering hierarchy",
        default_value = "3"
    )]
    pub max_depth: Option<u32>,

    #[arg(
        long,
        help = "Disable caching of analysis results",
        default_value = "false"
    )]
    pub no_cache: bool,
}

pub async fn execute(args: AnalyzeArgs, _config: &Config) -> Result<()> {
    // -------------------------------------------------------------------
    // 0. Load persisted config, apply CLI overrides
    // -------------------------------------------------------------------
    let config_mgr = ConfigManager::new();
    let mut config = config_mgr
        .load_config(None)
        .unwrap_or_else(|_| Config::default());

    let repo_path = gatomia_core::validation::validate_repository_path(&args.path)
        .context("Invalid repository path")?;
    let repo_path = std::fs::canonicalize(&repo_path).unwrap_or(repo_path);
    config.repo_path = repo_path.to_string_lossy().to_string();

    let output_dir = gatomia_core::validation::validate_output_directory(&args.output)
        .context("Invalid output directory")?;
    std::fs::create_dir_all(&output_dir)?;
    let output_dir = std::fs::canonicalize(&output_dir).unwrap_or(output_dir);
    config.output_dir = output_dir.to_string_lossy().to_string();

    if let Some(mtm) = args.max_token_per_module {
        config.max_token_per_module = mtm as usize;
    }
    if let Some(md) = args.max_depth {
        config.max_depth = md as usize;
    }

    if config.llm_api_key.is_empty() {
        anyhow::bail!(
            "LLM API key is not configured. Run `mia config set llm_api_key <key>` first."
        );
    }

    config
        .validate()
        .context("Configuration validation failed")?;

    // We will use standard logging here to match the python behavior, instead of indicatif
    info!("Starting repository analysis...");
    let start_time = std::time::Instant::now();

    // -------------------------------------------------------------------
    // 1. Stage 1 – Repository analysis
    // -------------------------------------------------------------------
    info!("Stage 1: Scanning file tree...");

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

    let repo_analyzer = gatomia_analyzer::RepoAnalyzer::new(includes.clone(), excludes.clone())
        .context("Failed to create repo analyzer")?;

    let repo_structure = repo_analyzer
        .analyze_repository_structure(&repo_path)
        .context("Failed to analyze repository structure")?;

    let structure_path = output_dir.join("repo_structure.json");
    std::fs::write(
        &structure_path,
        serde_json::to_string_pretty(&repo_structure)?,
    )?;

    info!("Stage 1: Building call graph...");

    let file_tree_value = &repo_structure["file_tree"];
    let file_tree: Option<gatomia_analyzer::FileTreeNode> =
        serde_json::from_value(file_tree_value.clone()).ok();

    let mut components: HashMap<String, gatomia_analyzer::Node> = HashMap::new();

    if let Some(ref tree) = file_tree {
        let mut call_graph = gatomia_analyzer::CallGraphAnalyzer::new(repo_path.clone());
        let code_files = call_graph.extract_code_files(tree);

        if let Err(e) = call_graph.analyze_code_files(&code_files) {
            warn!("Call graph analysis encountered errors: {}", e);
        }

        for (id, node) in &call_graph.functions {
            components.insert(id.clone(), node.clone());
        }

        let dep_graph = gatomia_analyzer::build_graph_from_components(&components);
        let dep_graph_path = output_dir.join("dependency_graph.json");
        std::fs::write(&dep_graph_path, serde_json::to_string_pretty(&dep_graph)?)?;

        info!("Stage 1 complete: Found {} components.", components.len());
    } else {
        info!("Stage 1 complete: Found 0 components.");
    }

    if components.is_empty() {
        anyhow::bail!(
            "No supported code files found in {}\n\n\
            GatomIA supports: Python, Java, JavaScript, TypeScript, C, C++, C#, PHP, Rust, Go, Ruby\n\n\
            Please navigate to a code repository or specify a custom directory.",
            repo_path.display()
        );
    }

    // -------------------------------------------------------------------
    // 2. Stage 2 – Identify leaf nodes & clustering
    // -------------------------------------------------------------------
    info!("Stage 2: Building dependency graph and identifying leaf nodes...");

    let dep_graph = gatomia_analyzer::build_graph_from_components(&components);
    let leaf_nodes = gatomia_analyzer::get_leaf_nodes(&dep_graph, &components);

    info!("Stage 2: Identified {} leaf nodes", leaf_nodes.len());

    let leaf_nodes_path = output_dir.join("leaf_nodes.json");
    std::fs::write(&leaf_nodes_path, serde_json::to_string_pretty(&leaf_nodes)?)?;

    info!("Stage 2: Clustering modules via LLM...");

    let module_tree_path = output_dir.join("module_tree.json");

    let prompt_engine = gatomia_llm::prompts::PromptEngine::new();
    let llm_client = gatomia_llm::create_llm_client(&config)
        .map_err(|e| anyhow::anyhow!("Failed to create LLM client: {}", e))?;

    let module_tree: serde_json::Value = if !args.no_cache && module_tree_path.exists() {
        info!("Loading cached module tree...");
        let cached = std::fs::read_to_string(&module_tree_path)?;
        serde_json::from_str(&cached)?
    } else {
        // Build a prompt with leaf nodes for the LLM to cluster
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

        let model = if !config.cluster_model.is_empty() {
            Some(config.cluster_model.as_str())
        } else {
            None
        };

        match llm_client
            .generate_completion(&cluster_prompt, model, Some(0.1))
            .await
        {
            Ok(json_response) => match extract_json_from_response(&json_response) {
                Some(parsed) => {
                    let final_parsed = if let Some(obj) = parsed.as_object() {
                        if obj.contains_key("modules") && obj["modules"].is_array() {
                            parsed
                        } else {
                            let modules: Vec<serde_json::Value> = obj
                                .into_iter()
                                .map(|(name, comps)| {
                                    serde_json::json!({
                                        "name": name,
                                        "description": format!("Module containing {}", name),
                                        "components": comps
                                    })
                                })
                                .collect();
                            serde_json::json!({ "modules": modules })
                        }
                    } else {
                        parsed
                    };

                    std::fs::write(
                        &module_tree_path,
                        serde_json::to_string_pretty(&final_parsed)?,
                    )?;
                    final_parsed
                }
                None => {
                    println!("Raw LLM response: \n{}", json_response);
                    anyhow::bail!("Failed to parse LLM JSON response");
                }
            },
            Err(e) => {
                anyhow::bail!("LLM clustering failed: {}", e);
            }
        }
    };

    // Save first module tree copy
    let first_tree_path = output_dir.join("first_module_tree.json");
    std::fs::write(
        &first_tree_path,
        serde_json::to_string_pretty(&module_tree)?,
    )?;

    // -------------------------------------------------------------------
    // 3. Final Output
    // -------------------------------------------------------------------
    let total_time = start_time.elapsed().as_secs_f64();
    let modules_array = module_tree["modules"].as_array();
    let num_modules = modules_array
        .map(|m: &Vec<serde_json::Value>| m.len())
        .unwrap_or(0);

    println!("\n📊 Analysis Complete:");
    println!("⏱️  Time elapsed: {:.2}s", total_time);
    println!(
        "📄 Files analyzed: {}",
        file_tree.map(|ft| count_files(&ft)).unwrap_or(0)
    );
    println!("🧱 Modules created: {}", num_modules);

    println!("\n📁 Generated files:");
    println!(
        "  • {}/repo_structure.json",
        args.output.trim_end_matches('/')
    );
    println!(
        "  • {}/dependency_graph.json",
        args.output.trim_end_matches('/')
    );
    println!("  • {}/leaf_nodes.json", args.output.trim_end_matches('/'));
    println!("  • {}/module_tree.json", args.output.trim_end_matches('/'));
    println!(
        "  • {}/first_module_tree.json",
        args.output.trim_end_matches('/')
    );

    Ok(())
}

fn count_files(node: &gatomia_analyzer::FileTreeNode) -> usize {
    match node {
        gatomia_analyzer::FileTreeNode::File { .. } => 1,
        gatomia_analyzer::FileTreeNode::Directory { children, .. } => {
            children.iter().map(count_files).sum()
        }
    }
}

/// Helper function to extract JSON block from markdown response
fn extract_json_from_response(response: &str) -> Option<serde_json::Value> {
    if let Some(start) = response.find("```json") {
        let block_start = start + 7;
        if let Some(end) = response[block_start..].find("```") {
            let json_str = &response[block_start..block_start + end];
            return serde_json::from_str(json_str).ok();
        }
    }

    // Check for <GROUPED_COMPONENTS> tags
    if let Some(start) = response.find("<GROUPED_COMPONENTS>") {
        let block_start = start + 20;
        if let Some(end) = response[block_start..].find("</GROUPED_COMPONENTS>") {
            let json_str = &response[block_start..block_start + end];
            return serde_json::from_str(json_str.trim()).ok();
        }
    }

    // fallback mapping first `{` and last `}`
    if let (Some(start), Some(end)) = (response.find('{'), response.rfind('}')) {
        let json_str = &response[start..=end];
        if let Ok(val) = serde_json::from_str(json_str) {
            return Some(val);
        }
    }

    // Try parsing the whole response
    serde_json::from_str(response.trim()).ok()
}
