use std::sync::{Arc, Mutex};
use std::time::Instant;

use anyhow::Context;
use chrono::Utc;
use runlens_core::chain;
use runlens_core::identifier::Identifier;
use runlens_core::model::{Event, EventSource, PrivacyClassification};
use runlens_storage::Repository;
use tracing::trace;

use crate::redaction::Redactor;

#[derive(Clone)]
pub struct Dispatcher {
    inner: Arc<DispatcherInner>,
}

struct DispatcherInner {
    repo: Repository,
    session_id: String,
    project_id: String,
    redactor: Redactor,
    ulid_gen: Mutex<ulid::Generator>,
    prev_hash: Mutex<String>,
    next_sequence: Mutex<u64>,
    max_events: Option<u64>,
}

impl Dispatcher {
    pub fn new(
        repo: Repository,
        project_id: String,
        session_id: String,
        initial_prev_hash: String,
        max_events: Option<u64>,
    ) -> Self {
        Self::with_state(repo, project_id, session_id, initial_prev_hash, 0, max_events)
    }

    pub fn with_state(
        repo: Repository,
        project_id: String,
        session_id: String,
        initial_prev_hash: String,
        next_sequence: u64,
        max_events: Option<u64>,
    ) -> Self {
        Self {
            inner: Arc::new(DispatcherInner {
                repo,
                session_id,
                project_id,
                redactor: Redactor::default(),
                ulid_gen: Mutex::new(ulid::Generator::new()),
                prev_hash: Mutex::new(initial_prev_hash),
                next_sequence: Mutex::new(next_sequence),
                max_events,
            }),
        }
    }

    pub fn session_id(&self) -> &str {
        &self.inner.session_id
    }
    pub fn project_id(&self) -> &str {
        &self.inner.project_id
    }

    pub fn emit(&self, mut event: Event) -> anyhow::Result<Event> {
        event.utc_timestamp = Utc::now();

        let (mut event, findings) = self.inner.redactor.process_event(event);

        {
            let mut prev = self.inner.prev_hash.lock().unwrap();
            let mut seq = self.inner.next_sequence.lock().unwrap();
            if let Some(max) = self.inner.max_events {
                if *seq >= max {
                    return Err(anyhow::anyhow!("event cap reached: {max}"));
                }
            }
            let mut gen = self.inner.ulid_gen.lock().unwrap();

            event.sequence = *seq;

            if event.event_id.is_empty() {
                let id = Identifier::monotonic(&mut gen);
                event.event_id = id.as_str().to_string();
            }
            event.session_id = self.inner.session_id.clone();
            event.project_id = self.inner.project_id.clone();

            if matches!(event.classification, PrivacyClassification::Unclassified) {
                event.classification = PrivacyClassification::Internal;
            }
            let source_is_empty_other = matches!(&event.source, EventSource::Other(s) if s.is_empty());
            if source_is_empty_other {
                event.source = EventSource::Core;
            }

            let new_hash = chain::seal(&mut event, &prev);
            self.inner.repo.append_event(&event).context("append_event")?;
            *prev = new_hash;
            *seq += 1;
        }

        for finding in &findings {
            if let Err(e) = self.inner.repo.record_redaction(
                &self.inner.session_id,
                Some(&event.event_id),
                finding.kind.as_str(),
                Some((finding.span_start, finding.span_end)),
                &finding.redaction,
                &finding.preview,
            ) {
                tracing::warn!(error=%e, "failed to persist redaction finding");
            }
        }

        trace!(
            session = %self.inner.session_id,
            "event sealed"
        );
        Ok(event)
    }
}

pub fn monotonic_now_ns() -> u64 {
    static ORIGIN: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    let origin = ORIGIN.get_or_init(Instant::now);
    origin.elapsed().as_nanos() as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    use runlens_core::model::{ProjectInfo, SessionInfo, SessionState, Severity};

    #[test]
    fn failed_append_does_not_advance_chain_state() {
        let repo = Repository::in_memory().unwrap();
        let project_id = Identifier::now();
        let session_id = Identifier::now();
        let project_id_text = project_id.to_string();
        let session_id_text = session_id.to_string();
        repo.ensure_project(&ProjectInfo {
            project_id: project_id_text.clone(),
            name: project_id_text.clone(),
            root: "/tmp".into(),
            language_hints: vec![],
        })
        .unwrap();
        repo.create_session(&SessionInfo {
            session_id: session_id_text.clone(),
            project_id: project_id_text.clone(),
            state: SessionState::Recording,
            started_at: Utc::now(),
            stopped_at: None,
            command: None,
            args: vec![],
            labels: vec![],
            source_event_count: 0,
            imported: false,
            bundle_origin: None,
        })
        .unwrap();
        let dispatcher = Dispatcher::new(
            repo.clone(),
            project_id_text.clone(),
            session_id_text.clone(),
            chain::GENESIS_HASH.into(),
            None,
        );
        repo.update_session_state(&session_id_text, SessionState::Complete, Some(Utc::now()), None, 0)
            .unwrap();
        let event = Event::build(
            Identifier::now(),
            session_id,
            project_id,
            0,
            EventSource::Core,
            "test",
            Severity::Info,
            Utc::now(),
            0,
            1,
            serde_json::Value::Null,
            PrivacyClassification::Internal,
        );
        assert!(dispatcher.emit(event.clone()).is_err());
        repo.update_session_state(&session_id_text, SessionState::Recording, None, None, 0)
            .unwrap();
        let persisted = dispatcher.emit(event).unwrap();
        assert_eq!(persisted.sequence, 0);
        assert_eq!(repo.list_events(&session_id_text).unwrap().len(), 1);
    }
}
