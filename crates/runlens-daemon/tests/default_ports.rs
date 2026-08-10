use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

#[test]
fn daemon_defaults_match_sdk_websocket_port() {
    let dir = tempfile::tempdir().expect("temp dir");
    std::fs::create_dir(dir.path().join(".git")).expect("git marker");
    std::fs::create_dir(dir.path().join(".runlens")).expect("runlens dir");
    runlens_storage::Repository::open(dir.path().join(".runlens/runlens.sqlite")).expect("store");

    let mut child = Command::new(env!("CARGO_BIN_EXE_runlens-daemon"))
        .current_dir(dir.path())
        .env_remove("RUNLENS_DAEMON_PORT")
        .env_remove("RUNLENS_WS_PORT")
        .env("RUST_LOG", "error")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("daemon");

    let port_file = dir.path().join(".runlens/daemon.port");
    let mut ports = None;
    for _ in 0..50 {
        if let Ok(content) = std::fs::read_to_string(&port_file) {
            if content.lines().count() >= 2 {
                ports = Some(content);
                break;
            }
        }
        if let Some(status) = child.try_wait().expect("daemon status") {
            let output = child.wait_with_output().expect("daemon output");
            panic!("daemon exited {status}: {}", String::from_utf8_lossy(&output.stderr));
        }
        thread::sleep(Duration::from_millis(20));
    }
    let _ = child.kill();
    let _ = child.wait();

    let ports = ports.expect("daemon port file");
    assert_eq!(ports.lines().collect::<Vec<_>>(), ["9877", "9876"]);
}
