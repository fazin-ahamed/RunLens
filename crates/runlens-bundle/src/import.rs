use std::io::Read;
use std::path::{Component, Path};

use chrono::{DateTime, Utc};
use flate2::read::GzDecoder;
use tar::Archive;
use thiserror::Error;

use crate::manifest::{is_compatible, BundleManifest};
use runlens_core::chain;
use runlens_core::model::{ProjectInfo, SessionInfo, SessionState};
use runlens_storage::{Repository, StorageError};

const MAX_ENTRY_BYTES: u64 = 16 * 1024 * 1024;
const MAX_BUNDLE_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct ImportOptions {
    pub overwrite: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ImportReport {
    pub manifest: BundleManifest,
    pub events_imported: u64,
    pub events_skipped_chain_invalid: u64,
    pub artifacts_imported: u64,
    pub bytes_total: u64,
}

#[derive(Debug, Error)]
pub enum ImportError {
    #[error("io: {0}")]
    Io(String),
    #[error("tar: {0}")]
    Tar(String),
    #[error("unsupported bundle version: {0}; supported: {1:?}")]
    UnsupportedBundleVersion(String, Vec<String>),
    #[error("missing manifest")]
    MissingManifest,
    #[error("invariant mismatch: {0}")]
    InvariantMismatch(String),
    #[error("session already exists: {0}")]
    SessionExists(String),
    #[error("unsafe archive path: {0}")]
    UnsafePath(String),
}

impl From<std::io::Error> for ImportError {
    fn from(value: std::io::Error) -> Self {
        ImportError::Io(value.to_string())
    }
}

pub fn import_session(path: &Path, repo: &Repository, opts: ImportOptions) -> Result<ImportReport, ImportError> {
    let file = std::fs::File::open(path)?;
    let decoder = GzDecoder::new(file);
    let mut archive = Archive::new(decoder);

    let mut manifest: Option<BundleManifest> = None;
    let mut events: Vec<runlens_core::model::Event> = Vec::new();
    let mut bytes_total = 0u64;
    let mut has_artifacts = false;

    let entries = archive.entries().map_err(|e| ImportError::Tar(e.to_string()))?;
    for entry_result in entries {
        let mut entry = entry_result.map_err(|e| ImportError::Tar(e.to_string()))?;
        let entry_path = entry.path().map_err(|e| ImportError::Tar(e.to_string()))?.to_path_buf();
        if is_path_unsafe(&entry_path) {
            return Err(ImportError::UnsafePath(entry_path.display().to_string()));
        }
        if !entry.header().entry_type().is_file() {
            return Err(ImportError::Tar(format!("non-file entry: {}", entry_path.display())));
        }

        let declared_size = entry.size();
        if declared_size > MAX_ENTRY_BYTES {
            return Err(ImportError::Tar(format!(
                "entry {} exceeds {} byte limit",
                entry_path.display(),
                MAX_ENTRY_BYTES
            )));
        }
        if bytes_total.saturating_add(declared_size) > MAX_BUNDLE_BYTES {
            return Err(ImportError::Tar(format!(
                "bundle exceeds {} byte limit",
                MAX_BUNDLE_BYTES
            )));
        }
        let mut buf = Vec::new();
        entry.read_to_end(&mut buf)?;
        if buf.len() as u64 != declared_size {
            return Err(ImportError::Tar(format!(
                "size mismatch for {}: header {}, read {}",
                entry_path.display(),
                declared_size,
                buf.len()
            )));
        }
        bytes_total += declared_size;

        let entry_name = entry_path.to_string_lossy().replace('\\', "/");
        if entry_name == "bundle.toml" {
            let content =
                std::str::from_utf8(&buf).map_err(|e| ImportError::Tar(format!("invalid bundle.toml: {e}")))?;
            let parsed: BundleManifest =
                toml::from_str(content).map_err(|e| ImportError::Tar(format!("invalid bundle.toml: {e}")))?;
            if !is_compatible(&parsed.format_version) {
                return Err(ImportError::UnsupportedBundleVersion(
                    parsed.format_version,
                    crate::manifest::COMPATIBLE_VERSIONS
                        .iter()
                        .map(|s| (*s).to_string())
                        .collect(),
                ));
            }
            manifest = Some(parsed);
        } else if entry_name.starts_with("events/") && entry_name.ends_with(".json") {
            let event = serde_json::from_slice(&buf)
                .map_err(|e| ImportError::Tar(format!("invalid event {entry_name}: {e}")))?;
            events.push(event);
        } else if entry_name.starts_with("artifacts/") {
            has_artifacts = true;
        }
    }

    let manifest = manifest.ok_or(ImportError::MissingManifest)?;
    if manifest.event_count != events.len() as u64 {
        return Err(ImportError::InvariantMismatch(format!(
            "event count: expected {}, got {}",
            manifest.event_count,
            events.len()
        )));
    }
    if let Some(expected) = manifest.invariants.event_count {
        if expected != events.len() as u64 {
            return Err(ImportError::InvariantMismatch(format!(
                "invariant event count: expected {expected}, got {}",
                events.len()
            )));
        }
    }

    events.sort_by_key(|e| e.sequence);
    for event in &events {
        if event.session_id != manifest.session.session_id {
            return Err(ImportError::InvariantMismatch(format!(
                "event {} belongs to session {}, expected {}",
                event.event_id, event.session_id, manifest.session.session_id
            )));
        }
        if event.project_id != manifest.project.project_id {
            return Err(ImportError::InvariantMismatch(format!(
                "event {} belongs to project {}, expected {}",
                event.event_id, event.project_id, manifest.project.project_id
            )));
        }
    }
    chain::verify_chain(&events)
        .map_err(|e| ImportError::InvariantMismatch(format!("chain verification failed: {e:?}")))?;
    let actual_head = events.last().and_then(|e| e.current_hash.clone());
    if manifest.head_hash != actual_head {
        return Err(ImportError::InvariantMismatch(format!(
            "head hash: expected {:?}, got {:?}",
            manifest.head_hash, actual_head
        )));
    }
    if manifest.session.source_event_count != events.len() as u64 {
        return Err(ImportError::InvariantMismatch(format!(
            "session event count: expected {}, got {}",
            manifest.session.source_event_count,
            events.len()
        )));
    }
    if let Some(expected) = &manifest.invariants.head_hash {
        if Some(expected) != actual_head.as_ref() {
            return Err(ImportError::InvariantMismatch(format!(
                "invariant head hash: expected {expected}, got {:?}",
                actual_head
            )));
        }
    }

    let project = ProjectInfo {
        project_id: manifest.project.project_id.clone(),
        name: manifest.project.name.clone(),
        root: manifest.project.root.clone(),
        language_hints: manifest.project.language_hints.clone(),
    };
    let session = SessionInfo {
        session_id: manifest.session.session_id.clone(),
        project_id: manifest.project.project_id.clone(),
        state: SessionState::ImportedReadOnly,
        started_at: parse_timestamp(&manifest.session.started_at)?,
        stopped_at: manifest
            .session
            .stopped_at
            .as_deref()
            .map(parse_timestamp)
            .transpose()?,
        command: manifest.session.command.clone(),
        args: manifest.session.args.clone(),
        labels: manifest.session.labels.clone(),
        source_event_count: events.len() as u64,
        imported: true,
        bundle_origin: Some(path.display().to_string()),
    };

    if has_artifacts {
        return Err(ImportError::Tar(
            "artifact entries are not supported; exporter emits no artifacts".into(),
        ));
    }

    repo.replace_imported_session(&project, &session, &events, opts.overwrite)
        .map_err(|error| match error {
            StorageError::SessionExists(id) => ImportError::SessionExists(id),
            other => ImportError::Io(other.to_string()),
        })?;

    Ok(ImportReport {
        manifest,
        events_imported: events.len() as u64,
        events_skipped_chain_invalid: 0,
        artifacts_imported: 0,
        bytes_total,
    })
}

fn parse_timestamp(value: &str) -> Result<DateTime<Utc>, ImportError> {
    DateTime::parse_from_rfc3339(value)
        .map(|value| value.with_timezone(&Utc))
        .map_err(|e| ImportError::InvariantMismatch(format!("invalid timestamp {value}: {e}")))
}

fn is_path_unsafe(path: &Path) -> bool {
    path.as_os_str().is_empty()
        || path.to_string_lossy().contains('\0')
        || path.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
}
