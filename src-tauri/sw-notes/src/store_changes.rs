use std::collections::HashMap;
use std::fs::Metadata;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{Arc, RwLock};
use std::time::UNIX_EPOCH;

use crate::recap::RECAP_EXT;
use crate::store::{SessionStore, SESSION_EXT};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionChange {
    Saved(String),
    Removed(String),
}

pub type SessionChangeObserver = Arc<dyn Fn(SessionChange) + Send + Sync>;

#[derive(Default)]
pub(crate) struct ChangeObserverSlot(RwLock<Option<SessionChangeObserver>>);

impl ChangeObserverSlot {
    fn replace(&self, observer: Option<SessionChangeObserver>) {
        let mut slot = self
            .0
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *slot = observer;
    }

    pub(crate) fn notify(&self, change: SessionChange) {
        let observer = self
            .0
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        if let Some(observer) = observer {
            observer(change);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionFileStat {
    pub session_id: String,
    pub len: u64,
    pub modified_ms: u64,
}

impl SessionStore {
    pub fn set_change_observer(&self, observer: Option<SessionChangeObserver>) {
        self.changes.replace(observer);
    }

    pub fn session_file_stats(&self) -> Vec<SessionFileStat> {
        let Ok(entries) = std::fs::read_dir(self.dir()) else {
            return Vec::new();
        };
        let mut stats = Vec::new();
        let mut recaps: HashMap<String, Metadata> = HashMap::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let session = stem_with_extension(&path, SESSION_EXT);
            let recap = stem_with_extension(&path, RECAP_EXT);
            if session.is_none() && recap.is_none() {
                continue;
            }
            let Some(metadata) = entry.metadata().ok().filter(Metadata::is_file) else {
                continue;
            };
            if let Some(session_id) = session {
                stats.push(stat_of(session_id, &metadata));
            } else if let Some(session_id) = recap {
                recaps.insert(session_id, metadata);
            }
        }
        for stat in &mut stats {
            if let Some(recap) = recaps.get(&stat.session_id) {
                self.include_shown_recap(stat, recap);
            }
        }
        stats
    }

    pub fn session_file_stat(&self, session_id: &str) -> Option<SessionFileStat> {
        let path = self.path_for(session_id).ok()?;
        let recap = std::fs::metadata(path.with_extension(RECAP_EXT))
            .ok()
            .filter(Metadata::is_file);
        let metadata = std::fs::metadata(path).ok().filter(Metadata::is_file)?;
        let mut stat = stat_of(session_id.to_string(), &metadata);
        if let Some(recap) = recap {
            self.include_shown_recap(&mut stat, &recap);
        }
        Some(stat)
    }

    fn include_shown_recap(&self, stat: &mut SessionFileStat, recap: &Metadata) {
        if self.recaps_hidden.load(Ordering::SeqCst) {
            return;
        }
        stat.len += recap.len();
        stat.modified_ms = stat.modified_ms.max(modified_ms(recap));
    }

    pub(crate) fn sessions_with_a_recap(&self) -> Vec<String> {
        std::fs::read_dir(self.dir())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| stem_with_extension(&entry.path(), RECAP_EXT))
            .collect()
    }
}

fn stem_with_extension(path: &Path, wanted: &str) -> Option<String> {
    if path.extension().and_then(|extension| extension.to_str()) != Some(wanted) {
        return None;
    }
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .map(str::to_string)
}

fn stat_of(session_id: String, metadata: &Metadata) -> SessionFileStat {
    SessionFileStat {
        session_id,
        len: metadata.len(),
        modified_ms: modified_ms(metadata),
    }
}

fn modified_ms(metadata: &Metadata) -> u64 {
    metadata
        .modified()
        .ok()
        .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
        .map(|since_epoch| u64::try_from(since_epoch.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

#[cfg(test)]
#[path = "store_changes_tests.rs"]
mod tests;
