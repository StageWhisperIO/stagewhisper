use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use sw_crypto::{decrypt_bytes, encrypt_bytes};

use crate::accumulate::{TranscriptSegment, TranscriptSource};
use crate::store::{unique_tmp_path, write_via_tmp, SessionRecord, SessionStore, StoreError};

const CLEANED_EXT: &str = "swclean";
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanedSegment {
    pub segment_index: usize,
    pub utterance: String,
}

#[derive(Serialize, Deserialize)]
struct CleanedTranscriptFile {
    source_fingerprint: String,
    segments: Vec<CleanedSegment>,
    #[serde(default)]
    from_shared_pass: bool,
}

fn fnv1a(hash: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(hash, |acc, byte| {
        (acc ^ u64::from(*byte)).wrapping_mul(FNV_PRIME)
    })
}

fn source_tag(source: TranscriptSource) -> &'static [u8] {
    match source {
        TranscriptSource::You => b"you",
        TranscriptSource::Others => b"others",
    }
}

pub fn transcript_fingerprint(segments: &[TranscriptSegment]) -> String {
    let counted = fnv1a(FNV_OFFSET_BASIS, &(segments.len() as u64).to_le_bytes());
    let hash = segments.iter().fold(counted, |acc, segment| {
        let tagged = fnv1a(acc, source_tag(segment.source));
        let sized = fnv1a(tagged, &(segment.utterance.len() as u64).to_le_bytes());
        fnv1a(sized, segment.utterance.as_bytes())
    });
    format!("{hash:016x}")
}

pub fn fits_transcript(cleaned: &[CleanedSegment], segment_count: usize) -> bool {
    let ascending = cleaned
        .windows(2)
        .all(|pair| pair[0].segment_index < pair[1].segment_index);
    let in_range = cleaned
        .last()
        .is_none_or(|last| last.segment_index < segment_count);
    ascending && in_range
}

impl SessionStore {
    fn cleaned_path_for(&self, session_id: &str) -> Result<PathBuf, StoreError> {
        Ok(self.path_for(session_id)?.with_extension(CLEANED_EXT))
    }

    fn current_cleaned_file(
        &self,
        record: &SessionRecord,
    ) -> Result<Option<CleanedTranscriptFile>, StoreError> {
        let path = self.cleaned_path_for(&record.session_id)?;
        if !path.exists() {
            return Ok(None);
        }
        let data = std::fs::read(&path).map_err(|e| StoreError::Io(e.to_string()))?;
        let plain =
            decrypt_bytes(&self.file_key, &data).map_err(|e| StoreError::Crypto(e.to_string()))?;
        let file: CleanedTranscriptFile =
            serde_json::from_slice(&plain).map_err(|e| StoreError::Serde(e.to_string()))?;
        let current = file.source_fingerprint == transcript_fingerprint(&record.segments)
            && fits_transcript(&file.segments, record.segments.len());
        Ok(current.then_some(file))
    }

    pub fn cleaned_segments_for(
        &self,
        record: &SessionRecord,
    ) -> Result<Option<Vec<CleanedSegment>>, StoreError> {
        Ok(self.current_cleaned_file(record)?.map(|file| file.segments))
    }

    pub fn holds_shared_cleanup(&self, record: &SessionRecord) -> Result<bool, StoreError> {
        Ok(self
            .current_cleaned_file(record)?
            .is_some_and(|file| file.from_shared_pass))
    }

    pub fn save_cleaned_segments(
        &self,
        session_id: &str,
        source_fingerprint: &str,
        segments: Vec<CleanedSegment>,
    ) -> Result<bool, StoreError> {
        let _guard = self.lock.lock().unwrap();
        let Some(record) = self.read_raw(session_id)? else {
            return Ok(false);
        };
        if transcript_fingerprint(&record.segments) != source_fingerprint
            || !fits_transcript(&segments, record.segments.len())
        {
            return Ok(false);
        }
        let file = CleanedTranscriptFile {
            source_fingerprint: source_fingerprint.to_string(),
            segments,
            from_shared_pass: true,
        };
        let plain = serde_json::to_vec(&file).map_err(|e| StoreError::Serde(e.to_string()))?;
        let encrypted =
            encrypt_bytes(&self.file_key, &plain).map_err(|e| StoreError::Crypto(e.to_string()))?;
        let path = self.cleaned_path_for(session_id)?;
        write_via_tmp(&unique_tmp_path(&path), &path, &encrypted)?;
        Ok(true)
    }

    pub(crate) fn remove_cleaned_file(&self, session_id: &str) {
        let Ok(path) = self.cleaned_path_for(session_id) else {
            return;
        };
        if let Err(err) = std::fs::remove_file(&path) {
            if err.kind() != std::io::ErrorKind::NotFound {
                eprintln!("[store] could not remove the cleaned transcript of {session_id}: {err}");
            }
        }
    }
}

#[cfg(test)]
#[path = "cleaned_transcript_tests.rs"]
mod tests;
