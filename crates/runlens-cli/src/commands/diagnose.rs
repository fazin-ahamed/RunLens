use crate::paths::WorkspacePaths;
use anyhow::Result;
use clap::Parser;

#[derive(Debug, Parser)]
pub struct DiagnoseArgs {
    pub session_id: String,
    pub question: Vec<String>,
    #[arg(long)]
    pub json: bool,
}

pub async fn run(_workspace: &WorkspacePaths, _args: &DiagnoseArgs) -> Result<()> {
    Err(super::not_implemented("diagnose"))
}
