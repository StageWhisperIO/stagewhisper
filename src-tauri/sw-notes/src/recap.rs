use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::Ordering;

use serde::{Deserialize, Serialize};
use sw_crypto::{decrypt_bytes, encrypt_bytes};

use crate::accumulate::{TranscriptSegment, TranscriptSource};
use crate::cleaned_transcript::CleanedSegment;
use crate::store::{unique_tmp_path, write_via_tmp, SessionRecord, SessionStore, StoreError};
use crate::store_changes::SessionChange;

pub(crate) const RECAP_EXT: &str = "swrecap";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RecapMoment {
    pub insight_id: Option<String>,
    pub at_ms: Option<i64>,
    pub title: String,
    pub why: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RecapInsight {
    pub insight_id: String,
    pub decision: String,
    pub text: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecapLine {
    pub source: TranscriptSource,
    pub original: String,
    #[serde(default)]
    pub cleaned: Option<String>,
    #[serde(default)]
    pub at_ms: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CallRecap {
    pub backend_session_id: String,
    pub title: Option<String>,
    pub summary: Option<String>,
    pub notes_markdown: Option<String>,
    pub languages: Vec<String>,
    pub best_moments: Vec<RecapMoment>,
    pub insights: Vec<RecapInsight>,
    pub ready_at: Option<String>,
    pub lines: Vec<RecapLine>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RecapView {
    pub title: Option<String>,
    pub summary: Option<String>,
    pub notes_markdown: Option<String>,
    pub best_moments: Vec<RecapMoment>,
    pub insights: Vec<RecapInsight>,
    pub segments: Vec<CleanedSegment>,
    pub segment_times_ms: Vec<Option<i64>>,
}

fn line_key(source: TranscriptSource, text: &str) -> (bool, &str) {
    (source == TranscriptSource::You, text.trim())
}

impl CallRecap {
    pub fn recap_title(&self) -> Option<&str> {
        self.title
            .as_deref()
            .map(str::trim)
            .filter(|title| !title.is_empty())
    }

    fn lines_by_segment(&self, segments: &[TranscriptSegment]) -> Vec<Option<&RecapLine>> {
        let mut waiting: HashMap<(bool, &str), VecDeque<&RecapLine>> = HashMap::new();
        for line in &self.lines {
            waiting
                .entry(line_key(line.source, &line.original))
                .or_default()
                .push_back(line);
        }
        segments
            .iter()
            .map(|segment| {
                waiting
                    .get_mut(&line_key(segment.source, &segment.utterance))
                    .and_then(VecDeque::pop_front)
            })
            .collect()
    }

    pub fn cleaned_segments(&self, segments: &[TranscriptSegment]) -> Vec<CleanedSegment> {
        self.lines_by_segment(segments)
            .into_iter()
            .zip(segments)
            .enumerate()
            .filter_map(|(segment_index, (line, segment))| {
                let utterance = match line {
                    Some(line) => line.cleaned.clone()?,
                    None => segment.utterance.clone(),
                };
                Some(CleanedSegment {
                    segment_index,
                    utterance,
                })
            })
            .collect()
    }

    pub fn segment_times_ms(&self, segments: &[TranscriptSegment]) -> Vec<Option<i64>> {
        self.lines_by_segment(segments)
            .into_iter()
            .map(|line| line.and_then(|line| line.at_ms))
            .collect()
    }

    pub fn view(self, record: &SessionRecord) -> RecapView {
        RecapView {
            title: self.title_for(record),
            segments: self.cleaned_segments(&record.segments),
            segment_times_ms: self.segment_times_ms(&record.segments),
            summary: self.summary,
            notes_markdown: self.notes_markdown,
            best_moments: self.best_moments,
            insights: self.insights,
        }
    }

    pub fn refine(&self, mut record: SessionRecord) -> SessionRecord {
        for cleaned in self.cleaned_segments(&record.segments) {
            record.segments[cleaned.segment_index].utterance = cleaned.utterance;
        }
        if let Some(title) = self.title_for(&record) {
            record.title = Some(title);
            record.title_is_auto = true;
        }
        record
    }

    pub fn title_for(&self, record: &SessionRecord) -> Option<String> {
        let named_by_the_user = !record.title_is_auto
            && record
                .title
                .as_deref()
                .is_some_and(|title| !title.trim().is_empty());
        if named_by_the_user {
            return None;
        }
        self.recap_title().map(str::to_string)
    }
}

impl SessionStore {
    fn recap_path_for(&self, session_id: &str) -> Result<PathBuf, StoreError> {
        Ok(self.path_for(session_id)?.with_extension(RECAP_EXT))
    }

    pub fn recap_for(&self, record: &SessionRecord) -> Result<Option<CallRecap>, StoreError> {
        let path = self.recap_path_for(&record.session_id)?;
        let data = match std::fs::read(&path) {
            Ok(data) => data,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(StoreError::Io(err.to_string())),
        };
        let plain =
            decrypt_bytes(&self.file_key, &data).map_err(|e| StoreError::Crypto(e.to_string()))?;
        let recap: CallRecap =
            serde_json::from_slice(&plain).map_err(|e| StoreError::Serde(e.to_string()))?;
        let same_call =
            record.backend_session_id.as_deref() == Some(recap.backend_session_id.as_str());
        Ok(same_call.then_some(recap))
    }

    pub fn show_recaps(&self, shown: bool) {
        if self.recaps_hidden.swap(!shown, Ordering::SeqCst) != shown {
            return;
        }
        for session_id in self.sessions_with_a_recap() {
            self.changes.notify(SessionChange::Saved(session_id));
        }
    }

    pub fn shown_recap_for(&self, record: &SessionRecord) -> Result<Option<CallRecap>, StoreError> {
        if self.recaps_hidden.load(Ordering::SeqCst) {
            return Ok(None);
        }
        self.recap_for(record)
    }

    pub fn refined(&self, record: &SessionRecord) -> Option<SessionRecord> {
        let recap = self.shown_recap_for(record).ok().flatten()?;
        Some(recap.refine(record.clone()))
    }

    pub fn load_refined(&self, session_id: &str) -> Result<Option<SessionRecord>, StoreError> {
        Ok(self
            .load(session_id)?
            .map(|record| self.refined(&record).unwrap_or(record)))
    }

    pub fn save_recap(&self, session_id: &str, recap: &CallRecap) -> Result<bool, StoreError> {
        {
            let _guard = self.lock.lock().unwrap();
            let Some(record) = self.read_raw(session_id)? else {
                return Ok(false);
            };
            if record.backend_session_id.as_deref() != Some(recap.backend_session_id.as_str()) {
                return Ok(false);
            }
            let plain = serde_json::to_vec(recap).map_err(|e| StoreError::Serde(e.to_string()))?;
            let encrypted = encrypt_bytes(&self.file_key, &plain)
                .map_err(|e| StoreError::Crypto(e.to_string()))?;
            let path = self.recap_path_for(session_id)?;
            write_via_tmp(&unique_tmp_path(&path), &path, &encrypted)?;
        }
        self.changes
            .notify(SessionChange::Saved(session_id.to_string()));
        Ok(true)
    }

    pub(crate) fn remove_recap_file(&self, session_id: &str) {
        let Ok(path) = self.recap_path_for(session_id) else {
            return;
        };
        if let Err(err) = std::fs::remove_file(&path) {
            if err.kind() != std::io::ErrorKind::NotFound {
                eprintln!("[store] could not remove the recap of {session_id}: {err}");
            }
        }
    }
}

#[cfg(test)]
#[path = "recap_tests.rs"]
mod tests;
