use crate::subscription::SubscriptionManager;
use runlens_core::chain;
use runlens_core::event_v2::EventV2;
use runlens_core::model::{ProjectInfo, SessionInfo, SessionState};
use runlens_recorder::dispatch::Dispatcher;
use runlens_storage::{Repository, StorageError};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{mpsc, oneshot};
use tokio::time::{interval, Duration};

const EVENTS_PER_COMMIT: usize = 100;
const COMMIT_WINDOW_MS: u64 = 50;

#[derive(Clone)]
pub struct IngestHandle {
    sender: mpsc::Sender<PendingEvent>,
}

impl IngestHandle {
    pub async fn ingest(&self, event: EventV2) -> Result<(), String> {
        let (ack, result) = oneshot::channel();
        self.sender
            .send(PendingEvent { event, ack })
            .await
            .map_err(|_| "ingest worker is closed".to_owned())?;
        result.await.map_err(|_| "ingest worker stopped".to_owned())?
    }

    pub fn is_closed(&self) -> bool {
        self.sender.is_closed()
    }
}

struct PendingEvent {
    event: EventV2,
    ack: oneshot::Sender<Result<(), String>>,
}

pub fn start_ingest_worker(repo: Repository, subscriptions: Arc<SubscriptionManager>) -> IngestHandle {
    let (sender, rx) = mpsc::channel::<PendingEvent>(10_000);
    let handle = IngestHandle { sender: sender.clone() };

    tokio::spawn(ingest_worker(rx, repo, subscriptions));

    handle
}

async fn ingest_worker(
    mut rx: mpsc::Receiver<PendingEvent>,
    repo: Repository,
    subscriptions: Arc<SubscriptionManager>,
) {
    let mut batch = Vec::with_capacity(EVENTS_PER_COMMIT);
    let mut dispatchers = HashMap::new();
    let mut commit_timer = interval(Duration::from_millis(COMMIT_WINDOW_MS));

    // flush on volume, or on a quiet timer so sparse events still land
    loop {
        tokio::select! {
            Some(event) = rx.recv() => {
                batch.push(event);
                if batch.len() >= EVENTS_PER_COMMIT {
                    commit_events(&mut batch, &repo, &subscriptions, &mut dispatchers).await;
                }
            }
            _ = commit_timer.tick() => {
                if !batch.is_empty() {
                    commit_events(&mut batch, &repo, &subscriptions, &mut dispatchers).await;
                }
            }
            else => break,
        }
    }

    while let Some(event) = rx.recv().await {
        batch.push(event);
    }
    if !batch.is_empty() {
        commit_events(&mut batch, &repo, &subscriptions, &mut dispatchers).await;
    }
}

async fn commit_events(
    batch: &mut Vec<PendingEvent>,
    repo: &Repository,
    subscriptions: &Arc<SubscriptionManager>,
    dispatchers: &mut HashMap<String, Dispatcher>,
) {
    if batch.is_empty() {
        return;
    }

    dispatchers.retain(
        |session_id, _| matches!(repo.get_session(session_id), Ok(session) if session.state == SessionState::Recording),
    );

    for pending in batch.drain(..) {
        let event_v2 = pending.event;
        let session_id = event_v2.session_id.clone();
        match repo.get_session(&session_id) {
            Ok(session) if session.state != SessionState::Recording => {
                tracing::warn!(session = %session_id, state = ?session.state, "event rejected for inactive session");
                let _ = pending.ack.send(Err(format!("session {session_id} is not recording")));
                continue;
            },
            Ok(_) | Err(StorageError::EventNotFound(_)) => {},
            Err(e) => {
                tracing::error!(session = %session_id, ?e, "event rejected while checking session");
                let _ = pending.ack.send(Err(e.to_string()));
                continue;
            },
        }
        let dispatcher = if let Some(dispatcher) = dispatchers.get(&session_id) {
            dispatcher.clone()
        } else {
            match create_dispatcher(repo, &event_v2) {
                Ok(dispatcher) => {
                    dispatchers.insert(session_id.clone(), dispatcher.clone());
                    dispatcher
                },
                Err(e) => {
                    tracing::error!(session = %session_id, ?e, "event rejected before persistence");
                    let _ = pending.ack.send(Err(e.to_string()));
                    continue;
                },
            }
        };

        match dispatcher.emit(event_v2.into()) {
            Ok(event) => {
                subscriptions.publish(&EventV2::from_v1(event)).await;
                let _ = pending.ack.send(Ok(()));
            },
            Err(e) => {
                tracing::error!(session = %session_id, ?e, "event sealing failed");
                let _ = pending.ack.send(Err(e.to_string()));
            },
        }
    }
}

fn create_dispatcher(repo: &Repository, event: &EventV2) -> anyhow::Result<Dispatcher> {
    if repo.get_project(&event.project_id)?.is_none() {
        repo.ensure_project(&ProjectInfo {
            project_id: event.project_id.clone(),
            name: event.project_id.clone(),
            root: std::env::current_dir()
                .map(|path| path.to_string_lossy().into_owned())
                .unwrap_or_default(),
            language_hints: vec![],
        })?;
    }

    match repo.get_session(&event.session_id) {
        Ok(session) => {
            if session.project_id != event.project_id {
                anyhow::bail!(
                    "event project {} does not match session project {}",
                    event.project_id,
                    session.project_id
                );
            }
            if session.imported || session.state == SessionState::ImportedReadOnly {
                anyhow::bail!("cannot ingest into imported read-only session {}", event.session_id);
            }
        },
        Err(StorageError::EventNotFound(_)) => repo.create_session(&SessionInfo {
            session_id: event.session_id.clone(),
            project_id: event.project_id.clone(),
            state: SessionState::Recording,
            started_at: event.utc_timestamp,
            stopped_at: None,
            command: None,
            args: vec![],
            labels: vec![],
            source_event_count: 0,
            imported: false,
            bundle_origin: None,
        })?,
        Err(e) => return Err(e.into()),
    }

    let existing = repo.list_events(&event.session_id)?;
    let (previous_hash, next_sequence) = match existing.last() {
        None => (chain::GENESIS_HASH.to_owned(), 0),
        Some(last) => (
            last.current_hash
                .clone()
                .ok_or_else(|| anyhow::anyhow!("existing session has unsealed events"))?,
            last.sequence + 1,
        ),
    };

    Ok(Dispatcher::with_state(
        repo.clone(),
        event.project_id.clone(),
        event.session_id.clone(),
        previous_hash,
        next_sequence,
        None,
    ))
}
