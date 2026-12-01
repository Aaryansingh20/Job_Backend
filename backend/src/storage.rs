use std::path::{Path, PathBuf};
use tokio::{
    fs::{self, OpenOptions},
    io::AsyncWriteExt,
    sync::Mutex,
};

use crate::{
    error::AppError,
    models::{RejectedUploadLog, StoredDocument},
};

pub struct LocalStore {
    docs_path: PathBuf,
    rejected_log_path: PathBuf,
    lock: Mutex<()>,
}

impl LocalStore {
    pub async fn init(data_dir: &str, logs_dir: &str) -> Result<Self, AppError> {
        fs::create_dir_all(data_dir)
            .await
            .map_err(|e| AppError::Internal(format!("Failed to create data dir: {e}")))?;
        fs::create_dir_all(logs_dir)
            .await
            .map_err(|e| AppError::Internal(format!("Failed to create logs dir: {e}")))?;

        let docs_path = Path::new(data_dir).join("documents.json");
        if !docs_path.exists() {
            fs::write(&docs_path, "[]")
                .await
                .map_err(|e| AppError::Internal(format!("Failed to init documents.json: {e}")))?;
        }

        let rejected_log_path = Path::new(logs_dir).join("rejected_uploads.jsonl");

        Ok(Self {
            docs_path,
            rejected_log_path,
            lock: Mutex::new(()),
        })
    }

    pub async fn save_document(&self, doc: StoredDocument) -> Result<StoredDocument, AppError> {
        let _guard = self.lock.lock().await;

        let raw = fs::read_to_string(&self.docs_path)
            .await
            .map_err(|e| AppError::Internal(format!("Failed to read documents store: {e}")))?;

        let mut docs: Vec<StoredDocument> = serde_json::from_str(&raw)
            .map_err(|e| AppError::Internal(format!("Corrupt documents.json: {e}")))?;

        docs.push(doc.clone());

        let updated = serde_json::to_string_pretty(&docs)
            .map_err(|e| AppError::Internal(format!("Failed to serialize documents: {e}")))?;

        fs::write(&self.docs_path, updated)
            .await
            .map_err(|e| AppError::Internal(format!("Failed to write documents store: {e}")))?;

        Ok(doc)
    }

    pub async fn list_documents(&self) -> Result<Vec<StoredDocument>, AppError> {
        let _guard = self.lock.lock().await;

        let raw = fs::read_to_string(&self.docs_path)
            .await
            .map_err(|e| AppError::Internal(format!("Failed to read documents store: {e}")))?;

        let docs: Vec<StoredDocument> = serde_json::from_str(&raw)
            .map_err(|e| AppError::Internal(format!("Corrupt documents.json: {e}")))?;

        Ok(docs)
    }

    pub async fn log_rejected_upload(&self, entry: RejectedUploadLog) -> Result<(), AppError> {
        let _guard = self.lock.lock().await;

        let mut line = serde_json::to_string(&entry)
            .map_err(|e| AppError::Internal(format!("Failed to serialize rejection log: {e}")))?;
        line.push('\n');

        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.rejected_log_path)
            .await
            .map_err(|e| AppError::Internal(format!("Failed to open rejected_uploads.jsonl: {e}")))?;

        file.write_all(line.as_bytes())
            .await
            .map_err(|e| AppError::Internal(format!("Failed to append rejection log: {e}")))?;

        Ok(())
    }
}