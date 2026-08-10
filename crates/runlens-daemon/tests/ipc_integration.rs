use runlens_core::identifier::Identifier;
use runlens_core::model::{EventSource, PrivacyClassification, SessionState, Severity};
use runlens_daemon::{ipc, pipeline, state::DaemonState, subscription::SubscriptionManager};
use runlens_storage::repo::Repository;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::sync::{Notify, RwLock};
use tokio::time::{sleep, Duration};

async fn setup(port: u16) -> (Repository, Arc<Notify>) {
    let repo = Repository::in_memory().unwrap();
    let subscriptions = Arc::new(SubscriptionManager::new());
    let ingest = pipeline::start_ingest_worker(repo.clone(), subscriptions.clone());
    let state = Arc::new(RwLock::new(DaemonState::new(
        ":memory:".into(),
        ingest,
        subscriptions,
        repo.clone(),
    )));
    let shutdown = state.read().await.shutdown.clone();
    let server_shutdown = shutdown.clone();
    tokio::spawn(async move {
        let _ = ipc::serve(port, state, server_shutdown).await;
    });
    sleep(Duration::from_millis(100)).await;
    (repo, shutdown)
}

#[tokio::test]
async fn record_start_creates_project_before_session() {
    let (repo, shutdown) = setup(19800).await;
    let stream = TcpStream::connect("127.0.0.1:19800").await.unwrap();
    let (reader, mut writer) = stream.into_split();
    let mut reader = BufReader::new(reader);
    writer
        .write_all(
            br#"{"jsonrpc":"2.0","id":1,"method":"record.start","params":{"command":"echo"}}
"#,
        )
        .await
        .unwrap();

    let mut line = String::new();
    reader.read_line(&mut line).await.unwrap();
    let response: serde_json::Value = serde_json::from_str(&line).unwrap();
    let session_id = response["result"]["session_id"].as_str().unwrap();
    assert!(runlens_core::identifier::Identifier::from_string(session_id).is_some());
    let session = repo.get_session(session_id).unwrap();
    assert_eq!(session.project_id, "default");
    assert!(repo.get_project("default").unwrap().is_some());

    shutdown.notify_one();
    sleep(Duration::from_millis(50)).await;
}

#[tokio::test]
async fn record_stop_without_id_completes_active_session() {
    let (repo, shutdown) = setup(19801).await;
    let stream = TcpStream::connect("127.0.0.1:19801").await.unwrap();
    let (reader, mut writer) = stream.into_split();
    let mut reader = BufReader::new(reader);

    writer
        .write_all(
            br#"{"jsonrpc":"2.0","id":1,"method":"record.start","params":{}}
"#,
        )
        .await
        .unwrap();
    let mut line = String::new();
    reader.read_line(&mut line).await.unwrap();
    let start: serde_json::Value = serde_json::from_str(&line).unwrap();
    let session_id = start["result"]["session_id"].as_str().unwrap().to_owned();

    writer
        .write_all(
            br#"{"jsonrpc":"2.0","id":2,"method":"record.stop","params":{}}
"#,
        )
        .await
        .unwrap();
    line.clear();
    reader.read_line(&mut line).await.unwrap();
    let stop: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!(stop["result"]["stopped"], true);
    assert_eq!(repo.get_session(&session_id).unwrap().state, SessionState::Complete);

    shutdown.notify_one();
    sleep(Duration::from_millis(50)).await;
}

#[tokio::test]
async fn event_batch_reports_accepted_events() {
    let (_repo, shutdown) = setup(19802).await;
    let stream = TcpStream::connect("127.0.0.1:19802").await.unwrap();
    let (reader, mut writer) = stream.into_split();
    let mut reader = BufReader::new(reader);

    writer
        .write_all(
            br#"{"jsonrpc":"2.0","id":1,"method":"event.emit_batch","params":{"events":[]}}
"#,
        )
        .await
        .unwrap();
    let mut line = String::new();
    reader.read_line(&mut line).await.unwrap();
    let response: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!(response["result"]["accepted"], 0);

    shutdown.notify_one();
    sleep(Duration::from_millis(50)).await;
}

#[tokio::test]
async fn event_batch_reports_rejected_events() {
    let (repo, shutdown) = setup(19804).await;
    let project_id = Identifier::now().to_string();
    let session_id = Identifier::now().to_string();
    repo.ensure_project(&runlens_core::model::ProjectInfo {
        project_id: project_id.clone(),
        name: project_id.clone(),
        root: "/tmp".into(),
        language_hints: vec![],
    })
    .unwrap();
    repo.create_session(&runlens_core::model::SessionInfo {
        session_id: session_id.clone(),
        project_id: project_id.clone(),
        state: SessionState::Recording,
        started_at: chrono::Utc::now(),
        stopped_at: Some(chrono::Utc::now()),
        command: None,
        args: vec![],
        labels: vec![],
        source_event_count: 0,
        imported: false,
        bundle_origin: None,
    })
    .unwrap();
    let event = runlens_core::event_v2::EventV2::new(
        Identifier::now(),
        Identifier::from_string(&session_id).unwrap(),
        Identifier::from_string(&project_id).unwrap(),
        0,
        EventSource::Core,
        "test.event",
        Severity::Info,
        serde_json::json!({}),
        PrivacyClassification::Internal,
    );

    let stream = TcpStream::connect("127.0.0.1:19804").await.unwrap();
    let (reader, mut writer) = stream.into_split();
    let mut reader = BufReader::new(reader);
    let request = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "event.emit_batch",
        "params": {"events": ["malformed", event]}
    });
    writer.write_all(format!("{}\n", request).as_bytes()).await.unwrap();
    let mut line = String::new();
    reader.read_line(&mut line).await.unwrap();
    let response: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!(response["result"]["accepted"], 1);
    let rejected = response["result"]["rejected"].as_array().unwrap();
    assert_eq!(rejected.len(), 1);
    assert_eq!(rejected[0]["index"], 0);
    assert_eq!(repo.list_events(&session_id).unwrap().len(), 1);

    shutdown.notify_one();
    sleep(Duration::from_millis(50)).await;
}

#[tokio::test]
async fn record_stop_rejects_completed_session() {
    let (repo, shutdown) = setup(19803).await;
    repo.ensure_project(&runlens_core::model::ProjectInfo {
        project_id: "project".into(),
        name: "project".into(),
        root: "/tmp".into(),
        language_hints: vec![],
    })
    .unwrap();
    repo.create_session(&runlens_core::model::SessionInfo {
        session_id: "complete".into(),
        project_id: "project".into(),
        state: SessionState::Complete,
        started_at: chrono::Utc::now(),
        stopped_at: Some(chrono::Utc::now()),
        command: None,
        args: vec![],
        labels: vec![],
        source_event_count: 0,
        imported: false,
        bundle_origin: None,
    })
    .unwrap();

    let stream = TcpStream::connect("127.0.0.1:19803").await.unwrap();
    let (reader, mut writer) = stream.into_split();
    let mut reader = BufReader::new(reader);
    writer
        .write_all(
            br#"{"jsonrpc":"2.0","id":1,"method":"record.stop","params":{"session_id":"complete"}}
"#,
        )
        .await
        .unwrap();
    let mut line = String::new();
    reader.read_line(&mut line).await.unwrap();
    let response: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert!(response["error"].is_object());
    assert_eq!(repo.get_session("complete").unwrap().state, SessionState::Complete);

    shutdown.notify_one();
    sleep(Duration::from_millis(50)).await;
}
