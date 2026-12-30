use crate::accumulate::{TranscriptSegment, TranscriptSource};
use crate::store::{LiveSessionRecord, SessionStore, StoreError};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumberedLine {
    pub seq: u64,
    pub source: TranscriptSource,
    pub text: String,
    pub turn: Option<u64>,
}

pub fn last_seq(record: &LiveSessionRecord) -> u64 {
    record
        .segments
        .iter()
        .filter_map(|segment| segment.seq)
        .max()
        .unwrap_or(0)
}

pub fn lines_after(record: &LiveSessionRecord, acknowledged: u64) -> Vec<NumberedLine> {
    let mut lines: Vec<NumberedLine> = record
        .segments
        .iter()
        .filter_map(|segment| {
            segment
                .seq
                .filter(|seq| *seq > acknowledged)
                .map(|seq| NumberedLine {
                    seq,
                    source: segment.source,
                    text: segment.utterance.clone(),
                    turn: segment.turn,
                })
        })
        .collect();
    lines.sort_by_key(|line| line.seq);
    lines.dedup_by_key(|line| line.seq);
    lines
}

impl SessionStore {
    pub fn live_append_numbered_segment(
        &self,
        session_id: &str,
        source: TranscriptSource,
        utterance: &str,
        seq: u64,
        turn: Option<u64>,
        now_ms: u64,
    ) -> Result<bool, StoreError> {
        let trimmed = utterance.trim();
        if trimmed.is_empty() {
            return Ok(false);
        }
        let _guard = self.lock.lock().unwrap();
        let Some(mut record) = self.read_live_raw(session_id)? else {
            return Ok(false);
        };
        record.segments.push(TranscriptSegment {
            source,
            utterance: trimmed.to_string(),
            speaker_id: None,
            speaker_label: None,
            seq: Some(seq),
            turn,
        });
        record.updated_at_ms = now_ms;
        self.write_live_raw(&record)?;
        Ok(true)
    }

    pub fn live_numbered_lines_after(
        &self,
        session_id: &str,
        acknowledged: u64,
    ) -> Result<Vec<NumberedLine>, StoreError> {
        let _guard = self.lock.lock().unwrap();
        Ok(self
            .read_live_raw(session_id)?
            .map(|record| lines_after(&record, acknowledged))
            .unwrap_or_default())
    }

    pub fn live_last_seq(&self, session_id: &str) -> Result<u64, StoreError> {
        let _guard = self.lock.lock().unwrap();
        Ok(self
            .read_live_raw(session_id)?
            .map(|record| last_seq(&record))
            .unwrap_or(0))
    }
}

#[cfg(test)]
#[path = "numbered_lines_tests.rs"]
mod tests;
