mod commands;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "mia", version, about, long_about = None)]
#[command(propagate_version = true)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Configure GatomIA settings
    Config(commands::config::ConfigCommand),
    /// Analyze a codebase and generate dependency tracking
    Analyze(commands::analyze::AnalyzeArgs),
    /// Generate Markdown documentation
    Generate(commands::generate::GenerateArgs),
    /// Publish generated documentation to GitHub Wiki
    Publish(commands::publish::PublishArgs),
    /// Update documentation based on recent changes
    Update(commands::update::UpdateArgs),
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    env_logger::init();

    let cli = Cli::parse();

    match &cli.command {
        Commands::Config(args) => commands::config::execute(args).await?,
        Commands::Analyze(args) => {
            let config = gatomia_core::Config::default();
            commands::analyze::execute(args.clone(), &config).await?;
        }
        Commands::Generate(args) => {
            let config = gatomia_core::Config::default();
            commands::generate::execute(args.clone(), &config).await?;
        }
        Commands::Publish(args) => {
            let config = gatomia_core::Config::default();
            commands::publish::execute(args.clone(), &config)?;
        }
        Commands::Update(args) => {
            let config = gatomia_core::Config::default();
            commands::update::execute(args.clone(), &config).await?;
        }
    }

    Ok(())
}
