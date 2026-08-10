/// Error for subcommands whose CLI surface is parsed but has no engine behind it.
///
/// These used to print a plausible success line (`No divergences detected`,
/// `Registered baseline: ...`) while doing nothing, which is worse than failing.
pub fn not_implemented(command: &str) -> anyhow::Error {
    anyhow::anyhow!("`runlens {command}` is not implemented yet - see docs/LIMITATIONS.md")
}

pub mod init;
pub mod list;
pub mod mcp;
pub mod record;
pub mod redactions;
pub mod show;
pub mod verify;

pub mod bisect;
pub mod bug_report;
pub mod checkpoint;
pub mod ci;
pub mod compare;
pub mod daemon;
pub mod dap;
pub mod db;
pub mod diagnose;
pub mod doctor;
pub mod export;
pub mod graph;
pub mod hypothesis;
pub mod import;
pub mod investigate;
pub mod matrix;
pub mod minimize;
pub mod proxy;
pub mod query;
pub mod regression;
pub mod replay;
pub mod roll;
