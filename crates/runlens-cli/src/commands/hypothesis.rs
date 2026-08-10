use crate::paths::WorkspacePaths;
use anyhow::Result;
use clap::Parser;

#[derive(Debug, Parser)]
pub struct HypothesisArgs {
    #[command(subcommand)]
    pub cmd: HypothesisCommand,
}

#[derive(Debug, Parser)]
pub enum HypothesisCommand {
    Create {
        name: String,
        #[arg(long)]
        session: Option<String>,
    },
    Propose {
        workspace_id: String,
        description: String,
        #[arg(long, default_value = "user")]
        author: String,
    },
    List {
        workspace_id: String,
        #[arg(long)]
        status: Option<String>,
    },
    Status {
        hypothesis_id: String,
        status: String,
    },
}

pub async fn run(_workspace: &WorkspacePaths, _args: &HypothesisArgs) -> Result<()> {
    Err(super::not_implemented("hypothesis"))
}
