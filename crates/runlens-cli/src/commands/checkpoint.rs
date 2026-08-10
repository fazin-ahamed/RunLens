use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
pub struct CheckpointArgs {
    #[command(subcommand)]
    pub action: CheckpointAction,
}

#[derive(Debug, Subcommand)]
pub enum CheckpointAction {
    Create {
        #[arg(long, default_value = ".")]
        root: std::path::PathBuf,
        #[arg(long)]
        message: Option<String>,
        #[arg(long)]
        include_secrets: bool,
    },
    Restore {
        checkpoint_id: String,
        #[arg(long, default_value = "./runlens-restore")]
        output: std::path::PathBuf,
    },
    List {
        #[arg(default_value = "latest")]
        session_id: String,
    },
    Gc {
        #[arg(long)]
        dry_run: bool,
    },
}

pub async fn run(_args: &CheckpointArgs, _workspace: &crate::paths::WorkspacePaths) -> anyhow::Result<()> {
    Err(super::not_implemented("checkpoint"))
}
