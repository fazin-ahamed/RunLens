use chrono::TimeZone;
use chrono::Utc;
use runlens_core::chain;
use runlens_core::identifier::Identifier;
use runlens_core::model::{
    Event, EventSource, PrivacyClassification, ProjectInfo, SessionInfo, SessionState, Severity,
};
use runlens_storage::Repository;

fn seed_db() -> Repository {
    let repo = Repository::in_memory().unwrap();
    repo.ensure_project(&ProjectInfo {
        project_id: "p1".into(),
        name: "query-test".into(),
        root: ".".into(),
        language_hints: vec![],
    })
    .unwrap();
    repo.create_session(&SessionInfo {
        session_id: "s1".into(),
        project_id: "p1".into(),
        state: SessionState::Complete,
        started_at: Utc.timestamp_opt(1_735_689_600, 0).single().unwrap(),
        stopped_at: Some(Utc.timestamp_opt(1_735_689_620, 0).single().unwrap()),
        command: None,
        args: vec![],
        labels: vec![],
        source_event_count: 0,
        imported: false,
        bundle_origin: None,
    })
    .unwrap();

    let events = [
        ("e1", "network.response", Severity::Info, "OK"),
        ("e2", "network.response", Severity::Info, "OK"),
        ("e3", "error", Severity::Error, "timeout"),
        ("e4", "marker", Severity::Info, "checkpoint"),
        ("e5", "network.response", Severity::Error, "server_error"),
    ];
    let mut previous_hash = chain::GENESIS_HASH.to_string();
    for (sequence, (id, kind, severity, payload)) in events.into_iter().enumerate() {
        let mut event = Event {
            event_id: id.into(),
            session_id: "s1".into(),
            project_id: "p1".into(),
            sequence: sequence as u64,
            source: EventSource::Core,
            kind: kind.into(),
            severity,
            utc_timestamp: Utc
                .timestamp_opt(1_735_689_600 + sequence as i64 * 5, 0)
                .single()
                .unwrap(),
            monotonic_ns: sequence as u64,
            duration_ns: None,
            correlation_id: None,
            parent_event_id: None,
            payload_version: 1,
            payload: serde_json::Value::String(payload.into()),
            classification: PrivacyClassification::Public,
            previous_hash: None,
            current_hash: None,
        };
        previous_hash = chain::seal(&mut event, &previous_hash);
        repo.insert_event_unchecked(&event).unwrap();
    }
    repo.update_session_state("s1", SessionState::Complete, None, None, 5)
        .unwrap();
    repo
}

fn query(repo: &Repository, rql: &str) -> Vec<serde_json::Value> {
    let conn = repo.conn().lock().unwrap();
    runlens_query::run_query(&conn, rql).unwrap()
}

fn explain(repo: &Repository, rql: &str) -> Vec<serde_json::Value> {
    let conn = repo.conn().lock().unwrap();
    runlens_query::run_explain(&conn, rql).unwrap()
}

#[test]
fn test_query_filter_kind() {
    let repo = seed_db();
    let results = query(&repo, r#"FROM events WHERE kind = "error""#);
    assert_eq!(results.len(), 1);
    assert_eq!(results[0]["id"], "e3");
}

#[test]
fn test_query_filter_severity() {
    let repo = seed_db();
    let results = query(&repo, r#"FROM events WHERE severity = "error""#);
    assert_eq!(results.len(), 2);
}

#[test]
fn test_query_filter_and() {
    let repo = seed_db();
    let results = query(
        &repo,
        r#"FROM events WHERE kind = "network.response" AND severity = "error""#,
    );
    assert_eq!(results.len(), 1);
    assert_eq!(results[0]["id"], "e5");
}

#[test]
fn test_query_order() {
    let repo = seed_db();
    let results = query(
        &repo,
        r#"FROM events WHERE kind = "network.response" ORDER BY sequence DESC"#,
    );
    assert_eq!(results.len(), 3);
}

#[test]
fn test_query_time_window() {
    let repo = seed_db();
    let results = query(&repo, r#"FROM events WITHIN 30s BEFORE "marker""#);
    assert!(!results.is_empty(), "should find events before marker");
}

#[test]
fn test_query_empty() {
    let repo = seed_db();
    let results = query(&repo, r#"FROM events WHERE kind = "nonexistent""#);
    assert!(results.is_empty());
}

#[test]
fn test_query_explain() {
    let repo = seed_db();
    let plan = explain(&repo, r#"FROM events WHERE kind = "error""#);
    assert!(!plan.is_empty(), "explain should return rows");
}

#[test]
fn query_runs_against_repository_schema() {
    let repo = Repository::in_memory().unwrap();
    let project_id = Identifier::now().to_string();
    let session_id = Identifier::now().to_string();
    repo.ensure_project(&ProjectInfo {
        project_id: project_id.clone(),
        name: "query-test".into(),
        root: ".".into(),
        language_hints: vec![],
    })
    .unwrap();
    repo.create_session(&SessionInfo {
        session_id: session_id.clone(),
        project_id: project_id.clone(),
        state: SessionState::Complete,
        started_at: Utc::now(),
        stopped_at: Some(Utc::now()),
        command: None,
        args: vec![],
        labels: vec![],
        source_event_count: 1,
        imported: false,
        bundle_origin: None,
    })
    .unwrap();
    let mut event = Event::build(
        Identifier::now(),
        Identifier::from_string(&session_id).unwrap(),
        Identifier::from_string(&project_id).unwrap(),
        0,
        EventSource::Cli,
        "error",
        Severity::Error,
        Utc::now(),
        0,
        1,
        serde_json::json!({"message": "timeout"}),
        PrivacyClassification::Public,
    );
    chain::seal(&mut event, chain::GENESIS_HASH);
    repo.insert_event_unchecked(&event).unwrap();

    let conn = repo.conn().lock().unwrap();
    let results = runlens_query::run_query(&conn, r#"FROM events WHERE kind = "error""#).unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0]["id"], event.event_id);
}
