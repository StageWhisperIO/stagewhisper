use super::*;
use crate::accumulate::TranscriptSource;

fn temp_store() -> SessionStore {
    let dir = std::env::temp_dir().join(format!(
        "sw_notes_insight_anchors_{}_{}",
        std::process::id(),
        uuid::Uuid::new_v4()
    ));
    SessionStore::new(dir, [0x3c; 32]).unwrap()
}

fn segment(text: &str) -> TranscriptSegment {
    TranscriptSegment {
        source: TranscriptSource::Others,
        utterance: text.to_string(),
        speaker_id: None,
        speaker_label: None,
        seq: None,
        turn: None,
    }
}

fn insight_at(store: &SessionStore, message: &str, segment_index: Option<usize>) {
    let insight = NewInsight {
        message: message.to_string(),
        severity: "amber".to_string(),
        segment_index,
        ..NewInsight::default()
    };
    store.live_append_new_insight("call", insight, 10).unwrap();
}

#[test]
fn an_earlier_line_shifts_insights_onto_the_lines_they_were_about() {
    let store = temp_store();
    store.live_begin("call", 0).unwrap();
    store
        .live_append_segment("call", TranscriptSource::Others, "What does it cost?", 1)
        .unwrap();
    store
        .live_append_segment("call", TranscriptSource::Others, "Too expensive", 2)
        .unwrap();
    insight_at(&store, "Anchor on value", Some(1));
    insight_at(&store, "Unanchored", None);

    let replaced = store
        .live_replace_segments_keeping_anchors(
            "call",
            vec![
                segment("Hello?"),
                segment("What does it cost?"),
                segment("Too expensive"),
            ],
            &[1, 2],
            20,
        )
        .unwrap();

    assert!(replaced);
    let live = store.live_load("call").unwrap().unwrap();
    assert_eq!(live.segments.len(), 3);
    assert_eq!(live.insights[0].segment_index, Some(2));
    assert_eq!(live.insights[1].segment_index, None);
}

#[test]
fn an_anchor_past_the_old_transcript_lands_on_the_last_line() {
    let store = temp_store();
    store.live_begin("call", 0).unwrap();
    insight_at(&store, "Late insight", Some(5));

    store
        .live_replace_segments_keeping_anchors("call", vec![segment("Only line")], &[], 20)
        .unwrap();

    let live = store.live_load("call").unwrap().unwrap();
    assert_eq!(live.insights[0].segment_index, Some(0));
}
