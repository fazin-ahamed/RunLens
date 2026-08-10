use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use indexmap::IndexMap;
use runlens_recorder::env_fingerprint::filter_process_env_to_fingerprint;
use runlens_recorder::session::{RecordingOptions, Session, TestAdapterKind};
use runlens_storage::Repository;
use serde_json::{json, Value};

#[allow(clippy::too_many_arguments)]
pub async fn run(
    workspace: &crate::paths::WorkspacePaths,
    cwd: PathBuf,
    label: Option<String>,
    enable_git: bool,
    enable_env: bool,
    enable_profiler: bool,
    profiler_interval_ms: u64,
    fail_on_findings: bool,
    test_adapter: Option<String>,
    json: bool,
    command: Vec<String>,
) -> Result<()> {
    if command.is_empty() {
        match cwd.to_string_lossy().as_ref() {
            "start" => {
                let params = json!({
                    "command": "",
                    "labels": label.into_iter().collect::<Vec<_>>(),
                });
                let result = daemon_call(workspace, "record.start", params)?;
                if json {
                    println!("{}", serde_json::to_string_pretty(&result)?);
                } else {
                    println!(
                        "recording session {}",
                        result["session_id"].as_str().unwrap_or("unknown")
                    );
                }
                return Ok(());
            },
            "stop" => {
                let result = daemon_call(workspace, "record.stop", json!({}))?;
                if json {
                    println!("{}", serde_json::to_string_pretty(&result)?);
                } else {
                    println!("recording stopped");
                }
                return Ok(());
            },
            _ => bail!("no command supplied"),
        }
    }
    std::fs::create_dir_all(&workspace.root)?;
    let repo = Repository::open(&workspace.db_path)?;

    let mut iter = command.into_iter();
    let cmd = iter.next().expect("checked above");
    let args: Vec<String> = iter.collect();
    let env = if enable_env {
        filter_process_env_to_fingerprint(std::env::vars())
    } else {
        IndexMap::new()
    };
    let adapter = match test_adapter.as_deref() {
        None | Some("auto") | Some("") => None,
        Some("pytest") => Some(TestAdapterKind::Pytest),
        Some("junit") => Some(TestAdapterKind::Junit),
        Some("vitest") => Some(TestAdapterKind::Vitest),
        Some("gotest") => Some(TestAdapterKind::Gotest),
        Some(other) => anyhow::bail!("unknown test-adapter {:?}", other),
    };

    let opts = RecordingOptions {
        command: cmd.clone(),
        args,
        working_dir: cwd,
        env,
        label,
        watch_paths: vec![],
        enable_profiler,
        enable_git,
        enable_env,
        profiler_interval_ms,
        test_adapter_hint: adapter,
        fail_on_findings,
        max_events: None,
    };
    let session = Session::new(repo, opts);
    let summary = session.record().await?;
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "session_id": summary.session_id,
            "project_id": summary.project_id,
            "state": summary.state.to_string(),
            "exit_code": summary.exit_code,
            "events": summary.source_event_count,
            "redactions": summary.redaction_findings_total,
        }))?
    );
    Ok(())
}

fn daemon_call(workspace: &crate::paths::WorkspacePaths, method: &str, params: Value) -> Result<Value> {
    let content = std::fs::read_to_string(workspace.root.join("daemon.port"))
        .context("daemon is not running; start it with `runlens daemon`")?;
    let port: u16 = content
        .lines()
        .next()
        .context("daemon port file is empty")?
        .parse()
        .context("invalid daemon IPC port")?;
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream =
        TcpStream::connect_timeout(&addr, Duration::from_secs(1)).context("daemon is not accepting IPC connections")?;
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": method,
        "params": params,
    });
    writeln!(stream, "{}", request)?;

    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line)?;
    let response: Value = serde_json::from_str(&line).context("invalid daemon response")?;
    if let Some(error) = response.get("error") {
        bail!(
            "daemon {method} failed: {}",
            error["message"].as_str().unwrap_or("unknown error")
        );
    }
    response.get("result").cloned().context("daemon response has no result")
}
