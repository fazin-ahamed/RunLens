use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn runlens_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_runlens"))
}

fn temp_project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut git_dir = dir.path().to_path_buf();
    git_dir.push(".git");
    std::fs::create_dir_all(&git_dir).unwrap();
    dir
}

#[test]
fn e2e_init_creates_store() {
    let dir = temp_project();
    let bin = runlens_bin();
    let out = Command::new(&bin)
        .arg("init")
        .current_dir(dir.path())
        .output()
        .expect("runlens init");
    assert!(
        out.status.success(),
        "init failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let runlens_dir = dir.path().join(".runlens");
    assert!(runlens_dir.exists(), ".runlens should exist");
}

#[test]
fn e2e_init_does_not_create_obsolete_blobs_directory() {
    let dir = temp_project();
    let out = Command::new(runlens_bin())
        .arg("init")
        .current_dir(dir.path())
        .output()
        .expect("runlens init");
    assert!(
        out.status.success(),
        "init failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(!dir.path().join(".runlens/blobs").exists());
}

#[test]
fn e2e_help_succeeds() {
    let bin = runlens_bin();
    let out = Command::new(&bin).arg("--help").output().expect("runlens --help");
    assert!(
        out.status.success(),
        "help failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("runlens"), "help should mention runlens");
}

#[test]
fn e2e_daemon_status_reports_ports() {
    let dir = temp_project();
    let ipc_listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let ipc_port = ipc_listener.local_addr().unwrap().port();
    std::fs::create_dir_all(dir.path().join(".runlens")).unwrap();
    std::fs::write(dir.path().join(".runlens/daemon.port"), format!("{ipc_port}\n9876\n")).unwrap();

    let out = Command::new(runlens_bin())
        .args(["daemon", "status", "--json"])
        .current_dir(dir.path())
        .output()
        .expect("runlens daemon status");
    assert!(
        out.status.success(),
        "daemon status failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).expect("daemon status report");
    assert_eq!(report["running"], true);
    assert_eq!(report["ipc_port"], ipc_port);
    assert_eq!(report["ws_port"], 9876);
}

/// The reserved subcommands must refuse, not fabricate. Before v0.1.0 every one
/// of these printed a confident, entirely made-up result and exited 0.
#[test]
fn e2e_reserved_commands_refuse_instead_of_faking_success() {
    let dir = temp_project();
    let bin = runlens_bin();
    Command::new(&bin).arg("init").current_dir(dir.path()).output().unwrap();

    let invocations: [&[&str]; 7] = [
        &["diagnose", "s1", "why"],
        &["regression", "baseline", "s1"],
        &["replay", "analyse", "cap1"],
        &["dap", "snapshot", "s1"],
        &["matrix", "list"],
        &["hypothesis", "list", "ws1"],
        &["checkpoint", "list"],
    ];
    // phrases the placeholders used to print as if they were real answers
    let fabrications = [
        "No anomaly detected",
        "No divergences detected",
        "Registered baseline",
        "Snapshot taken",
        "No matrices defined",
        "Restored checkpoint",
        "orphan chunks",
    ];

    for args in invocations {
        let out = Command::new(&bin)
            .args(args)
            .current_dir(dir.path())
            .output()
            .unwrap_or_else(|e| panic!("spawn runlens {}: {e}", args.join(" ")));
        assert!(
            !out.status.success(),
            "`runlens {}` exited 0; reserved commands must fail",
            args.join(" ")
        );
        let stdout = String::from_utf8_lossy(&out.stdout);
        for phrase in fabrications {
            assert!(
                !stdout.contains(phrase),
                "`runlens {}` printed fabricated result {phrase:?}",
                args.join(" ")
            );
        }
    }
}

/// `runlens mcp` is what the zed extension and the documented editor config
/// spawn, so it has to actually speak MCP on stdout, with logs kept off stdout.
#[test]
fn e2e_mcp_stdio_answers_initialize() {
    let dir = temp_project();
    let bin = runlens_bin();
    Command::new(&bin).arg("init").current_dir(dir.path()).output().unwrap();

    let mut child = Command::new(&bin)
        .arg("mcp")
        .current_dir(dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn runlens mcp");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\"}\n")
        .expect("write initialize");
    let out = child.wait_with_output().expect("runlens mcp");

    let stdout = String::from_utf8_lossy(&out.stdout);
    let line = stdout.lines().next().unwrap_or_default();
    let response: serde_json::Value =
        serde_json::from_str(line).unwrap_or_else(|e| panic!("stdout must be pure json-rpc, got {line:?}: {e}"));
    assert_eq!(response["result"]["serverInfo"]["name"], "runlens");
}

#[test]
fn e2e_list_empty() {
    let dir = temp_project();
    let bin = runlens_bin();
    Command::new(&bin).arg("init").current_dir(dir.path()).output().unwrap();
    let out = Command::new(&bin)
        .arg("list")
        .current_dir(dir.path())
        .output()
        .expect("runlens list");
    assert!(
        out.status.success(),
        "list failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn e2e_record_captures_allowed_process_environment() {
    let dir = temp_project();
    let bin = runlens_bin();
    Command::new(&bin).arg("init").current_dir(dir.path()).output().unwrap();

    let out = Command::new(&bin)
        .args(["record", ".", "--no-git", "--", "cmd.exe", "/C", "exit", "0"])
        .env("RUNLENS_TEST_SENTINEL", "visible")
        .current_dir(dir.path())
        .output()
        .expect("runlens record");
    assert!(
        out.status.success(),
        "record failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let summary: serde_json::Value = serde_json::from_slice(&out.stdout).expect("record summary");
    let session_id = summary["session_id"].as_str().expect("session id");

    let out = Command::new(&bin)
        .args(["show", session_id, "--json"])
        .current_dir(dir.path())
        .output()
        .expect("runlens show");
    assert!(
        out.status.success(),
        "show failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let events: serde_json::Value = serde_json::from_slice(&out.stdout).expect("show events");
    assert!(
        events.as_array().is_some_and(|events| events.iter().any(|event| {
            event["kind"] == "env.fingerprint"
                && event["payload"]["captured"]
                    .as_array()
                    .is_some_and(|entries| entries.iter().any(|entry| entry["key"] == "RUNLENS_TEST_SENTINEL"))
        })),
        "allowed process environment missing from recording: {events}"
    );
}

#[test]
fn e2e_record_start_uses_daemon_control() {
    let dir = temp_project();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::fs::create_dir_all(dir.path().join(".runlens")).unwrap();
    std::fs::write(dir.path().join(".runlens/daemon.port"), format!("{port}\n9876\n")).unwrap();

    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let request: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(request["method"], "record.start");
        assert_eq!(request["params"]["labels"][0], "nano");
        let mut stream = stream;
        stream
            .write_all(
                br#"{"jsonrpc":"2.0","id":1,"result":{"session_id":"s1"}}
"#,
            )
            .unwrap();
    });

    let out = Command::new(runlens_bin())
        .args(["record", "start", "--label", "nano", "--json"])
        .current_dir(dir.path())
        .output()
        .expect("runlens record start");
    assert!(
        out.status.success(),
        "record start failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let result: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(result["session_id"], "s1");
    server.join().unwrap();
}

#[test]
fn e2e_record_stop_uses_daemon_control() {
    let dir = temp_project();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::fs::create_dir_all(dir.path().join(".runlens")).unwrap();
    std::fs::write(dir.path().join(".runlens/daemon.port"), format!("{port}\n9876\n")).unwrap();

    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let request: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(request["method"], "record.stop");
        let mut stream = stream;
        stream
            .write_all(
                br#"{"jsonrpc":"2.0","id":1,"result":{"stopped":true}}
"#,
            )
            .unwrap();
    });

    let out = Command::new(runlens_bin())
        .args(["record", "stop", "--json"])
        .current_dir(dir.path())
        .output()
        .expect("runlens record stop");
    assert!(
        out.status.success(),
        "record stop failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let result: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(result["stopped"], true);
    server.join().unwrap();
}

#[test]
fn e2e_doctor_runs_registered_checks() {
    let dir = temp_project();
    let bin = runlens_bin();
    Command::new(&bin).arg("init").current_dir(dir.path()).output().unwrap();

    let out = Command::new(&bin)
        .args(["doctor", "--json"])
        .current_dir(dir.path())
        .output()
        .expect("runlens doctor");
    assert!(
        out.status.success(),
        "doctor failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).expect("doctor report");
    assert!(
        report["summary"]["total"].as_u64().unwrap_or(0) >= 4,
        "doctor ran no checks: {report}"
    );
    for name in ["daemon", "database", "disk-space", "file-permissions"] {
        assert!(
            report["checks"]
                .as_array()
                .is_some_and(|checks| checks.iter().any(|check| check["name"] == name)),
            "doctor missing {name} check: {report}"
        );
    }
}

#[test]
fn e2e_verify_missing_session_fails_json() {
    let dir = temp_project();
    let bin = runlens_bin();
    Command::new(&bin).arg("init").current_dir(dir.path()).output().unwrap();

    let out = Command::new(&bin)
        .args(["verify", "missing", "--json"])
        .current_dir(dir.path())
        .output()
        .expect("runlens verify");
    assert!(!out.status.success(), "missing session must not verify successfully");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("\"status\":\"fail\"") || stdout.contains("\"status\": \"fail\""));
}
