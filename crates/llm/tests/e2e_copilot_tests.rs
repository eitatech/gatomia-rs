/// Comprehensive end-to-end integration tests for the GatomIA documentation pipeline.
///
/// These tests use a live Copilot CLI session to validate the full pipeline:
///   Analysis → Clustering → Documentation generation → Output artifacts
///
/// Models:
///   - Primary: gpt-4.1
///   - Fallback: claude-haiku-4.5
///
/// Usage:
///   cargo test -p gt-llm --test e2e_copilot_tests --nocapture
///
/// Prerequisites:
///   - Copilot CLI installed and authenticated (via `gh copilot` or standalone)
///   - Or set COPILOT_CLI_AVAILABLE=1 to force
use gatomia_core::Config;
use std::collections::HashMap;
use tempfile::TempDir;

// ═══════════════════════════════════════════════════════════════════════════
// Test configuration — shared across all tests
// ═══════════════════════════════════════════════════════════════════════════

const PRIMARY_MODEL: &str = "gpt-4.1";
const FALLBACK_MODEL: &str = "claude-haiku-4.5";

fn copilot_config() -> Config {
    Config {
        llm_provider: "copilot".to_string(),
        main_model: PRIMARY_MODEL.to_string(),
        cluster_model: PRIMARY_MODEL.to_string(),
        fallback_model: FALLBACK_MODEL.to_string(),
        max_tokens: 4096,
        max_token_per_module: 8000,
        max_token_per_leaf_module: 4000,
        ..Config::default()
    }
}

fn is_copilot_available() -> bool {
    if std::env::var("COPILOT_CLI_AVAILABLE").is_ok() {
        return true;
    }
    which::which("copilot").is_ok()
        || which::which("github-copilot-cli").is_ok()
        || which::which("copilot-cli").is_ok()
}

// ═══════════════════════════════════════════════════════════════════════════
// Test fixture — minimal repository with Python source code
// ═══════════════════════════════════════════════════════════════════════════

/// Create a minimal test repo with known source files for analysis
fn create_fixture_repo() -> TempDir {
    let tmp = TempDir::new().expect("Failed to create temp dir");
    let root = tmp.path();

    let src_dir = root.join("src");
    std::fs::create_dir_all(&src_dir).unwrap();

    // calculator.py — pure arithmetic functions
    std::fs::write(
        src_dir.join("calculator.py"),
        concat!(
            "\"\"\"A simple calculator module.\"\"\"\n",
            "\n",
            "def add(a: int, b: int) -> int:\n",
            "    \"\"\"Add two numbers.\"\"\"\n",
            "    return a + b\n",
            "\n",
            "def subtract(a: int, b: int) -> int:\n",
            "    \"\"\"Subtract b from a.\"\"\"\n",
            "    return a - b\n",
            "\n",
            "def multiply(a: int, b: int) -> int:\n",
            "    \"\"\"Multiply two numbers.\"\"\"\n",
            "    return a * b\n",
            "\n",
            "def divide(a: float, b: float) -> float:\n",
            "    \"\"\"Divide a by b with error handling.\"\"\"\n",
            "    if b == 0:\n",
            "        raise ValueError(\"Cannot divide by zero\")\n",
            "    return a / b\n",
        ),
    )
    .unwrap();

    // formatter.py — string formatting utilities
    std::fs::write(
        src_dir.join("formatter.py"),
        concat!(
            "\"\"\"String formatting utilities.\"\"\"\n",
            "\n",
            "from calculator import add, multiply\n",
            "\n",
            "def format_result(operation: str, result: float) -> str:\n",
            "    \"\"\"Format a calculation result for display.\"\"\"\n",
            "    return str(operation) + ' = ' + str(round(result, 2))\n",
            "\n",
            "def format_table(rows: list) -> str:\n",
            "    \"\"\"Format rows into a simple ASCII table.\"\"\"\n",
            "    if not rows:\n",
            "        return \"\"\n",
            "    lines = []\n",
            "    for row in rows:\n",
            "        lines.append(str(row))\n",
            "    return '\\n'.join(lines)\n",
        ),
    )
    .unwrap();

    // reporter.py — report generation class
    std::fs::write(
        src_dir.join("reporter.py"),
        concat!(
            "\"\"\"Report generation module.\"\"\"\n",
            "\n",
            "from formatter import format_result, format_table\n",
            "\n",
            "class ReportGenerator:\n",
            "    \"\"\"Generates formatted calculation reports.\"\"\"\n",
            "\n",
            "    def __init__(self, title: str):\n",
            "        self.title = title\n",
            "        self.entries = []\n",
            "\n",
            "    def add_entry(self, operation: str, result: float):\n",
            "        \"\"\"Add a calculation entry to the report.\"\"\"\n",
            "        self.entries.append({'operation': operation, 'result': result})\n",
            "\n",
            "    def generate(self) -> str:\n",
            "        \"\"\"Generate the full report as a string.\"\"\"\n",
            "        output = ['# ' + self.title, '']\n",
            "        for entry in self.entries:\n",
            "            output.append(format_result(entry['operation'], entry['result']))\n",
            "        output.append('')\n",
            "        output.append(format_table(self.entries))\n",
            "        return '\\n'.join(output)\n",
        ),
    )
    .unwrap();

    // README
    std::fs::write(
        root.join("README.md"),
        "# Test Calculator\nA minimal calculator with formatting and report generation.\n",
    )
    .unwrap();

    tmp
}

// ═══════════════════════════════════════════════════════════════════════════
// 1. Configuration Tests
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn test_copilot_config_has_correct_models() {
    let config = copilot_config();
    assert_eq!(config.llm_provider, "copilot");
    assert_eq!(config.main_model, PRIMARY_MODEL);
    assert_eq!(config.cluster_model, PRIMARY_MODEL);
    assert_eq!(config.fallback_model, FALLBACK_MODEL);
    assert_eq!(config.max_tokens, 4096);
}

#[test]
fn test_copilot_client_creation_with_config() {
    let config = copilot_config();
    let client = gatomia_llm::create_llm_client(&config);
    assert!(client.is_ok(), "Should create Copilot client with config");
}

#[test]
fn test_config_with_copilot_token_byok() {
    let config = Config {
        llm_provider: "copilot".to_string(),
        main_model: PRIMARY_MODEL.to_string(),
        copilot_token: Some("ghu_test_token_12345".to_string()),
        ..Config::default()
    };
    let client = gatomia_llm::create_llm_client(&config);
    assert!(client.is_ok(), "Should create BYOK Copilot client");
}

// ═══════════════════════════════════════════════════════════════════════════
// 2. Repository Analysis Tests (no LLM needed)
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn test_fixture_repo_creation() {
    let fixture = create_fixture_repo();
    let root = fixture.path();
    assert!(root.join("src/calculator.py").exists());
    assert!(root.join("src/formatter.py").exists());
    assert!(root.join("src/reporter.py").exists());
    assert!(root.join("README.md").exists());
}

#[test]
fn test_repo_analyzer_scans_fixture() {
    let fixture = create_fixture_repo();
    let analyzer = gatomia_analyzer::RepoAnalyzer::new(None, None).expect("Should create analyzer");
    let structure = analyzer
        .analyze_repository_structure(fixture.path())
        .expect("Should analyze fixture repo");
    assert!(
        structure.get("file_tree").is_some(),
        "Structure should have file_tree"
    );
}

#[test]
fn test_repo_structure_json_serialization() {
    let fixture = create_fixture_repo();
    let output_dir = fixture.path().join("output");
    std::fs::create_dir_all(&output_dir).unwrap();

    let analyzer = gatomia_analyzer::RepoAnalyzer::new(None, None).unwrap();
    let structure = analyzer
        .analyze_repository_structure(fixture.path())
        .unwrap();

    let json = serde_json::to_string_pretty(&structure).unwrap();
    let path = output_dir.join("repo_structure.json");
    std::fs::write(&path, &json).unwrap();

    assert!(path.exists(), "repo_structure.json should be created");
    let parsed: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert!(parsed.get("file_tree").is_some());
}

#[test]
fn test_call_graph_extracts_code_files() {
    let fixture = create_fixture_repo();
    let analyzer = gatomia_analyzer::RepoAnalyzer::new(None, None).unwrap();
    let structure = analyzer
        .analyze_repository_structure(fixture.path())
        .unwrap();

    let file_tree: gatomia_analyzer::FileTreeNode =
        serde_json::from_value(structure["file_tree"].clone()).unwrap();

    let call_graph = gatomia_analyzer::CallGraphAnalyzer::new(fixture.path().to_path_buf());
    let code_files = call_graph.extract_code_files(&file_tree);

    assert!(
        !code_files.is_empty(),
        "Should find at least one code file, found {}",
        code_files.len()
    );

    // Check that Python files are found via pattern matching
    let has_py = code_files.iter().any(
        |f| matches!(f, gatomia_analyzer::FileTreeNode::File { name, .. } if name.ends_with(".py")),
    );
    assert!(has_py, "Should detect .py files");
}

#[test]
fn test_dependency_graph_building() {
    let fixture = create_fixture_repo();
    let analyzer = gatomia_analyzer::RepoAnalyzer::new(None, None).unwrap();
    let structure = analyzer
        .analyze_repository_structure(fixture.path())
        .unwrap();

    let file_tree: gatomia_analyzer::FileTreeNode =
        serde_json::from_value(structure["file_tree"].clone()).unwrap();

    let mut call_graph = gatomia_analyzer::CallGraphAnalyzer::new(fixture.path().to_path_buf());
    let code_files = call_graph.extract_code_files(&file_tree);
    let _ = call_graph.analyze_code_files(&code_files);

    let mut components: HashMap<String, gatomia_analyzer::Node> = HashMap::new();
    for (id, node) in &call_graph.functions {
        components.insert(id.clone(), node.clone());
    }

    let dep_graph = gatomia_analyzer::build_graph_from_components(&components);
    let json = serde_json::to_string_pretty(&dep_graph).unwrap();
    assert!(!json.is_empty(), "Dependency graph should serialize");
}

#[test]
fn test_leaf_node_identification() {
    let fixture = create_fixture_repo();
    let analyzer = gatomia_analyzer::RepoAnalyzer::new(None, None).unwrap();
    let structure = analyzer
        .analyze_repository_structure(fixture.path())
        .unwrap();

    let file_tree: gatomia_analyzer::FileTreeNode =
        serde_json::from_value(structure["file_tree"].clone()).unwrap();

    let mut call_graph = gatomia_analyzer::CallGraphAnalyzer::new(fixture.path().to_path_buf());
    let code_files = call_graph.extract_code_files(&file_tree);
    let _ = call_graph.analyze_code_files(&code_files);

    let mut components: HashMap<String, gatomia_analyzer::Node> = HashMap::new();
    for (id, node) in &call_graph.functions {
        components.insert(id.clone(), node.clone());
    }

    let dep_graph = gatomia_analyzer::build_graph_from_components(&components);
    let leaf_nodes = gatomia_analyzer::get_leaf_nodes(&dep_graph, &components);

    let json = serde_json::to_string_pretty(&leaf_nodes).unwrap();
    assert!(!json.is_empty(), "Leaf nodes JSON should not be empty");
}

// ═══════════════════════════════════════════════════════════════════════════
// 3. Prompt Engine Tests with fixture data
// ═══════════════════════════════════════════════════════════════════════════

#[test]
fn test_prompt_engine_system_prompt_with_copilot_config() {
    let engine = gatomia_llm::prompts::PromptEngine::new();
    let result = engine.render_system_prompt(
        "calculator",
        "test-calculator",
        "1.0.0",
        Some("Use gpt-4.1 to generate detailed API documentation"),
    );
    assert!(result.is_ok());
    let rendered = result.unwrap();
    assert!(!rendered.is_empty());
    assert!(rendered.contains("calculator") || rendered.contains("test-calculator"));
}

#[test]
fn test_prompt_engine_cluster_prompt_with_fixture_data() {
    let engine = gatomia_llm::prompts::PromptEngine::new();

    let components = "\
- add (function) [src/calculator.py]
- subtract (function) [src/calculator.py]
- multiply (function) [src/calculator.py]
- divide (function) [src/calculator.py]
- format_result (function) [src/formatter.py]
- format_table (function) [src/formatter.py]
- ReportGenerator (class) [src/reporter.py]";

    let result = engine.render_cluster_repo_prompt(components);
    assert!(result.is_ok());
    let rendered = result.unwrap();
    assert!(
        rendered.contains("add"),
        "Prompt should reference components"
    );
}

#[test]
fn test_prompt_engine_user_prompt_with_source_code() {
    let engine = gatomia_llm::prompts::PromptEngine::new();

    let module_tree = r#"{"name": "calculator", "components": ["add", "subtract"]}"#;
    let code = "### add (function)\n```python\ndef add(a, b):\n    return a + b\n```\n\n### subtract (function)\n```python\ndef subtract(a, b):\n    return a - b\n```";

    let result = engine.render_user_prompt("calculator", module_tree, code, "calculator");
    assert!(result.is_ok());
    let rendered = result.unwrap();
    assert!(rendered.contains("calculator"));
}

// ═══════════════════════════════════════════════════════════════════════════
// 4. Live Copilot LLM Tests (require Copilot CLI)
// ═══════════════════════════════════════════════════════════════════════════

mod live_copilot {
    use super::*;

    // -----------------------------------------------------------------
    // 4.1 Basic completion
    // -----------------------------------------------------------------

    #[tokio::test]
    async fn test_copilot_basic_completion() {
        if !is_copilot_available() {
            eprintln!("Skipping: Copilot CLI not available");
            return;
        }

        let config = copilot_config();
        let client = gatomia_llm::create_llm_client(&config).unwrap();

        let result = client
            .generate_completion(
                "Respond with exactly: HELLO_WORLD. No other text.",
                None,
                Some(0.0),
            )
            .await;

        assert!(
            result.is_ok(),
            "Basic completion failed: {:?}",
            result.err()
        );
        let text = result.unwrap();
        assert!(!text.is_empty(), "Response should not be empty");
        println!("✅ Basic completion: {}", text.trim());
    }

    // -----------------------------------------------------------------
    // 4.2 Auth status & model listing
    // -----------------------------------------------------------------

    #[tokio::test]
    async fn test_copilot_auth_and_models() {
        if !is_copilot_available() {
            eprintln!("Skipping: Copilot CLI not available");
            return;
        }

        let client = copilot_sdk::Client::builder().build().unwrap();
        client.start().await.unwrap();

        let auth = client.get_auth_status().await.unwrap();
        println!("✅ Auth status: {:?}", auth);

        let models = client.list_models().await.unwrap();
        assert!(
            !models.is_empty(),
            "Should have at least one model available"
        );
        println!(
            "✅ Available models ({}): {:?}",
            models.len(),
            models.iter().map(|m| &m.id).collect::<Vec<_>>()
        );

        client.stop().await;
    }

    // -----------------------------------------------------------------
    // 4.3 JSON-structured response (for clustering)
    // -----------------------------------------------------------------

    #[tokio::test]
    async fn test_copilot_json_response() {
        if !is_copilot_available() {
            eprintln!("Skipping: Copilot CLI not available");
            return;
        }

        let config = copilot_config();
        let client = gatomia_llm::create_llm_client(&config).unwrap();

        let prompt = concat!(
            "Given these code components, group them into logical modules.\n",
            "Return ONLY valid JSON, no markdown fences, no explanation.\n\n",
            "Components:\n",
            "- add (function) [calculator.py]\n",
            "- subtract (function) [calculator.py]\n",
            "- format_result (function) [formatter.py]\n",
            "- ReportGenerator (class) [reporter.py]\n\n",
            "Expected JSON format:\n",
            "{\"modules\": [{\"name\": \"module_name\", \"components\": [\"comp1\"]}]}"
        );

        let result = client.generate_completion(prompt, None, Some(0.0)).await;

        assert!(result.is_ok(), "JSON completion failed: {:?}", result.err());
        let response_text = result.unwrap();
        println!("✅ Raw JSON response:\n{}", response_text);

        let parsed = try_extract_json(&response_text);
        assert!(
            parsed.is_some(),
            "Should be able to extract JSON from response"
        );

        let json = parsed.unwrap();
        assert!(
            json.get("modules").is_some(),
            "JSON should have 'modules' key"
        );

        let modules = json["modules"].as_array().unwrap();
        assert!(!modules.is_empty(), "Should have at least 1 module");
        println!("✅ Parsed {} modules", modules.len());
    }

    // -----------------------------------------------------------------
    // 4.4 Module clustering via real PromptEngine
    // -----------------------------------------------------------------

    #[tokio::test]
    async fn test_copilot_cluster_with_prompt_engine() {
        if !is_copilot_available() {
            eprintln!("Skipping: Copilot CLI not available");
            return;
        }

        let config = copilot_config();
        let client = gatomia_llm::create_llm_client(&config).unwrap();
        let engine = gatomia_llm::prompts::PromptEngine::new();

        let components_summary = "\
- add (function) [src/calculator.py]
- subtract (function) [src/calculator.py]
- multiply (function) [src/calculator.py]
- divide (function) [src/calculator.py]
- format_result (function) [src/formatter.py]
- format_table (function) [src/formatter.py]
- ReportGenerator (class) [src/reporter.py]
- ReportGenerator.add_entry (method) [src/reporter.py]
- ReportGenerator.generate (method) [src/reporter.py]";

        let cluster_prompt = engine
            .render_cluster_repo_prompt(components_summary)
            .unwrap();

        let result = client
            .generate_completion(&cluster_prompt, None, Some(0.0))
            .await;

        assert!(result.is_ok(), "Clustering failed: {:?}", result.err());
        let response = result.unwrap();
        let preview_len = response.len().min(500);
        println!("✅ Cluster response:\n{}", &response[..preview_len]);

        let json = try_extract_json(&response);
        assert!(json.is_some(), "Should extract JSON from cluster response");
    }

    // -----------------------------------------------------------------
    // 4.5 Documentation generation from source code
    // -----------------------------------------------------------------

    #[tokio::test]
    async fn test_copilot_generate_module_doc() {
        if !is_copilot_available() {
            eprintln!("Skipping: Copilot CLI not available");
            return;
        }

        let config = copilot_config();
        let client = gatomia_llm::create_llm_client(&config).unwrap();

        // Use a concise prompt to avoid timeout
        let prompt = concat!(
            "Write a SHORT markdown documentation (max 200 words) for this module:\n\n",
            "Module: calculator\n",
            "Functions:\n",
            "- add(a, b): adds two numbers\n",
            "- subtract(a, b): subtracts b from a\n\n",
            "Include: brief description, function signatures, usage examples."
        );

        let result = client.generate_completion(prompt, None, Some(0.2)).await;

        assert!(result.is_ok(), "Doc generation failed: {:?}", result.err());

        let doc = result.unwrap();
        assert!(!doc.is_empty(), "Generated doc should not be empty");
        assert!(
            doc.len() > 20,
            "Generated doc should have content, got {} chars",
            doc.len()
        );

        let looks_like_doc = doc.contains("add")
            || doc.contains("subtract")
            || doc.contains("calculator")
            || doc.contains('#');
        assert!(looks_like_doc, "Generated doc should reference the module");

        let preview_len = doc.len().min(600);
        println!(
            "✅ Generated doc ({} chars):\n{}",
            doc.len(),
            &doc[..preview_len]
        );
    }

    // -----------------------------------------------------------------
    // 4.6 Full E2E pipeline: analysis → clustering → doc write to disk
    // -----------------------------------------------------------------

    #[tokio::test]
    async fn test_copilot_full_pipeline_e2e() {
        if !is_copilot_available() {
            eprintln!("Skipping: Copilot CLI not available");
            return;
        }

        let fixture = create_fixture_repo();
        let repo_path = fixture.path();
        let output_dir = repo_path.join("docs");
        std::fs::create_dir_all(&output_dir).unwrap();

        let config = copilot_config();
        let engine = gatomia_llm::prompts::PromptEngine::new();

        // --- Stage 1: Analysis ---
        println!("📊 Stage 1: Analyzing repository...");
        let analyzer = gatomia_analyzer::RepoAnalyzer::new(None, None).unwrap();
        let structure = analyzer.analyze_repository_structure(repo_path).unwrap();

        // Write repo_structure.json
        let structure_path = output_dir.join("repo_structure.json");
        std::fs::write(
            &structure_path,
            serde_json::to_string_pretty(&structure).unwrap(),
        )
        .unwrap();
        assert!(structure_path.exists(), "repo_structure.json must exist");

        let file_tree: gatomia_analyzer::FileTreeNode =
            serde_json::from_value(structure["file_tree"].clone()).unwrap();

        let mut call_graph = gatomia_analyzer::CallGraphAnalyzer::new(repo_path.to_path_buf());
        let code_files = call_graph.extract_code_files(&file_tree);
        let _ = call_graph.analyze_code_files(&code_files);

        let mut components: HashMap<String, gatomia_analyzer::Node> = HashMap::new();
        for (id, node) in &call_graph.functions {
            components.insert(id.clone(), node.clone());
        }

        // Write dependency_graph.json
        let dep_graph = gatomia_analyzer::build_graph_from_components(&components);
        let dep_path = output_dir.join("dependency_graph.json");
        std::fs::write(&dep_path, serde_json::to_string_pretty(&dep_graph).unwrap()).unwrap();
        assert!(dep_path.exists(), "dependency_graph.json must exist");

        let leaf_nodes = gatomia_analyzer::get_leaf_nodes(&dep_graph, &components);
        let leaf_path = output_dir.join("leaf_nodes.json");
        std::fs::write(
            &leaf_path,
            serde_json::to_string_pretty(&leaf_nodes).unwrap(),
        )
        .unwrap();
        assert!(leaf_path.exists(), "leaf_nodes.json must exist");

        println!(
            "   ✅ {} components, {} leaf nodes",
            components.len(),
            leaf_nodes.len()
        );

        // --- Stage 2: LLM Clustering ---
        println!("🔗 Stage 2: Clustering via Copilot ({})...", PRIMARY_MODEL);
        let client = gatomia_llm::create_llm_client(&config).unwrap();

        let leaf_summary: String = leaf_nodes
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

        let module_tree = if leaf_summary.is_empty() {
            let all_ids: Vec<serde_json::Value> = components
                .keys()
                .map(|k| serde_json::Value::String(k.clone()))
                .collect();
            serde_json::json!({
                "modules": [{
                    "name": "main",
                    "components": all_ids
                }]
            })
        } else {
            let cluster_prompt = engine.render_cluster_repo_prompt(&leaf_summary).unwrap();

            let cluster_response = client
                .generate_completion(&cluster_prompt, None, Some(0.0))
                .await
                .expect("Clustering LLM call failed");

            try_extract_json(&cluster_response).unwrap_or_else(|| {
                serde_json::json!({
                    "modules": leaf_nodes.iter().map(|id| {
                        serde_json::json!({"name": id, "components": [id]})
                    }).collect::<Vec<_>>()
                })
            })
        };

        let module_tree_path = output_dir.join("module_tree.json");
        std::fs::write(
            &module_tree_path,
            serde_json::to_string_pretty(&module_tree).unwrap(),
        )
        .unwrap();
        assert!(module_tree_path.exists(), "module_tree.json must exist");

        let modules = module_tree
            .get("modules")
            .and_then(|m| m.as_array())
            .cloned()
            .unwrap_or_default();
        println!("   ✅ Clustered into {} modules", modules.len());

        // --- Stage 3: Doc Generation ---
        println!("📝 Stage 3: Generating docs via Copilot...");
        let docs_dir = output_dir.join("modules");
        std::fs::create_dir_all(&docs_dir).unwrap();

        let repo_name = "test-calculator";
        let mut docs_generated = 0;

        for module_value in &modules {
            let module_name = module_value
                .get("name")
                .and_then(|n| n.as_str())
                .unwrap_or("unknown");

            let module_comps = module_value
                .get("components")
                .and_then(|c| c.as_array())
                .cloned()
                .unwrap_or_default();

            let formatted_code: String = module_comps
                .iter()
                .filter_map(|cid| cid.as_str())
                .filter_map(|cid| components.get(cid))
                .map(|node| {
                    let source = node
                        .source_code
                        .as_deref()
                        .unwrap_or("[source not available]");
                    format!(
                        "### {} ({})\n```\n{}\n```\n",
                        node.get_display_name(),
                        node.component_type,
                        source
                    )
                })
                .collect::<Vec<_>>()
                .join("\n");

            let module_tree_str = serde_json::to_string_pretty(module_value).unwrap_or_default();

            let system_prompt = engine
                .render_system_prompt(module_name, repo_name, "1.0.0", None)
                .unwrap();
            let user_prompt = engine
                .render_user_prompt(module_name, &module_tree_str, &formatted_code, "")
                .unwrap();
            let full_prompt = format!("{}\n\n{}", system_prompt, user_prompt);

            match client
                .generate_completion(&full_prompt, None, Some(0.2))
                .await
            {
                Ok(doc) => {
                    let safe_name = sanitize_name(module_name);
                    let doc_path = docs_dir.join(format!("{}.md", safe_name));
                    std::fs::write(&doc_path, &doc).unwrap();
                    docs_generated += 1;
                    println!("   ✅ {} ({} chars)", module_name, doc.len());
                }
                Err(e) => {
                    println!("   ⚠️ {} failed: {}, trying fallback...", module_name, e);
                    if let Ok(doc) = client
                        .generate_completion(&full_prompt, Some(FALLBACK_MODEL), Some(0.2))
                        .await
                    {
                        let safe_name = sanitize_name(module_name);
                        let doc_path = docs_dir.join(format!("{}.md", safe_name));
                        std::fs::write(&doc_path, &doc).unwrap();
                        docs_generated += 1;
                        println!("   ✅ {} via fallback ({} chars)", module_name, doc.len());
                    }
                }
            }
        }

        // --- Stage 4: Metadata ---
        println!("📋 Stage 4: Writing metadata...");
        let metadata = serde_json::json!({
            "repository": repo_name,
            "output_dir": output_dir.to_string_lossy(),
            "total_components": components.len(),
            "total_leaf_nodes": leaf_nodes.len(),
            "total_modules": modules.len(),
            "docs_generated": docs_generated,
            "primary_model": PRIMARY_MODEL,
            "fallback_model": FALLBACK_MODEL,
        });

        let metadata_path = output_dir.join("metadata.json");
        std::fs::write(
            &metadata_path,
            serde_json::to_string_pretty(&metadata).unwrap(),
        )
        .unwrap();
        assert!(metadata_path.exists(), "metadata.json must exist");

        // --- Assertions ---
        println!("\n🔍 Verifying outputs...");
        assert!(structure_path.exists(), "repo_structure.json");
        assert!(dep_path.exists(), "dependency_graph.json");
        assert!(leaf_path.exists(), "leaf_nodes.json");
        assert!(module_tree_path.exists(), "module_tree.json");
        assert!(metadata_path.exists(), "metadata.json");

        let meta: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&metadata_path).unwrap()).unwrap();
        assert_eq!(meta["primary_model"], PRIMARY_MODEL);
        assert_eq!(meta["fallback_model"], FALLBACK_MODEL);

        if !modules.is_empty() {
            let doc_files: Vec<_> = std::fs::read_dir(&docs_dir)
                .unwrap()
                .filter_map(|e| e.ok())
                .filter(|e| e.path().extension().map_or(false, |ext| ext == "md"))
                .collect();
            assert!(
                !doc_files.is_empty(),
                "Should have generated at least 1 module doc"
            );
            println!("   ✅ {} markdown doc files generated", doc_files.len());

            let first_doc = std::fs::read_to_string(doc_files[0].path()).unwrap();
            assert!(first_doc.len() > 50, "Doc should be substantial");
            assert!(
                first_doc.contains('#'),
                "Doc should contain markdown headings"
            );
        }

        println!("\n✅ Full E2E pipeline passed!");
        println!("   📁 Output: {}", output_dir.display());
    }

    // -----------------------------------------------------------------
    // 4.7 Token counter with fixture code
    // -----------------------------------------------------------------

    #[test]
    fn test_token_counter_with_fixture_code() {
        let code = "def add(a: int, b: int) -> int:\n    return a + b\n\ndef subtract(a: int, b: int) -> int:\n    return a - b";
        let count = gatomia_llm::token_counter::TokenCounter::count_tokens(code);
        assert!(count > 20, "Code should have >20 tokens, got {}", count);
        assert!(count < 200, "Code should have <200 tokens, got {}", count);
        println!("✅ Token count for fixture code: {}", count);
    }

    // -----------------------------------------------------------------
    // 4.8 HTML index generation
    // -----------------------------------------------------------------

    #[test]
    fn test_html_index_generation() {
        let tmp = TempDir::new().unwrap();
        let output_dir = tmp.path().to_path_buf();
        let modules_dir = output_dir.join("modules");
        std::fs::create_dir_all(&modules_dir).unwrap();

        std::fs::write(
            modules_dir.join("calculator.md"),
            "# Calculator\nDocs here.",
        )
        .unwrap();
        std::fs::write(modules_dir.join("formatter.md"), "# Formatter\nDocs here.").unwrap();

        let modules = vec![
            serde_json::json!({"name": "calculator", "components": ["add"]}),
            serde_json::json!({"name": "formatter", "components": ["format_result"]}),
        ];

        let mut links = String::new();
        for module_value in &modules {
            let name = module_value["name"].as_str().unwrap();
            let filename = format!("{}.md", name);
            if modules_dir.join(&filename).exists() {
                links.push_str(&format!(
                    "  <li><a href=\"modules/{}\">{}</a></li>\n",
                    filename, name
                ));
            }
        }

        let html = format!(
            "<html><head><title>Docs</title></head><body><ul>\n{}</ul></body></html>",
            links
        );
        std::fs::write(output_dir.join("index.html"), &html).unwrap();

        assert!(output_dir.join("index.html").exists());
        let content = std::fs::read_to_string(output_dir.join("index.html")).unwrap();
        assert!(content.contains("calculator"));
        assert!(content.contains("formatter"));
        println!("✅ HTML index generated with {} modules", modules.len());
    }

    // -----------------------------------------------------------------
    // 4.9 Completion with fallback model
    // -----------------------------------------------------------------

    #[tokio::test]
    async fn test_copilot_fallback_model() {
        if !is_copilot_available() {
            eprintln!("Skipping: Copilot CLI not available");
            return;
        }

        let config = copilot_config();
        let client = gatomia_llm::create_llm_client(&config).unwrap();

        // Test with fallback model explicitly
        let result = client
            .generate_completion(
                "Respond with exactly: FALLBACK_OK. No other text.",
                Some(FALLBACK_MODEL),
                Some(0.0),
            )
            .await;

        assert!(
            result.is_ok(),
            "Fallback model completion failed: {:?}",
            result.err()
        );
        let text = result.unwrap();
        assert!(!text.is_empty(), "Fallback response should not be empty");
        println!(
            "✅ Fallback model ({}) response: {}",
            FALLBACK_MODEL,
            text.trim()
        );
    }

    // -----------------------------------------------------------------
    // 4.10 Multi-turn: cluster then doc from same session
    // -----------------------------------------------------------------

    #[tokio::test]
    async fn test_copilot_sequential_calls() {
        if !is_copilot_available() {
            eprintln!("Skipping: Copilot CLI not available");
            return;
        }

        let config = copilot_config();
        let client = gatomia_llm::create_llm_client(&config).unwrap();

        // Call 1: brief cluster
        let r1 = client
            .generate_completion(
                "List exactly 2 module names for a calculator app. Return ONLY JSON: {\"modules\": [\"name1\", \"name2\"]}",
                None,
                Some(0.0),
            )
            .await;
        assert!(r1.is_ok(), "Call 1 failed: {:?}", r1.err());
        println!("✅ Call 1: {}", r1.unwrap().trim());

        // Call 2: brief doc
        let r2 = client
            .generate_completion(
                "Write a one-line markdown heading for a calculator module.",
                None,
                Some(0.0),
            )
            .await;
        assert!(r2.is_ok(), "Call 2 failed: {:?}", r2.err());
        let doc = r2.unwrap();
        assert!(doc.contains('#'), "Should have markdown heading");
        println!("✅ Call 2: {}", doc.trim());
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// Helpers
// ═══════════════════════════════════════════════════════════════════════════

fn try_extract_json(response: &str) -> Option<serde_json::Value> {
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(response) {
        return Some(v);
    }
    if let Some(start) = response.find("```json") {
        let rest = &response[start + 7..];
        if let Some(end) = rest.find("```") {
            let json_str = rest[..end].trim();
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(json_str) {
                return Some(v);
            }
        }
    }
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

fn sanitize_name(name: &str) -> String {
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
