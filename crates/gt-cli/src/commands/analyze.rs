use clap::Args;
use gt_analyzer::{CallGraphAnalyzer, RepoAnalyzer};
use std::path::PathBuf;

#[derive(Args, Debug)]
pub struct AnalyzeArgs {
    #[arg(
        short,
        long,
        help = "Path to the repository to analyze",
        default_value = "."
    )]
    pub path: PathBuf,
}

pub fn execute(args: &AnalyzeArgs) -> anyhow::Result<()> {
    println!("Analyzing repository at: {:?}", args.path);

    let repo_analyzer = RepoAnalyzer::new(None, None)?;
    let result_val = repo_analyzer.analyze_repository_structure(&args.path)?;

    println!("Repository structure analyzed. Gathering code files...");

    // Convert serde_json::Value back to FileTreeNode
    let file_tree: gt_analyzer::FileTreeNode = serde_json::from_value(
        result_val
            .get("file_tree")
            .ok_or_else(|| anyhow::anyhow!("Missing file_tree in result"))?
            .clone(),
    )?;

    let mut call_graph_analyzer = CallGraphAnalyzer::new(args.path.clone());
    let code_files = call_graph_analyzer.extract_code_files(&file_tree);

    println!("Found {} code files. Parsing ASTs...", code_files.len());

    call_graph_analyzer.analyze_code_files(&code_files)?;

    println!("Analysis complete!");
    println!(
        "Total functions/classes found: {}",
        call_graph_analyzer.functions.len()
    );
    println!(
        "Total call relationships found: {}",
        call_graph_analyzer.call_relationships.len()
    );

    Ok(())
}
