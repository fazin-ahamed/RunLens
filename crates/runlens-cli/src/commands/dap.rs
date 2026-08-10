use crate::paths::WorkspacePaths;
use anyhow::Result;
use clap::Parser;

#[derive(Debug, Parser)]
pub struct DapArgs {
    #[command(subcommand)]
    pub cmd: DapCommand,
}

#[derive(Debug, Parser)]
pub enum DapCommand {
    Start {
        adapter: String,
        program: String,
        #[arg(long)]
        attach: bool,
        #[arg(long)]
        port: Option<u16>,
    },
    Snapshot {
        session_id: String,
        #[arg(long)]
        label: Option<String>,
    },
    Compare {
        session_id: String,
        snapshot_a: String,
        snapshot_b: String,
    },
}

pub async fn run(_workspace: &WorkspacePaths, _args: &DapArgs) -> Result<()> {
    Err(super::not_implemented("dap"))
}
