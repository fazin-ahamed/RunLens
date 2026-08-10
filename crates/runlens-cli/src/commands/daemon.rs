use crate::paths::WorkspacePaths;
use anyhow::{bail, Context, Result};
use clap::Subcommand;
use serde_json::json;
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

#[derive(Debug, Subcommand)]
pub enum DaemonCommand {
    #[command(about = "Show daemon status")]
    Status {
        #[arg(long)]
        json: bool,
    },
}

pub fn run(ws: &WorkspacePaths, command: Option<DaemonCommand>) -> Result<()> {
    match command {
        Some(DaemonCommand::Status { json }) => status(ws, json),
        None => start(),
    }
}

fn status(ws: &WorkspacePaths, json_output: bool) -> Result<()> {
    let content = std::fs::read_to_string(ws.root.join("daemon.port"))
        .context("daemon is not running; start it with `runlens daemon`")?;
    let mut ports = content.lines();
    let ipc_port: u16 = ports
        .next()
        .context("daemon port file is empty")?
        .parse()
        .context("invalid daemon IPC port")?;
    let ws_port: u16 = ports
        .next()
        .unwrap_or("9876")
        .parse()
        .context("invalid daemon WebSocket port")?;
    let addr = SocketAddr::from(([127, 0, 0, 1], ipc_port));
    let running = TcpStream::connect_timeout(&addr, Duration::from_millis(500)).is_ok();

    if !running {
        bail!("daemon port file exists but daemon is not accepting IPC connections");
    }

    if json_output {
        println!("{}", json!({"running": true, "ipc_port": ipc_port, "ws_port": ws_port}));
    } else {
        println!("daemon running (ipc {ipc_port}, ws {ws_port})");
    }
    Ok(())
}

fn start() -> Result<()> {
    let current = std::env::current_exe().context("locating runlens executable")?;
    let daemon_name = if cfg!(windows) {
        "runlens-daemon.exe"
    } else {
        "runlens-daemon"
    };
    let sibling = current
        .parent()
        .map(|dir| dir.join(daemon_name))
        .filter(|path| path.is_file());
    let mut command = sibling
        .map(std::process::Command::new)
        .unwrap_or_else(|| std::process::Command::new(daemon_name));
    let status = command
        .status()
        .context("starting runlens-daemon; install both RunLens binaries")?;
    if !status.success() {
        bail!("runlens-daemon exited with {status}");
    }
    Ok(())
}
