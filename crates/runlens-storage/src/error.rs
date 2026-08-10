use thiserror::Error;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("Migration error: {0}")]
    Migration(String),
    #[error("Event not found: {0}")]
    EventNotFound(String),
    #[error("Session is not recording: {0}")]
    SessionNotRecording(String),
    #[error("Session already exists: {0}")]
    SessionExists(String),
    #[error("Project metadata conflicts with existing project: {0}")]
    ProjectConflict(String),
    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("Bad data: {0}")]
    BadData(String),
}

pub type StorageResult<T> = Result<T, StorageError>;
