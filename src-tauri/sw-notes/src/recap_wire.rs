use std::collections::{BTreeMap, HashMap};

use crate::accumulate::TranscriptSource;
use crate::recap::{CallRecap, RecapInsight, RecapLine, RecapMoment};
use serde::Deserialize;

#[derive(Debug, Default, Deserialize)]
pub struct RecapAnswer {
    #[serde(default)]
    pub recap: Option<RecapPublic>,
    #[serde(default)]
    pub lines: Vec<ShownLine>,
}

#[derive(Debug, Default, Deserialize)]
pub struct RecapPublic {
    #[serde(default)]
    pub state: RecapState,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub notes_markdown: Option<String>,
    #[serde(default)]
    pub languages: Option<Vec<String>>,
    #[serde(default)]
    pub best_moments: Option<Vec<RecapMoment>>,
    #[serde(default)]
    pub insights: Option<Vec<RecapInsight>>,
    #[serde(default)]
    pub ready_at: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecapState {
    Pending,
    Ready,
    #[default]
    #[serde(other)]
    Failed,
}

#[derive(Debug, Deserialize)]
pub struct ShownLine {
    pub sequence_number: i64,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub timestamp_ms: Option<i64>,
}

#[derive(Debug, Default, Deserialize)]
pub struct OriginalCall {
    #[serde(default)]
    pub messages: Vec<OriginalLine>,
}

#[derive(Debug, Deserialize)]
pub struct OriginalLine {
    pub sequence_number: i64,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub timestamp_ms: Option<i64>,
    #[serde(default)]
    pub metadata_: Option<serde_json::Value>,
}

impl OriginalLine {
    fn side(&self) -> Option<TranscriptSource> {
        match self.source.as_str() {
            "user_audio" => Some(TranscriptSource::You),
            "system_audio" => Some(TranscriptSource::Others),
            _ => None,
        }
    }

    fn is_final(&self) -> bool {
        self.metadata_
            .as_ref()
            .and_then(|metadata| metadata.get("is_final"))
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(true)
    }
}

fn final_lines(call: OriginalCall) -> Vec<(TranscriptSource, OriginalLine)> {
    let mut by_sequence: BTreeMap<i64, (TranscriptSource, OriginalLine)> = BTreeMap::new();
    for line in call.messages {
        let Some(side) = line.side() else { continue };
        let already_final = by_sequence
            .get(&line.sequence_number)
            .is_some_and(|(_, kept)| kept.is_final());
        if already_final && !line.is_final() {
            continue;
        }
        by_sequence.insert(line.sequence_number, (side, line));
    }
    by_sequence.into_values().collect()
}

fn recap_lines(shown: Vec<ShownLine>, original: OriginalCall) -> Vec<RecapLine> {
    let mut shown: HashMap<i64, ShownLine> = shown
        .into_iter()
        .map(|line| (line.sequence_number, line))
        .collect();
    final_lines(original)
        .into_iter()
        .map(|(source, line)| {
            let shown = shown.remove(&line.sequence_number);
            RecapLine {
                source,
                at_ms: line
                    .timestamp_ms
                    .or(shown.as_ref().and_then(|shown| shown.timestamp_ms)),
                cleaned: shown
                    .map(|shown| shown.text.trim().to_string())
                    .filter(|text| !text.is_empty()),
                original: line.content,
            }
        })
        .collect()
}

pub fn call_recap(
    backend_session_id: &str,
    recap: RecapPublic,
    shown: Vec<ShownLine>,
    original: OriginalCall,
) -> CallRecap {
    let lines = if shown.is_empty() {
        Vec::new()
    } else {
        recap_lines(shown, original)
    };
    CallRecap {
        backend_session_id: backend_session_id.to_string(),
        title: recap.title,
        summary: recap.summary,
        notes_markdown: recap.notes_markdown,
        languages: recap.languages.unwrap_or_default(),
        best_moments: recap.best_moments.unwrap_or_default(),
        insights: recap.insights.unwrap_or_default(),
        ready_at: recap.ready_at,
        lines,
    }
}

#[cfg(test)]
#[path = "recap_wire_tests.rs"]
mod tests;
