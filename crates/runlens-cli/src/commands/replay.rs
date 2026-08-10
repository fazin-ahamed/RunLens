use crate::paths::WorkspacePaths;
use anyhow::Result;
use clap::Parser;

#[derive(Debug, Parser)]
pub struct ReplayArgs {
    #[command(subcommand)]
    pub cmd: ReplayCommand,
}

#[derive(Debug, Parser)]
pub enum ReplayCommand {
    Capture {
        session_id: String,
        #[arg(long, default_value = "strict")]
        mode: String,
    },
    Analyse {
        capture_id: String,
        #[arg(long)]
        json: bool,
    },
    List {
        #[arg(long)]
        json: bool,
    },
}

pub async fn run(_workspace: &WorkspacePaths, _args: &ReplayArgs) -> Result<()> {
    Err(super::not_implemented("replay"))
}
