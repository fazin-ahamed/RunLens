use crate::paths::WorkspacePaths;
use anyhow::Result;
use clap::Parser;

#[derive(Debug, Parser)]
pub struct MatrixArgs {
    #[command(subcommand)]
    pub cmd: MatrixCommand,
}

#[derive(Debug, Parser)]
pub enum MatrixCommand {
    Define {
        name: String,
        #[arg(long)]
        file: Option<String>,
    },
    Run {
        matrix_id: String,
        #[arg(long, default_value_t = 2)]
        parallel: u32,
    },
    Show {
        matrix_id: String,
        #[arg(long)]
        json: bool,
    },
    List {
        #[arg(long)]
        json: bool,
    },
}

pub async fn run(_workspace: &WorkspacePaths, _args: &MatrixArgs) -> Result<()> {
    Err(super::not_implemented("matrix"))
}
