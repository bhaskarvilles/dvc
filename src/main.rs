use anyhow::Result;
use clap::{Parser, Subcommand};
use tracing::info;

mod cli;
mod core;
mod merge;
mod partial;
mod storage;

#[cfg(feature = "collab")]
mod collab;

#[derive(Parser)]
#[command(name = "nexus")]
#[command(about = "Next-generation distributed version control system", long_about = None)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Enable verbose logging
    #[arg(short, long, global = true)]
    verbose: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// Initialize a new repository
    Init {
        /// Path to initialize repository (default: current directory)
        #[arg(default_value = ".")]
        path: String,
    },

    /// Add files to staging area
    Add {
        /// Files or patterns to add
        files: Vec<String>,
    },

    /// Create a new commit
    Commit {
        /// Commit message
        #[arg(short, long)]
        message: String,
    },

    /// Show repository status
    Status,

    /// Show commit history
    Log {
        /// Number of commits to show
        #[arg(short, long, default_value = "10")]
        count: usize,
    },

    /// Clone a repository
    Clone {
        /// Repository URL
        url: String,

        /// Destination path
        path: Option<String>,

        /// Enable partial clone
        #[arg(long)]
        partial: bool,

        /// Filter patterns for partial clone
        #[arg(long)]
        filter: Vec<String>,
    },

    /// Push changes to remote
    Push {
        /// Remote name
        #[arg(default_value = "origin")]
        remote: String,

        /// Branch name
        branch: Option<String>,
    },

    /// Pull changes from remote
    Pull {
        /// Remote name
        #[arg(default_value = "origin")]
        remote: String,

        /// Branch name
        branch: Option<String>,
    },

    /// Merge branches
    Merge {
        /// Branch to merge
        branch: String,

        /// Use CRDT-based merge
        #[arg(long, default_value = "true")]
        crdt: bool,
    },

    /// Create or list branches
    Branch {
        /// Branch name to create
        name: Option<String>,

        /// List all branches
        #[arg(short, long)]
        list: bool,
    },

    /// Start a collaboration session
    #[cfg(feature = "collab")]
    Collab {
        /// Start as server
        #[arg(long)]
        server: bool,

        /// Connect to server
        #[arg(long)]
        connect: Option<String>,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    // Initialize tracing
    let log_level = if cli.verbose { "debug" } else { "info" };
    tracing_subscriber::fmt()
        .with_env_filter(log_level)
        .init();

    info!("Nexus DVCS v{}", env!("CARGO_PKG_VERSION"));

    match cli.command {
        Commands::Init { path } => {
            cli::commands::init(&path).await?;
        }
        Commands::Add { files } => {
            cli::commands::add(&files).await?;
        }
        Commands::Commit { message } => {
            cli::commands::commit(&message).await?;
        }
        Commands::Status => {
            cli::commands::status().await?;
        }
        Commands::Log { count } => {
            cli::commands::log(count).await?;
        }
        Commands::Clone {
            url,
            path,
            partial,
            filter,
        } => {
            cli::commands::clone(&url, path.as_deref(), partial, &filter).await?;
        }
        Commands::Push { remote, branch } => {
            cli::commands::push(&remote, branch.as_deref()).await?;
        }
        Commands::Pull { remote, branch } => {
            cli::commands::pull(&remote, branch.as_deref()).await?;
        }
        Commands::Merge { branch, crdt } => {
            cli::commands::merge(&branch, crdt).await?;
        }
        Commands::Branch { name, list } => {
            cli::commands::branch(name.as_deref(), list).await?;
        }
        #[cfg(feature = "collab")]
        Commands::Collab { server, connect } => {
            cli::commands::collab(server, connect.as_deref()).await?;
        }
    }

    Ok(())
}
