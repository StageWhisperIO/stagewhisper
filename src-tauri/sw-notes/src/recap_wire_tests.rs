use super::*;
use serde_json::json;

fn answer(value: serde_json::Value) -> RecapAnswer {
    serde_json::from_value(value).unwrap()
}

fn original() -> OriginalCall {
    serde_json::from_value(json!({
        "id": "b-1",
        "messages": [
            { "id": "m1", "sequence_number": 0, "source": "user_audio", "content": "Um, hello", "timestamp_ms": 1000, "metadata_": { "is_final": true } },
            { "id": "m2", "sequence_number": 1, "source": "system_audio", "content": "Mm", "timestamp_ms": 2000, "metadata_": null },
            { "id": "m3", "sequence_number": 2, "source": "system_audio", "content": "This is Ack", "timestamp_ms": 2500, "metadata_": { "is_final": false } },
            { "id": "m4", "sequence_number": 2, "source": "system_audio", "content": "This is Ackme", "timestamp_ms": 3000, "metadata_": { "is_final": true } },
            { "id": "m5", "sequence_number": 3, "source": "assistant", "content": "not speech" }
        ]
    }))
    .unwrap()
}

#[test]
fn a_ready_recap_keeps_the_original_beside_each_cleaned_line() {
    let ready = answer(json!({
        "recap": {
            "state": "ready",
            "title": "Acme pilot",
            "summary": "They want a pilot.",
            "notes_markdown": "## Next steps",
            "languages": ["en"],
            "best_moments": [{ "insight_id": "i-1", "at_ms": 3000, "title": "Named the buyer", "why": "It moved the deal." }],
            "insights": [{ "insight_id": "i-2", "decision": "drop", "text": "" }],
            "ready_at": "2026-12-10T10:31:00Z"
        },
        "lines": [
            { "sequence_number": 0, "source": "user_audio", "text": "Hello", "timestamp_ms": 1000 },
            { "sequence_number": 2, "source": "system_audio", "text": "This is Acme", "timestamp_ms": 3000 }
        ]
    }));
    let recap = call_recap("b-1", ready.recap.unwrap(), ready.lines, original());

    let lines: Vec<(&str, Option<&str>, Option<i64>)> = recap
        .lines
        .iter()
        .map(|line| (line.original.as_str(), line.cleaned.as_deref(), line.at_ms))
        .collect();
    assert_eq!(
        lines,
        vec![
            ("Um, hello", Some("Hello"), Some(1000)),
            ("Mm", None, Some(2000)),
            ("This is Ackme", Some("This is Acme"), Some(3000)),
        ]
    );
    assert_eq!(recap.lines[0].source, TranscriptSource::You);
    assert_eq!(recap.best_moments[0].title, "Named the buyer");
    assert_eq!(recap.insights[0].decision, "drop");
}

#[test]
fn a_recap_without_lines_never_empties_the_transcript() {
    let ready = answer(json!({ "recap": { "state": "ready", "title": "T" }, "lines": [] }));
    let recap = call_recap("b-1", ready.recap.unwrap(), ready.lines, original());

    assert!(recap.lines.is_empty());
}

#[test]
fn states_are_read_and_an_unknown_one_stops_the_wait() {
    let state = |value: &str| {
        answer(json!({ "recap": { "state": value } }))
            .recap
            .unwrap()
            .state
    };
    assert_eq!(state("pending"), RecapState::Pending);
    assert_eq!(state("ready"), RecapState::Ready);
    assert_eq!(state("failed"), RecapState::Failed);
    assert_eq!(state("archived"), RecapState::Failed);
    assert!(answer(json!({ "recap": null })).recap.is_none());
}
