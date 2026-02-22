use anyhow::{Context, Result};
use clap::Args;
use gatomia_core::{Config, ConfigManager};
use indicatif::{MultiProgress, ProgressBar, ProgressStyle};
use log::{debug, info, warn};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleNode {
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub components: Vec<String>,
    #[serde(default)]
    pub children: HashMap<String, ModuleNode>,
}

pub type ModuleTree = HashMap<String, ModuleNode>;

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
    let repo_path = gatomia_core::validation::validate_repository_path(&repo_path)
        .context("Invalid repository path")?;
    config.repo_path = repo_path.to_string_lossy().to_string();

    let output_dir = gatomia_core::validation::validate_output_directory(&args.output)
        .context("Invalid output directory")?;
    std::fs::create_dir_all(&output_dir)?;
    let output_dir = std::fs::canonicalize(&output_dir).unwrap_or(output_dir);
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

    config
        .validate()
        .context("Configuration validation failed")?;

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

        if let Ok(git_manager) = gatomia_git::GitManager::new(&repo_path) {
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

    let repo_analyzer = gatomia_analyzer::RepoAnalyzer::new(includes.clone(), excludes.clone())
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
    let file_tree: Option<gatomia_analyzer::FileTreeNode> =
        serde_json::from_value(file_tree_value.clone()).ok();

    let mut components: HashMap<String, gatomia_analyzer::Node> = HashMap::new();

    if let Some(ref tree) = file_tree {
        let mut call_graph = gatomia_analyzer::CallGraphAnalyzer::new(repo_path.clone());
        let code_files = call_graph.extract_code_files(tree);

        stage1_pb.set_message(format!("Analyzing {} code files...", code_files.len()));

        if let Err(e) = call_graph.analyze_code_files(&code_files) {
            warn!("Call graph analysis encountered errors: {}", e);
        }

        for (id, node) in &call_graph.functions {
            components.insert(id.clone(), node.clone());
        }

        // Save dependency graph
        let dep_graph = gatomia_analyzer::build_graph_from_components(&components);
        let dep_graph_path = output_dir.join("dependency_graph.json");
        std::fs::write(&dep_graph_path, serde_json::to_string_pretty(&dep_graph)?)?;
    }

    stage1_pb.finish_with_message(format!("Found {} components", components.len()));
    overall_pb.inc(1);

    if components.is_empty() {
        multi.clear()?;
        anyhow::bail!(
            "No supported code files found in {}\n\n\
            GatomIA supports: Python, Java, JavaScript, TypeScript, C, C++, C#, PHP, Rust, Go, Ruby\n\n\
            Please navigate to a code repository or specify a custom directory.",
            repo_path.display()
        );
    }

    // -------------------------------------------------------------------
    // 4. Stage 2 – Identify leaf nodes & clustering
    // -------------------------------------------------------------------
    overall_pb.set_message("Clustering modules...");
    let stage2_pb = multi.add(ProgressBar::new_spinner());
    stage2_pb.set_style(spinner_style.clone());
    stage2_pb.set_prefix("Stage 2");
    stage2_pb.set_message("Building dependency graph...");

    let dep_graph = gatomia_analyzer::build_graph_from_components(&components);
    let leaf_nodes = gatomia_analyzer::get_leaf_nodes(&dep_graph, &components);

    stage2_pb.set_message(format!("Identified {} leaf nodes", leaf_nodes.len()));

    // Save leaf nodes list
    let leaf_nodes_path = output_dir.join("leaf_nodes.json");
    std::fs::write(&leaf_nodes_path, serde_json::to_string_pretty(&leaf_nodes)?)?;

    // Cluster modules using LLM
    stage2_pb.set_message("Clustering modules via LLM...");

    let module_tree_path = output_dir.join("module_tree.json");

    // Check cache first
    let module_tree: ModuleTree = if !args.no_cache && module_tree_path.exists() {
        stage2_pb.set_message("Loading cached module tree...");
        let cached = std::fs::read_to_string(&module_tree_path)?;
        serde_json::from_str(&cached)?
    } else {
        // Build a prompt with leaf nodes for the LLM to cluster
        let llm_client = gatomia_llm::create_llm_client(&config)
            .map_err(|e| anyhow::anyhow!("Failed to create LLM client: {}", e))?;
        let prompt_engine = gatomia_llm::prompts::PromptEngine::new();

        let mut tree = cluster_modules(
            &leaf_nodes,
            &components,
            &config,
            &llm_client,
            &prompt_engine,
            None,
        )
        .await?;

        // Fallback for when the repo is small enough to fit in a single LLM context window
        if tree.is_empty() {
            let repo_name = repo_path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            let mut fallback_tree = ModuleTree::new();
            fallback_tree.insert(
                repo_name,
                ModuleNode {
                    path: ".".to_string(),
                    components: leaf_nodes.clone(),
                    children: std::collections::HashMap::new(),
                },
            );
            tree = fallback_tree;
        }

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

    let mut state_manager = gatomia_core::StateManager::new(&output_dir);
    if args.no_cache {
        let _ = state_manager.clear_state();
    }

    let current_structure_hash = state_manager.calculate_structure_hash(&leaf_nodes);
    let last_structure_hash = state_manager.get_last_structure_hash();
    if last_structure_hash.as_deref() != Some(current_structure_hash.as_str()) {
        info!("File structure changed. Cached generation state might be invalidated.");
    }
    let _ = state_manager.set_structure_hash(&current_structure_hash);

    let llm_client = gatomia_llm::create_llm_client(&config)
        .map_err(|e| anyhow::anyhow!("Failed to create LLM client: {}", e))?;
    let prompt_engine = gatomia_llm::prompts::PromptEngine::new();

    let docs_dir = output_dir.join("modules");
    std::fs::create_dir_all(&docs_dir)?;

    let repo_name = repo_path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();

    let mut repo_structure_for_overview = serde_json::Map::new();

    let mut processing_order: Vec<(Vec<String>, String)> = Vec::new();
    get_processing_order(&module_tree, &[], &mut processing_order);

    let doc_pb = multi.add(ProgressBar::new(processing_order.len() as u64));
    doc_pb.set_style(overall_style.clone());
    doc_pb.set_prefix("Stage 3");
    doc_pb.set_message("Generating docs...");

    // Build existing modules list for cross-reference validation
    let existing_module_names: Vec<String> = processing_order
        .iter()
        .map(|(_, name)| name.clone())
        .collect();
    let existing_modules_str = existing_module_names.join(", ");

    for (path_vec, module_name) in &processing_order {
        doc_pb.set_message(format!("{}", module_name));

        let mut current_node = None;
        let mut current_map = &module_tree;
        for (i, p) in path_vec.iter().enumerate() {
            if let Some(node) = current_map.get(p) {
                if i == path_vec.len() - 1 {
                    current_node = Some(node);
                } else {
                    current_map = &node.children;
                }
            } else {
                break;
            }
        }

        let node = match current_node {
            Some(n) => n,
            None => continue,
        };

        let is_leaf = node.children.is_empty();

        let mut module_components_str = node.components.clone();
        module_components_str.sort(); // Stable hash
        let module_hash = state_manager.calculate_structure_hash(&module_components_str);

        let doc_file = docs_dir.join(format!("{}.md", sanitize_filename(&module_name)));

        // Check cache with StateManager
        let up_to_date = !args.no_cache
            && state_manager.is_module_up_to_date(&module_name, &module_hash)
            && doc_file.exists();

        if up_to_date {
            doc_pb.inc(1);
            debug!("Skipping cached module: {}", module_name);
            let content = std::fs::read_to_string(&doc_file).unwrap_or_default();
            let summary = content.lines().take(50).collect::<Vec<_>>().join("\n");

            let mut summary_info = serde_json::Map::new();
            summary_info.insert("docs".to_string(), serde_json::json!(summary));
            let doc_relative = format!("modules/{}.md", sanitize_filename(&module_name));
            summary_info.insert("doc_path".to_string(), serde_json::json!(doc_relative));

            repo_structure_for_overview
                .insert(module_name.clone(), serde_json::json!(summary_info));
            continue;
        }

        let mut generated = false;
        let mut final_content = String::new();

        if is_leaf {
            // Gatther code for leaf
            let mut name_to_id: HashMap<String, String> = HashMap::new();
            for (id, n) in &components {
                name_to_id.insert(n.get_display_name().to_string(), id.clone());
                name_to_id.insert(n.name.clone(), id.clone());
            }

            let formatted_code: String = node
                .components
                .iter()
                .filter_map(|comp_name| {
                    components
                        .get(comp_name)
                        .or_else(|| name_to_id.get(comp_name).and_then(|id| components.get(id)))
                })
                .map(|n| {
                    let source = n.source_code.as_deref().unwrap_or("[source not available]");
                    let docstring_part = if n.has_docstring && !n.docstring.trim().is_empty() {
                        format!("\nDocstring/Comments:\n{}\n", n.docstring)
                    } else {
                        "".to_string()
                    };
                    format!(
                        "### {} ({}){}\n```\n{}\n```\n",
                        n.get_display_name(),
                        n.component_type,
                        docstring_part,
                        source
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");

            let module_tree_str =
                serde_json::to_string_pretty(&node).unwrap_or_else(|_| "{}".to_string());

            let system_prompt = prompt_engine
                .render_leaf_system_prompt(
                    &module_name,
                    &repo_name,
                    "0.1.0",
                    args.instructions.as_deref(),
                )
                .unwrap_or_default();

            let user_prompt = prompt_engine
                .render_user_prompt(
                    &module_name,
                    &module_tree_str,
                    &formatted_code,
                    &existing_modules_str,
                )
                .unwrap_or_default();

            let full_prompt = format!("{}\n\n{}", system_prompt, user_prompt);

            match llm_client
                .generate_completion(&full_prompt, None, Some(0.2))
                .await
            {
                Ok(doc_content) => {
                    let cleaned_content = clean_markdown_response(&doc_content);
                    let validated_content =
                        validate_and_fix_mermaid_diagrams(&cleaned_content, &module_name);
                    validate_cross_references(
                        &validated_content,
                        &module_name,
                        &existing_module_names,
                    );
                    let _ = std::fs::write(&doc_file, &validated_content);
                    final_content = validated_content;
                    generated = true;
                    if args.verbose {
                        info!("Generated leaf docs for module: {}", module_name);
                    }
                }
                Err(e) => warn!("Failed to generate leaf docs for {}: {}", module_name, e),
            }
        } else {
            // Parent module overview
            let mut children_summaries = serde_json::Map::new();
            for child_name in node.children.keys() {
                if let Some(child_info) = repo_structure_for_overview.get(child_name) {
                    children_summaries.insert(child_name.clone(), child_info.clone());
                }
            }
            let children_str =
                serde_json::to_string_pretty(&children_summaries).unwrap_or_default();

            let prompt = prompt_engine
                .render_module_overview_prompt(&module_name, &children_str, &repo_name, "0.1.0")
                .unwrap_or_default();
            let system_prompt = prompt_engine
                .render_system_prompt(
                    &module_name,
                    &repo_name,
                    "0.1.0",
                    args.instructions.as_deref(),
                )
                .unwrap_or_default();

            let full_prompt = format!("{}\n\n{}", system_prompt, prompt);

            match llm_client
                .generate_completion(&full_prompt, None, Some(0.2))
                .await
            {
                Ok(doc_content) => {
                    let cleaned_content = clean_markdown_response(&doc_content);
                    let validated_content =
                        validate_and_fix_mermaid_diagrams(&cleaned_content, &module_name);
                    validate_cross_references(
                        &validated_content,
                        &module_name,
                        &existing_module_names,
                    );
                    let _ = std::fs::write(&doc_file, &validated_content);
                    final_content = validated_content;
                    generated = true;
                    if args.verbose {
                        info!("Generated overview docs for parent module: {}", module_name);
                    }
                }
                Err(e) => warn!(
                    "Failed to generate overview docs for {}: {}",
                    module_name, e
                ),
            }
        }

        if generated {
            let _ = state_manager.update_module_state(&module_name, &module_hash, "completed");
            let summary = final_content
                .lines()
                .take(50)
                .collect::<Vec<_>>()
                .join("\n");
            let mut summary_info = serde_json::Map::new();
            summary_info.insert("docs".to_string(), serde_json::json!(summary));
            let doc_relative = format!("modules/{}.md", sanitize_filename(&module_name));
            summary_info.insert("doc_path".to_string(), serde_json::json!(doc_relative));
            repo_structure_for_overview
                .insert(module_name.clone(), serde_json::json!(summary_info));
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
                        content[start + 10..end].trim().to_string()
                    } else {
                        content.trim().to_string()
                    }
                } else {
                    content.trim().to_string()
                };

                // Fix module reference links to use the correct paths
                let fixed_content =
                    fix_overview_module_links(&parsed_content, &repo_structure_for_overview);
                let validated_content =
                    validate_and_fix_mermaid_diagrams(&fixed_content, "overview");

                let _ = std::fs::write(&overview_file, &validated_content);
                let _ = std::fs::copy(&overview_file, output_dir.join("README.md"));
                info!("Generated repository overview");
            }
            Err(e) => warn!("Failed to generate repository overview: {}", e),
        }
    }

    doc_pb.finish_with_message("Documentation generated");
    overall_pb.inc(1);

    // Clean up stale module docs from previous runs
    let modules_dir = output_dir.join("modules");
    if modules_dir.exists() {
        let current_module_names: std::collections::HashSet<String> =
            processing_order.iter().map(|(_, n)| n.clone()).collect();
        if let Ok(entries) = std::fs::read_dir(&modules_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().map(|e| e == "md").unwrap_or(false) {
                    if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                        if !current_module_names.contains(stem) {
                            if let Err(e) = std::fs::remove_file(&path) {
                                warn!("Failed to remove stale doc {}: {}", path.display(), e);
                            } else {
                                info!("Removed stale doc: {}", path.display());
                            }
                        }
                    }
                }
            }
        }
    }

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
        "total_modules": processing_order.len(),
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
        let tree_val = serde_json::to_value(&module_tree).unwrap_or_default();
        generate_html_index(&output_dir, &tree_val, &repo_name, &metadata)?;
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
    println!("   • {} modules documented", processing_order.len());

    Ok(())
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Clean markdown response from LLM that might be wrapped in ```markdown fences
/// or contain conversational preamble/trailing commentary around the actual content.
fn clean_markdown_response(content: &str) -> String {
    let trimmed = content.trim();

    // Case 1: Response contains a ```markdown ... ``` block with text before/after it
    // Extract only the content between the fences.
    if let Some(md_start) = trimmed.find("```markdown") {
        let block_start = md_start + "```markdown".len();
        // Find the matching closing ``` after the opening
        if let Some(rel_end) = trimmed[block_start..].rfind("```") {
            let inner = &trimmed[block_start..block_start + rel_end];
            return inner.trim().to_string();
        }
    }

    // Case 2: Response starts with ``` (generic fence)
    if trimmed.starts_with("```") {
        let after_fence = if trimmed.starts_with("```markdown") {
            &trimmed["```markdown".len()..]
        } else {
            &trimmed[3..]
        };
        let cleaned = after_fence.trim_start();
        if cleaned.ends_with("```") {
            return cleaned[..cleaned.len() - 3].trim().to_string();
        }
        return cleaned.to_string();
    }

    // Case 3: Response has conversational preamble before YAML frontmatter (---).
    // Only applies when content does NOT already start with --- (valid frontmatter).
    if !trimmed.starts_with("---") {
        // Find the first "---" that signals the start of actual frontmatter
        if let Some(fm_pos) = trimmed.find("\n---\n") {
            let before = &trimmed[..fm_pos];
            if !before.trim().is_empty() && !before.trim().starts_with('#') {
                return trimmed[fm_pos + 1..].trim().to_string();
            }
        }
        if !trimmed.starts_with("#") {
            if let Some(fm_pos) = trimmed.find("---\n") {
                let before = &trimmed[..fm_pos];
                if !before.trim().is_empty() {
                    return trimmed[fm_pos..].trim().to_string();
                }
            }
        }
    }

    // Case 4: Content is clean, just return trimmed
    trimmed.to_string()
}

/// Validate cross-references in generated markdown against existing module names.
/// Logs warnings for any links to non-existent module files.
fn validate_cross_references(content: &str, module_name: &str, existing_modules: &[String]) {
    // Find all markdown links to .md files: [text](something.md)
    let mut search_start = 0;
    while let Some(link_start) = content[search_start..].find("](") {
        let abs_start = search_start + link_start + 2;
        if let Some(link_end) = content[abs_start..].find(')') {
            let link_target = &content[abs_start..abs_start + link_end];
            if link_target.ends_with(".md") {
                // Extract the module name from the link (strip .md extension)
                let referenced_module = link_target.trim_end_matches(".md");
                if !existing_modules.iter().any(|m| m == referenced_module) {
                    warn!(
                        "Module '{}' references non-existent module '{}' (link: {})",
                        module_name, referenced_module, link_target
                    );
                }
            }
            search_start = abs_start + link_end;
        } else {
            break;
        }
    }

    // Check for the word "hypothetical"
    if content.to_lowercase().contains("hypothetical") {
        warn!(
            "Module '{}' contains the word 'hypothetical' — likely fabricated content",
            module_name
        );
    }
}

/// Fix module reference links in the overview document.
/// The LLM often generates broken links like `[cli_commands/docs](cli_commands/docs)` or
/// `[module](modules/wrong_name.md)`. This function rewrites all `.md` links to use the
/// correct `modules/filename.md` paths based on the actual generated module docs.
fn fix_overview_module_links(
    content: &str,
    repo_overview_structure: &serde_json::Map<String, serde_json::Value>,
) -> String {
    // Build a mapping: various name variants → correct doc_path
    let mut name_to_path: HashMap<String, String> = HashMap::new();
    for (module_name, info) in repo_overview_structure {
        let doc_path = info
            .get("doc_path")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if doc_path.is_empty() {
            continue;
        }
        // Register: module name itself, sanitized filename (without extension), and common variants
        let filename = doc_path
            .trim_start_matches("modules/")
            .trim_end_matches(".md");
        name_to_path.insert(module_name.to_lowercase(), doc_path.clone());
        name_to_path.insert(filename.to_lowercase(), doc_path.clone());
        // Also handle underscored variants: "gt-cli" → "gt_cli"
        name_to_path.insert(filename.to_lowercase().replace('-', "_"), doc_path.clone());
        // And the reverse: "gt_cli" → "gt-cli"
        name_to_path.insert(filename.to_lowercase().replace('_', "-"), doc_path.clone());
    }

    let mut result = content.to_string();
    let mut search_start = 0;

    loop {
        // Find the next markdown link: ](...)
        let link_marker = "](";
        let pos = match result[search_start..].find(link_marker) {
            Some(p) => search_start + p,
            None => break,
        };

        let url_start = pos + link_marker.len();
        let url_end = match result[url_start..].find(')') {
            Some(p) => url_start + p,
            None => break,
        };

        let link_target = result[url_start..url_end].to_string();

        // Try to match this link to a known module
        // Extract the "base name" from various formats:
        // "modules/cli_commands.md" → "cli_commands"
        // "cli_commands/docs" → "cli_commands"
        // "cli_commands.md" → "cli_commands"
        let normalized = link_target
            .trim_start_matches("modules/")
            .trim_end_matches("/docs")
            .trim_end_matches(".md")
            .to_lowercase();

        if let Some(correct_path) = name_to_path.get(&normalized) {
            // Replace the link target with the correct path
            let new_link = format!("]({})", correct_path);
            let old_link = format!("]({})", link_target);
            result = format!("{}{}{}", &result[..pos], new_link, &result[url_end + 1..]);
            if old_link != new_link {
                info!(
                    "Overview: Fixed link '{}' → '{}'",
                    link_target, correct_path
                );
            }
            search_start = pos + new_link.len();
        } else {
            search_start = url_end + 1;
        }
    }

    result
}

/// Known valid Mermaid diagram types.
const MERMAID_DIAGRAM_TYPES: &[&str] = &[
    "classDiagram",
    "sequenceDiagram",
    "stateDiagram",
    "stateDiagram-v2",
    "flowchart",
    "graph",
    "erDiagram",
    "gantt",
    "pie",
    "gitgraph",
    "mindmap",
    "timeline",
    "journey",
    "quadrantChart",
    "xychart-beta",
    "block-beta",
    "sankey-beta",
];

// ─── Mermaid sanitization ─────────────────────────────────────────────────

/// Sanitize label text by removing characters that break Mermaid parsers.
/// Only used for state diagram transition/description labels.
fn sanitize_label_text(label: &str) -> String {
    let mut s = label.to_string();
    // Order matters: replace multi-char sequences first
    s = s.replace("::", " "); // namespace separator
    s = s.replace("()", ""); // empty parens (function calls)
    s = s.replace('`', ""); // backtick quoting
    s = s.replace('<', ""); // angle brackets
    s = s.replace('>', ""); // angle brackets
    s = s.replace('{', ""); // curly braces
    s = s.replace('}', ""); // curly braces
    s = s.replace('[', ""); // square brackets
    s = s.replace(']', ""); // square brackets
    s = s.replace('(', " "); // remaining open parens
    s = s.replace(')', " "); // remaining close parens
    s = s.replace(';', ""); // semicolons
                            // Collapse multiple spaces
    while s.contains("  ") {
        s = s.replace("  ", " ");
    }
    s.trim().to_string()
}

/// Sanitize a single transition line in a state diagram.
/// Handles patterns like: `State1 --> State2 : label text`
fn sanitize_transition_line(line: &str) -> String {
    let trimmed = line.trim();
    let indent_len = line.len() - trimmed.len();
    let indent = &line[..indent_len];

    // Find the arrow position (-->, ->)
    let arrow_end = if let Some(pos) = trimmed.find("-->") {
        Some(pos + 3)
    } else {
        trimmed.find("->").map(|pos| pos + 2)
    };

    let Some(arrow_end) = arrow_end else {
        return line.to_string();
    };

    // Find the colon that starts the label (after the arrow and target state)
    let after_arrow = &trimmed[arrow_end..];
    let colon_pos = after_arrow.find(':');

    let Some(colon_rel) = colon_pos else {
        return line.to_string(); // No label on this transition
    };

    let abs_colon = arrow_end + colon_rel;
    let prefix = &trimmed[..abs_colon + 1]; // everything up to and including ':'
    let label = &trimmed[abs_colon + 1..];
    let clean = sanitize_label_text(label);

    if clean.is_empty() {
        // Label was entirely special chars — remove the label entirely
        format!("{}{}", indent, prefix.trim_end_matches(':').trim_end())
    } else {
        format!("{}{} {}", indent, prefix, clean)
    }
}

/// Sanitize state diagram content — fixes labels on transitions and state descriptions.
fn sanitize_state_diagram(diagram: &str) -> String {
    diagram
        .lines()
        .map(|line| {
            let trimmed = line.trim();

            // Skip the diagram type declaration line
            if trimmed.starts_with("stateDiagram") {
                return line.to_string();
            }

            // Transition lines: contain --> or ->
            if trimmed.contains("-->") || trimmed.contains("->") {
                return sanitize_transition_line(line);
            }

            // State description lines: "StateName : description"
            // But NOT block definitions like "state SomeName {"
            if let Some(colon_idx) = trimmed.find(" : ") {
                if !trimmed.starts_with("state ") {
                    let indent_len = line.len() - trimmed.len();
                    let indent = &line[..indent_len];
                    let prefix = &trimmed[..colon_idx + 3]; // includes " : "
                    let label = &trimmed[colon_idx + 3..];
                    let clean = sanitize_label_text(label);
                    return format!("{}{}{}", indent, prefix, clean);
                }
            }

            line.to_string()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Sanitize classDiagram member lines — strips `{`, `}`, `[`, `]` from
/// lines that are inside a class body (member definitions).
/// These chars are reserved for class/struct block delimiters in Mermaid.
fn sanitize_class_diagram(diagram: &str) -> String {
    let mut result = Vec::new();
    let mut inside_class = false;

    for line in diagram.lines() {
        let trimmed = line.trim();

        // Detect class body open: "class Foo {" or just "{"
        if trimmed.ends_with('{') && !trimmed.starts_with("//") {
            inside_class = true;
            result.push(line.to_string());
            continue;
        }

        // Detect class body close
        if trimmed == "}" {
            inside_class = false;
            result.push(line.to_string());
            continue;
        }

        if inside_class {
            // This is a member line — strip { } [ ] that break the parser
            let indent_len = line.len() - trimmed.len();
            let indent = &line[..indent_len];
            let mut cleaned = trimmed.to_string();

            // Remove { and everything up to matching } (handles "+Set{...}")
            // Replace curly-brace blocks with their content or remove them
            while let Some(open) = cleaned.find('{') {
                if let Some(close) = cleaned[open..].find('}') {
                    let inner = &cleaned[open + 1..open + close].trim().to_string();
                    if inner.is_empty() || inner == "..." {
                        // Remove the whole {…} including content
                        cleaned = format!("{}{}", &cleaned[..open], &cleaned[open + close + 1..]);
                    } else {
                        // Replace {content} with (content) using ~ for generics
                        cleaned = format!(
                            "{}~{}~{}",
                            &cleaned[..open],
                            inner,
                            &cleaned[open + close + 1..]
                        );
                    }
                } else {
                    // Unmatched { — just remove it
                    cleaned = cleaned.replacen('{', "", 1);
                }
            }
            // Remove any remaining lone }
            cleaned = cleaned.replace('}', "");

            result.push(format!("{}{}", indent, cleaned.trim()));
        } else {
            result.push(line.to_string());
        }
    }

    result.join("\n")
}

/// Sanitize Mermaid diagram content based on its type.
/// - stateDiagram: sanitize transition labels (remove ::, (), backticks, etc.)
/// - classDiagram: sanitize member lines (remove {}, [] inside class bodies)
fn sanitize_mermaid_content(diagram: &str) -> String {
    let first_line = diagram.trim().lines().next().unwrap_or("").trim();
    if first_line.starts_with("stateDiagram") {
        sanitize_state_diagram(diagram)
    } else if first_line.starts_with("classDiagram") {
        sanitize_class_diagram(diagram)
    } else {
        diagram.to_string()
    }
}

// ─── Mermaid structural validation ────────────────────────────────────────

/// Validate a single Mermaid diagram block. Returns Ok(()) if valid, Err(reason) if broken.
fn validate_single_mermaid(diagram: &str) -> Result<(), String> {
    let trimmed = diagram.trim();

    if trimmed.is_empty() {
        return Err("empty diagram".to_string());
    }

    let first_line = trimmed.lines().next().unwrap_or("").trim();
    let has_valid_type = MERMAID_DIAGRAM_TYPES
        .iter()
        .any(|dt| first_line.starts_with(dt));
    if !has_valid_type {
        return Err(format!(
            "unknown diagram type: '{}'",
            first_line.chars().take(40).collect::<String>()
        ));
    }

    let open_braces = trimmed.chars().filter(|c| *c == '{').count();
    let close_braces = trimmed.chars().filter(|c| *c == '}').count();
    if open_braces != close_braces {
        return Err(format!(
            "unbalanced braces: {} open, {} close",
            open_braces, close_braces
        ));
    }

    // Only check bracket balance for flowchart/graph (not state diagrams which use [*])
    if first_line.starts_with("graph") || first_line.starts_with("flowchart") {
        let open_brackets = trimmed.chars().filter(|c| *c == '[').count();
        let close_brackets = trimmed.chars().filter(|c| *c == ']').count();
        if open_brackets != close_brackets {
            return Err(format!(
                "unbalanced brackets: {} open, {} close",
                open_brackets, close_brackets
            ));
        }
    }

    if trimmed.lines().count() < 2 {
        return Err("diagram too short (needs at least a type and one definition)".to_string());
    }

    Ok(())
}

// ─── Main post-processing pipeline ───────────────────────────────────────

/// Sanitize and validate all Mermaid diagrams in generated markdown content.
/// 1. Sanitizes each diagram (fixes known syntax issues in labels)
/// 2. Validates structure (balanced delimiters, known types)
/// 3. Strips diagrams that remain invalid after sanitization
fn validate_and_fix_mermaid_diagrams(content: &str, module_name: &str) -> String {
    let mut result = content.to_string();
    let mut search_from = 0;

    loop {
        let fence_open = "```mermaid";
        let fence_close = "```";

        // Find the next ```mermaid block
        let start = match result[search_from..].find(fence_open) {
            Some(pos) => search_from + pos,
            None => break,
        };

        let body_start = start + fence_open.len();

        // Find the closing ```
        let body_end = match result[body_start..].find(fence_close) {
            Some(pos) => body_start + pos,
            None => {
                warn!(
                    "Module '{}': Unclosed mermaid block, removing trailing content",
                    module_name
                );
                result.truncate(start);
                break;
            }
        };

        let block_end = body_end + fence_close.len();
        let raw_diagram = result[body_start..body_end].trim().to_string();

        // Step 1: Sanitize
        let sanitized = sanitize_mermaid_content(&raw_diagram);

        // Step 2: Validate
        match validate_single_mermaid(&sanitized) {
            Ok(()) => {
                // Replace the original diagram body with the sanitized version
                let new_block = format!("```mermaid\n{}\n```", sanitized);
                result.replace_range(start..block_end, &new_block);
                search_from = start + new_block.len();
            }
            Err(reason) => {
                warn!(
                    "Module '{}': Removing invalid mermaid diagram ({}): {}",
                    module_name,
                    reason,
                    sanitized.lines().next().unwrap_or("(empty)")
                );
                result.replace_range(start..block_end, "");
                // Don't advance search_from — content shifted
            }
        }
    }

    result
}

/// Extract JSON from an LLM response that may contain markdown fences
fn extract_json_from_response(response: &str) -> Option<serde_json::Value> {
    // Try direct parse
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(response) {
        return Some(v);
    }

    // Try to extract from <GROUPED_COMPONENTS> ... </GROUPED_COMPONENTS>
    if let Some(start) = response.find("<GROUPED_COMPONENTS>") {
        if let Some(rel_end) = response[start..].find("</GROUPED_COMPONENTS>") {
            let json_str = &response[start + 20..start + rel_end].trim();
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(json_str) {
                return Some(v);
            }
        }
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

// ---------------------------------------------------------------------------
// Hierarchical Clustering and Processing
// ---------------------------------------------------------------------------

use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;

type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

fn cluster_modules<'a>(
    leaf_nodes: &'a [String],
    components: &'a HashMap<String, gatomia_analyzer::models::Node>,
    config: &'a Config,
    llm_client: &'a Box<dyn gatomia_llm::LlmClient>,
    prompt_engine: &'a gatomia_llm::prompts::PromptEngine<'a>,
    current_module_name: Option<String>,
) -> BoxFuture<'a, Result<ModuleTree>> {
    Box::pin(async move {
        let mut leaf_nodes_by_file: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for leaf_id in leaf_nodes {
            if let Some(node) = components.get(leaf_id) {
                leaf_nodes_by_file
                    .entry(node.relative_path.clone())
                    .or_default()
                    .push(leaf_id.clone());
            } else {
                warn!(
                    "Skipping invalid leaf node '{}' - not found in components",
                    leaf_id
                );
            }
        }

        let mut potential_core_components = String::new();
        let mut potential_core_components_with_code = String::new();
        for (file, nodes) in &leaf_nodes_by_file {
            potential_core_components.push_str(&format!("# {}\n", file));
            potential_core_components_with_code.push_str(&format!("# {}\n", file));
            for leaf_id in nodes {
                potential_core_components.push_str(&format!("\t{}\n", leaf_id));
                potential_core_components_with_code.push_str(&format!("\t{}\n", leaf_id));
                if let Some(node) = components.get(leaf_id) {
                    if let Some(code) = &node.source_code {
                        potential_core_components_with_code.push_str(&format!("{}\n", code));
                    }
                }
            }
        }

        let token_count = potential_core_components_with_code.len() / 4;
        let max_tokens = config.max_token_per_module as usize;

        info!("DEBUG_TOKEN_CHECK: leaf_nodes.len()={}", leaf_nodes.len());
        info!(
            "DEBUG_TOKEN_CHECK: potential_core_components_with_code.len()={}",
            potential_core_components_with_code.len()
        );
        info!("DEBUG_TOKEN_CHECK: estimated token_count={}", token_count);
        info!("DEBUG_TOKEN_CHECK: max_tokens={}", max_tokens);

        if token_count <= max_tokens {
            debug!(
                "Skipping clustering for {:?} because potential core components are too few: {} tokens",
                current_module_name, token_count
            );
            return Ok(ModuleTree::new());
        }

        info!(
            "🔍 Clustering modules for '{}'...",
            current_module_name.as_deref().unwrap_or("Root")
        );

        let prompt = if let Some(mod_name) = &current_module_name {
            prompt_engine
                .render_cluster_module_prompt(
                    mod_name,
                    "{}", // current_module_tree is effectively empty since we are building it recursively
                    &potential_core_components,
                )
                .map_err(|e| anyhow::anyhow!("Failed to render cluster prompt: {}", e))?
        } else {
            prompt_engine
                .render_cluster_repo_prompt(&potential_core_components)
                .map_err(|e| anyhow::anyhow!("Failed to render repo cluster prompt: {}", e))?
        };

        let response = llm_client
            .generate_completion(&prompt, Some(&config.cluster_model), Some(0.0))
            .await
            .map_err(|e| anyhow::anyhow!("LLM clustering failed: {}", e))?;

        let mut tree: ModuleTree = extract_json_from_response(&response)
            .and_then(|v| serde_json::from_value::<ModuleTree>(v).ok())
            .unwrap_or_default();

        if tree.len() <= 1 {
            debug!(
                "Skipping clustering for {:?} because module tree is too small: {} modules",
                current_module_name,
                tree.len()
            );
            return Ok(ModuleTree::new());
        }

        // Recursively process children
        let module_names: Vec<String> = tree.keys().cloned().collect();
        for mod_name in module_names {
            let sub_leaf_nodes: Vec<String> = tree
                .get(&mod_name)
                .map(|m| m.components.clone())
                .unwrap_or_default()
                .into_iter()
                .filter(|id| components.contains_key(id))
                .collect();

            if !sub_leaf_nodes.is_empty() {
                if let Ok(child_tree) = cluster_modules(
                    &sub_leaf_nodes,
                    components,
                    config,
                    llm_client,
                    prompt_engine,
                    Some(mod_name.clone()),
                )
                .await
                {
                    if let Some(module_info) = tree.get_mut(&mod_name) {
                        module_info.children = child_tree;
                    }
                }
            }
        }

        Ok(tree)
    })
}

fn get_processing_order(
    tree: &ModuleTree,
    parent_path: &[String],
    order: &mut Vec<(Vec<String>, String)>,
) {
    for (name, node) in tree {
        let mut current_path = parent_path.to_vec();
        current_path.push(name.clone());

        if !node.children.is_empty() {
            get_processing_order(&node.children, &current_path, order);
            order.push((current_path, name.clone()));
        } else {
            order.push((current_path, name.clone()));
        }
    }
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
