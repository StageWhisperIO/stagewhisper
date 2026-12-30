use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use sw_crypto::{decrypt_bytes, encrypt_bytes};

use crate::store::{unique_tmp_path, write_via_tmp, SessionStore, StoreError};

const CALL_KNOWLEDGE_EXT: &str = "swknow";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CallExcerpt {
    #[serde(default)]
    pub source_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

impl SessionStore {
    fn call_knowledge_path_for(&self, backend_session_id: &str) -> Result<PathBuf, StoreError> {
        Ok(self
            .path_for(backend_session_id)?
            .with_extension(CALL_KNOWLEDGE_EXT))
    }

    pub fn save_call_knowledge(
        &self,
        backend_session_id: &str,
        excerpts: &[CallExcerpt],
    ) -> Result<(), StoreError> {
        let path = self.call_knowledge_path_for(backend_session_id)?;
        let plain = serde_json::to_vec(excerpts).map_err(|e| StoreError::Serde(e.to_string()))?;
        let encrypted =
            encrypt_bytes(&self.file_key, &plain).map_err(|e| StoreError::Crypto(e.to_string()))?;
        let _guard = self.lock.lock().unwrap();
        write_via_tmp(&unique_tmp_path(&path), &path, &encrypted)
    }

    pub fn call_knowledge_for(&self, backend_session_id: &str) -> Vec<CallExcerpt> {
        let Ok(path) = self.call_knowledge_path_for(backend_session_id) else {
            return Vec::new();
        };
        let Ok(data) = std::fs::read(&path) else {
            return Vec::new();
        };
        decrypt_bytes(&self.file_key, &data)
            .ok()
            .and_then(|plain| serde_json::from_slice(&plain).ok())
            .unwrap_or_default()
    }

    pub(crate) fn forget_call_knowledge_no_record_keeps(
        &self,
        previous: &[Option<String>],
        kept: Option<&str>,
    ) {
        for backend_session_id in previous.iter().flatten() {
            if Some(backend_session_id.as_str()) != kept {
                self.remove_call_knowledge_file(backend_session_id);
            }
        }
    }

    pub(crate) fn remove_call_knowledge_file(&self, backend_session_id: &str) {
        let Ok(path) = self.call_knowledge_path_for(backend_session_id) else {
            return;
        };
        if let Err(err) = std::fs::remove_file(&path) {
            if err.kind() != std::io::ErrorKind::NotFound {
                eprintln!(
                    "[store] could not remove the call excerpts of {backend_session_id}: {err}"
                );
            }
        }
    }
}

#[cfg(test)]
#[path = "call_knowledge_tests.rs"]
mod tests;
