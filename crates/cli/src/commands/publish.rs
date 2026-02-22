use anyhow::{Context, Result};
use clap::Args;
use gatomia_core::Config;
use gatomia_git::GitManager;
use log::{debug, info, warn};
use std::env;
use std::fs;
use std::path::Path;
use tempfile::tempdir;

#[derive(Args, Debug, Clone)]
pub struct PublishArgs {
    /// Directory containing the Markdown documentation to publish (default: ./docs)
    #[arg(short, long, default_value = "docs")]
    pub input: String,

    /// Override the automatically detected Wiki URL
    #[arg(long)]
    pub wiki_url: Option<String>,

    /// Show detailed progress and debug information
    #[arg(short, long)]
    pub verbose: bool,
}

pub fn execute(args: PublishArgs, _config: &Config) -> Result<()> {
    let input_dir = gatomia_core::validation::validate_repository_path(Path::new(&args.input))
        .context("Invalid input directory")?;
    let input_dir = fs::canonicalize(&input_dir).unwrap_or(input_dir);

    info!("Validating input directory...");
    if !input_dir.exists() || !input_dir.is_dir() {
        anyhow::bail!(
            "Input directory does not exist or is not a directory: {}",
            input_dir.display()
        );
    }

    // Check for markdown files
    let mut md_files = Vec::new();
    for entry in walkdir::WalkDir::new(&input_dir)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if entry.path().is_file() && entry.path().extension().and_then(|s| s.to_str()) == Some("md")
        {
            md_files.push(entry.path().to_path_buf());
        }
    }

    if md_files.is_empty() {
        warn!(
            "No Markdown files found in {}. Nothing to publish.",
            input_dir.display()
        );
        return Ok(());
    }

    info!("Found {} Markdown files to publish", md_files.len());

    info!("Determining Wiki URL...");
    let target_wiki_url = if let Some(url) = args.wiki_url {
        url
    } else {
        let current_dir = env::current_dir().context("Failed to get current directory")?;
        let git_manager = GitManager::new(&current_dir)
            .context("Could not initialize git manager for current directory")?;

        let remote_url = git_manager.get_remote_url(None).ok_or_else(|| {
            anyhow::anyhow!(
                "Could not detect git remote URL. Ensure this is a git repository \
                 with an origin remote, or provide the URL via --wiki-url."
            )
        })?;

        // Transform standard URL to Wiki URL
        if remote_url.ends_with(".git") {
            format!("{}.wiki.git", &remote_url[..remote_url.len() - 4])
        } else {
            format!("{}.wiki.git", remote_url)
        }
    };

    info!("Using Wiki URL: {}", target_wiki_url);

    info!("Cloning Wiki repository...");
    let temp_dir = tempdir().context("Failed to create temporary directory")?;
    let temp_repo_path = temp_dir.path().join("wiki");

    if args.verbose {
        debug!("Cloning {} into {:?}", target_wiki_url, temp_repo_path);
    }

    // Using git command directly for clone and push to handle auth gracefully without complex callbacks
    let clone_status = std::process::Command::new("git")
        .arg("clone")
        .arg(&target_wiki_url)
        .arg(&temp_repo_path)
        .status()?;

    if !clone_status.success() {
        anyhow::bail!(
            "Failed to clone Wiki repository.\n\n\
            Ensure the Wiki feature is enabled in your GitHub repository settings, \
            and that the URL is correct and accessible."
        );
    }

    info!("Wiki repository cloned successfully");
    info!("Publishing documentation...");

    let mut files_copied = 0;
    for item in walkdir::WalkDir::new(&input_dir)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if item.path().is_file() {
            let rel_path = item.path().strip_prefix(&input_dir).unwrap();
            let target_path = temp_repo_path.join(rel_path);

            if let Some(parent) = target_path.parent() {
                fs::create_dir_all(parent)?;
            }

            fs::copy(item.path(), &target_path)?;
            files_copied += 1;

            if args.verbose {
                debug!("Copied {:?}", rel_path);
            }
        }
    }

    if files_copied == 0 {
        warn!("No files were copied.");
        return Ok(());
    }

    // Add and Commit changes using git CLI (since we cloned via subprocess to handle SSH/HTTPS)
    let add_status = std::process::Command::new("git")
        .current_dir(&temp_repo_path)
        .arg("add")
        .arg("-A")
        .status()?;

    if !add_status.success() {
        anyhow::bail!("Failed to git add changes");
    }

    // Check if there are changes
    let status_output = std::process::Command::new("git")
        .current_dir(&temp_repo_path)
        .arg("status")
        .arg("--porcelain")
        .output()?;

    if status_output.stdout.is_empty() {
        info!("No changes to publish. Wiki is up to date.");
        return Ok(());
    }

    let commit_status = std::process::Command::new("git")
        .current_dir(&temp_repo_path)
        .arg("commit")
        .arg("-m")
        .arg("Update documentation via GatomIA CLI")
        .status()?;

    if !commit_status.success() {
        anyhow::bail!("Failed to git commit changes");
    }

    if args.verbose {
        debug!("Pushing changes to remote Wiki repository");
    }

    let push_status = std::process::Command::new("git")
        .current_dir(&temp_repo_path)
        .arg("push")
        .arg("origin")
        .arg("HEAD")
        .status()?;

    if !push_status.success() {
        anyhow::bail!("Failed to commit or push changes");
    }

    info!(
        "Successfully published {} files to the Wiki repository.",
        files_copied
    );

    Ok(())
}
