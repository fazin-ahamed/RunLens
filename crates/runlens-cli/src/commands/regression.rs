use crate::paths::WorkspacePaths;
use anyhow::Result;
use clap::Parser;

#[derive(Debug, Parser)]
pub struct RegressionArgs {
    #[command(subcommand)]
    pub cmd: RegressionCommand,
}

#[derive(Debug, Parser)]
pub enum RegressionCommand {
    Baseline {
        session_id: String,
        #[arg(long)]
        label: Option<String>,
    },
    Check {
        baseline_id: String,
        candidate_session_id: String,
        #[arg(long)]
        json: bool,
    },
    List {
        #[arg(long)]
        json: bool,
    },
}

pub async fn run(_workspace: &WorkspacePaths, _args: &RegressionArgs) -> Result<()> {
    Err(super::not_implemented("regression"))
}
