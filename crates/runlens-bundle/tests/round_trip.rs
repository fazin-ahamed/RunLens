#![allow(clippy::str_to_string)]

use runlens_bundle::{export_session, import_session, ExportOptions, ImportOptions};
use runlens_core::chain;
use runlens_core::identifier::Identifier;
use runlens_core::model::{Event, EventSource, PrivacyClassification, ProjectInfo, SessionState, Severity};
use runlens_storage::Repository;

#[cfg(any(unix, windows))]
fn write_artifact_bundle(
    path: &std::path::Path,
    project_id: &str,
    session_id: &str,
    invalid_timestamp: bool,
    source_event_count: u64,
) {
    use flate2::write::GzEncoder;
    use flate2::Compression;
    use runlens_bundle::manifest::{
        BundleManifest, ExporterInfo, InvariantSection, ManifestProject, ManifestSession, FORMAT_VERSION,
    };
    use std::fs::File;
    use tar::Builder;

    let manifest = BundleManifest {
        format_version: FORMAT_VERSION.into(),
        exporter: ExporterInfo {
            name: "test".into(),
            version: "0".into(),
        },
        project: ManifestProject {
            project_id: project_id.into(),
            name: "test".into(),
            root: "/tmp".into(),
            language_hints: vec![],
        },
        session: ManifestSession {
            session_id: session_id.into(),
            state: "complete".into(),
            started_at: if invalid_timestamp {
                "not-a-timestamp".into()
            } else {
                chrono::Utc::now().to_rfc3339()
            },
            stopped_at: None,
            command: None,
            args: vec![],
            labels: vec![],
            source_event_count,
            imported: false,
            bundle_origin: None,
        },
        event_count: 0,
        head_hash: None,
        invariants: InvariantSection {
            head_hash: None,
            event_count: Some(0),
            payload_hash: None,
        },
        redacted_event_count: 0,
    };
    let file = File::create(path).unwrap();
    let mut tar = Builder::new(GzEncoder::new(file, Compression::default()));
    let content = toml::to_string(&manifest).unwrap();
    let mut header = tar::Header::new_gnu();
    header.set_size(content.len() as u64);
    header.set_cksum();
    tar.append_data(&mut header, "bundle.toml", content.as_bytes()).unwrap();
    let artifact = b"secret";
    let mut header = tar::Header::new_gnu();
    header.set_size(artifact.len() as u64);
    header.set_cksum();
    tar.append_data(&mut header, "artifacts/link/secret.txt", &artifact[..])
        .unwrap();
    tar.into_inner().unwrap().finish().unwrap();
}

fn ev(seq: u64, kind: &str, session_id: &str, project_id: &str) -> Event {
    Event {
        event_id: Identifier::now().as_str().to_string(),
        session_id: session_id.to_string(),
        project_id: project_id.to_string(),
        sequence: seq,
        source: EventSource::Core,
        kind: kind.into(),
        severity: Severity::Info,
        utc_timestamp: chrono::Utc::now(),
        monotonic_ns: seq * 1_000,
        duration_ns: None,
        correlation_id: None,
        parent_event_id: None,
        payload_version: 1,
        payload: serde_json::Value::Null,
        classification: PrivacyClassification::Public,
        previous_hash: None,
        current_hash: None,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn export_and_import_roundtrip_preserves_chain() {
    let dir_src = tempfile::tempdir().unwrap();
    let dir_dst = tempfile::tempdir().unwrap();
    let repo_src = Repository::open(dir_src.path().join("src.sqlite")).unwrap();
    let repo_dst = Repository::open(dir_dst.path().join("dst.sqlite")).unwrap();

    let project = ProjectInfo {
        project_id: Identifier::now().as_str().to_string(),
        name: "demo".into(),
        root: "~".into(),
        language_hints: vec!["rust".into()],
    };
    repo_src.ensure_project(&project).unwrap();

    let session_id = Identifier::now().as_str().to_string();
    let session = runlens_core::model::SessionInfo {
        session_id: session_id.clone(),
        project_id: project.project_id.clone(),
        state: SessionState::Complete,
        started_at: chrono::Utc::now(),
        stopped_at: Some(chrono::Utc::now()),
        command: Some("echo".into()),
        args: vec![],
        labels: vec![],
        source_event_count: 0,
        imported: false,
        bundle_origin: None,
    };
    repo_src.create_session(&session).unwrap();
    let mut prev = chain::GENESIS_HASH.to_string();
    for i in 0..10 {
        let mut e = ev(
            i,
            if i == 0 { "session.started" } else { "pty.stdout" },
            &session_id,
            &project.project_id,
        );
        let new_hash = chain::seal(&mut e, &prev);
        prev = new_hash;
        repo_src.insert_event_unchecked(&e).unwrap();
    }
    repo_src
        .update_session_state(
            &session_id,
            SessionState::Complete,
            Some(chrono::Utc::now()),
            Some(&prev),
            10,
        )
        .unwrap();

    let bundle_path = dir_src.path().join("demo.runlens");
    let _manifest = export_session(
        &repo_src,
        &session_id,
        ExportOptions {
            out_path: bundle_path.clone(),
            mask_root: Some("~".into()),
        },
    )
    .expect("export");

    let report = import_session(&bundle_path, &repo_dst, ImportOptions { overwrite: false }).expect("import");

    assert_eq!(report.events_imported, 10);
    let imported_project = repo_dst
        .get_project(&project.project_id)
        .unwrap()
        .expect("import creates project metadata");
    assert_eq!(imported_project.name, project.name);
    let imported_session = repo_dst.get_session(&session_id).unwrap();
    assert_eq!(imported_session.state, SessionState::ImportedReadOnly);
    assert!(imported_session.imported);
    assert_eq!(imported_session.bundle_origin, Some(bundle_path.display().to_string()));
    let events_after = repo_dst.list_events(&session_id).unwrap();
    assert_eq!(events_after.len(), 10);
    chain::verify_chain(&events_after).expect("chain verification on import");

    let duplicate = import_session(&bundle_path, &repo_dst, ImportOptions { overwrite: false }).unwrap_err();
    assert!(matches!(duplicate, runlens_bundle::ImportError::SessionExists(_)));

    let replaced =
        import_session(&bundle_path, &repo_dst, ImportOptions { overwrite: true }).expect("overwrite import");
    assert_eq!(replaced.events_imported, 10);
    assert_eq!(repo_dst.list_events(&session_id).unwrap().len(), 10);
}

#[test]
fn failed_overwrite_preserves_session() {
    let source = tempfile::tempdir().unwrap();
    let repo = Repository::in_memory().unwrap();
    repo.ensure_project(&ProjectInfo {
        project_id: "project".into(),
        name: "existing".into(),
        root: "/tmp".into(),
        language_hints: vec![],
    })
    .unwrap();
    repo.create_session(&runlens_core::model::SessionInfo {
        session_id: "session".into(),
        project_id: "project".into(),
        state: SessionState::Complete,
        started_at: chrono::Utc::now(),
        stopped_at: None,
        command: None,
        args: vec![],
        labels: vec!["keep".into()],
        source_event_count: 0,
        imported: false,
        bundle_origin: None,
    })
    .unwrap();

    let bundle = source.path().join("invalid.runlens");
    write_artifact_bundle(&bundle, "project", "session", true, 0);
    let result = import_session(&bundle, &repo, ImportOptions { overwrite: true });

    assert!(matches!(result, Err(runlens_bundle::ImportError::InvariantMismatch(_))));
    assert_eq!(repo.get_session("session").unwrap().labels, vec!["keep"]);
}

#[test]
fn import_rejects_manifest_source_count_mismatch() {
    let source = tempfile::tempdir().unwrap();
    let bundle = source.path().join("valid.runlens");
    write_artifact_bundle(&bundle, "project", "session", false, 1);

    let repo = Repository::in_memory().unwrap();
    let result = import_session(&bundle, &repo, ImportOptions { overwrite: false });
    assert!(matches!(result, Err(runlens_bundle::ImportError::InvariantMismatch(_))));
}

#[test]
fn import_rejects_artifact_entries() {
    let source = tempfile::tempdir().unwrap();
    let bundle = source.path().join("artifacts.runlens");
    write_artifact_bundle(&bundle, "project", "session", false, 0);

    let repo = Repository::in_memory().unwrap();
    let result = import_session(&bundle, &repo, ImportOptions { overwrite: false });
    assert!(matches!(result, Err(runlens_bundle::ImportError::Tar(_))));
    assert!(repo.get_session("session").is_err());
}

#[test]
fn import_rejects_oversized_archive_entry() {
    use flate2::write::GzEncoder;
    use flate2::Compression;
    use std::fs::File;
    use tar::Builder;

    let source = tempfile::tempdir().unwrap();
    let bundle = source.path().join("oversized.runlens");
    let file = File::create(&bundle).unwrap();
    let encoder = GzEncoder::new(file, Compression::default());
    let mut tar = Builder::new(encoder);
    let mut header = tar::Header::new_gnu();
    header.set_path("large").unwrap();
    header.set_size(16 * 1024 * 1024 + 1);
    header.set_cksum();
    tar.append(&header, &[][..]).unwrap();
    tar.into_inner().unwrap().finish().unwrap();

    let repo = Repository::in_memory().unwrap();
    let result = import_session(&bundle, &repo, ImportOptions { overwrite: false });
    assert!(matches!(result, Err(runlens_bundle::ImportError::Tar(_))));
}
