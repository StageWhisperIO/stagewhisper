use super::*;

fn temp_store() -> SessionStore {
    let dir = std::env::temp_dir().join(format!(
        "sw_notes_numbered_lines_{}_{}",
        std::process::id(),
        uuid::Uuid::new_v4()
    ));
    SessionStore::new(dir, [0x5a; 32]).unwrap()
}

fn numbered(text: &str, seq: u64) -> TranscriptSegment {
    TranscriptSegment {
        source: TranscriptSource::Others,
        utterance: text.to_string(),
        speaker_id: None,
        speaker_label: None,
        seq: Some(seq),
        turn: Some(seq + 10),
    }
}

fn unnumbered(text: &str) -> TranscriptSegment {
    TranscriptSegment {
        source: TranscriptSource::You,
        utterance: text.to_string(),
        speaker_id: None,
        speaker_label: None,
        seq: None,
        turn: None,
    }
}

fn texts(lines: &[NumberedLine]) -> Vec<&str> {
    lines.iter().map(|line| line.text.as_str()).collect()
}

const PREVIOUS_BUILD_RECORD: &str = concat!(
    r#"{"session_id":"call","backend_session_id":"call","started_at_ms":1000,"#,
    r#""updated_at_ms":2000,"segments":[{"source":"others","utterance":"Hello"},"#,
    r#"{"source":"you","utterance":"Hi","speaker_label":"Dana"}],"insights":[],"#,
    r#""blocks":[],"attendees":[],"calendar_event_id":null,"playbook":null}"#
);

#[test]
fn a_numbered_line_carries_its_seq_and_turn_on_the_segment_itself() {
    let store = temp_store();
    store.live_begin("call", 0).unwrap();
    store
        .live_append_segment("call", TranscriptSource::Others, "Before numbering", 1)
        .unwrap();
    store
        .live_append_numbered_segment(
            "call",
            TranscriptSource::You,
            "  We can ship in May ",
            1,
            Some(4),
            2,
        )
        .unwrap();

    let record = store.live_load("call").unwrap().unwrap();
    assert_eq!(record.segments.len(), 2);
    assert_eq!(record.segments[0].seq, None);
    assert_eq!(record.segments[0].turn, None);
    assert_eq!(record.segments[1].utterance, "We can ship in May");
    assert_eq!(record.segments[1].seq, Some(1));
    assert_eq!(record.segments[1].turn, Some(4));
    assert_eq!(store.live_last_seq("call").unwrap(), 1);
}

#[test]
fn a_blank_line_is_neither_stored_nor_numbered() {
    let store = temp_store();
    store.live_begin("call", 0).unwrap();
    let stored = store
        .live_append_numbered_segment("call", TranscriptSource::Others, "   ", 1, None, 1)
        .unwrap();
    assert!(!stored);
    let record = store.live_load("call").unwrap().unwrap();
    assert!(record.segments.is_empty());
    assert_eq!(store.live_last_seq("call").unwrap(), 0);
}

#[test]
fn only_lines_above_the_last_acknowledged_seq_are_handed_back_in_order() {
    let store = temp_store();
    store.live_begin("call", 0).unwrap();
    for seq in 1..=5u64 {
        store
            .live_append_numbered_segment(
                "call",
                TranscriptSource::Others,
                &format!("line {seq}"),
                seq,
                Some(seq),
                seq,
            )
            .unwrap();
    }

    let unacknowledged = store.live_numbered_lines_after("call", 3).unwrap();

    assert_eq!(
        unacknowledged,
        vec![
            NumberedLine {
                seq: 4,
                source: TranscriptSource::Others,
                text: "line 4".to_string(),
                turn: Some(4)
            },
            NumberedLine {
                seq: 5,
                source: TranscriptSource::Others,
                text: "line 5".to_string(),
                turn: Some(5)
            },
        ]
    );
    assert!(store
        .live_numbered_lines_after("call", 5)
        .unwrap()
        .is_empty());
    assert_eq!(store.live_numbered_lines_after("call", 0).unwrap().len(), 5);
}

#[test]
fn a_ten_minute_outage_worth_of_lines_is_handed_back_whole() {
    let store = temp_store();
    store.live_begin("call", 0).unwrap();
    for seq in 1..=600u64 {
        store
            .live_append_numbered_segment(
                "call",
                TranscriptSource::You,
                &format!("said {seq}"),
                seq,
                None,
                seq,
            )
            .unwrap();
    }

    let replay = store.live_numbered_lines_after("call", 12).unwrap();

    assert_eq!(replay.len(), 588);
    assert_eq!(replay.first().map(|line| line.seq), Some(13));
    assert_eq!(replay.last().map(|line| line.seq), Some(600));
    assert!(replay.windows(2).all(|pair| pair[0].seq + 1 == pair[1].seq));
}

#[test]
fn unnumbered_lines_between_numbered_ones_are_never_replayed() {
    let mut record: LiveSessionRecord =
        serde_json::from_str(r#"{"session_id":"call","started_at_ms":1}"#).unwrap();
    record.segments = vec![
        numbered("first", 1),
        unnumbered("typed locally"),
        numbered("second", 2),
    ];

    assert_eq!(texts(&lines_after(&record, 0)), vec!["first", "second"]);
    assert_eq!(last_seq(&record), 2);
}

#[test]
fn replacing_the_segments_keeps_every_number_with_its_own_line() {
    let store = temp_store();
    store.live_begin("call", 0).unwrap();
    for (seq, text) in [(1, "one"), (2, "two"), (3, "three")] {
        store
            .live_append_numbered_segment(
                "call",
                TranscriptSource::Others,
                text,
                seq,
                Some(seq + 10),
                seq,
            )
            .unwrap();
    }
    let mut rewritten = store.live_load("call").unwrap().unwrap().segments;
    for segment in &mut rewritten {
        segment.speaker_label = Some("Dana".to_string());
    }
    rewritten.insert(0, unnumbered("an earlier line"));
    rewritten.remove(2);

    store.live_replace_segments("call", 0, rewritten, 10).unwrap();

    let replay = store.live_numbered_lines_after("call", 0).unwrap();
    assert_eq!(texts(&replay), vec!["one", "three"]);
    let seqs: Vec<u64> = replay.iter().map(|line| line.seq).collect();
    assert_eq!(seqs, vec![1, 3]);
    assert_eq!(replay[1].turn, Some(13));
    assert_eq!(store.live_last_seq("call").unwrap(), 3);
}

#[test]
fn replacing_the_segments_while_keeping_insight_anchors_keeps_the_numbers() {
    let store = temp_store();
    store.live_begin("call", 0).unwrap();
    let replaced = store
        .live_replace_segments_keeping_anchors(
            "call",
            vec![unnumbered("local"), numbered("seven", 7), numbered("eight", 8)],
            &[],
            10,
        )
        .unwrap();
    assert!(replaced);

    let replay = store.live_numbered_lines_after("call", 7).unwrap();
    assert_eq!(texts(&replay), vec!["eight"]);
    assert_eq!(replay[0].turn, Some(18));
}

#[test]
fn a_live_record_written_by_the_previous_build_still_loads_without_numbering() {
    let record: LiveSessionRecord = serde_json::from_str(PREVIOUS_BUILD_RECORD).unwrap();

    assert_eq!(record.segments.len(), 2);
    assert!(record.segments.iter().all(|segment| segment.seq.is_none()));
    assert!(record.segments.iter().all(|segment| segment.turn.is_none()));
    assert_eq!(last_seq(&record), 0);
    assert!(lines_after(&record, 0).is_empty());
}

#[test]
fn a_record_without_numbering_is_written_byte_for_byte_as_the_previous_build_wrote_it() {
    let record: LiveSessionRecord = serde_json::from_str(PREVIOUS_BUILD_RECORD).unwrap();

    let written = serde_json::to_string(&record).unwrap();

    assert_eq!(written, PREVIOUS_BUILD_RECORD);
}

#[test]
fn a_record_carrying_the_unreleased_side_list_still_loads() {
    let with_side_list = r#"{
        "session_id": "call",
        "started_at_ms": 1,
        "segments": [{"source": "others", "utterance": "Hello"}],
        "segment_seqs": [{"segment": 0, "seq": 1, "turn": 2}]
    }"#;

    let record: LiveSessionRecord = serde_json::from_str(with_side_list).unwrap();

    assert_eq!(record.segments.len(), 1);
    let written = serde_json::to_string(&record).unwrap();
    assert!(!written.contains("segment_seqs"));
}

#[test]
fn a_numbered_record_still_reads_for_an_older_reader() {
    #[derive(serde::Deserialize)]
    struct PreviousBuildSegment {
        source: TranscriptSource,
        utterance: String,
        #[serde(default)]
        speaker_label: Option<String>,
    }
    #[derive(serde::Deserialize)]
    struct PreviousBuildRecord {
        session_id: String,
        segments: Vec<PreviousBuildSegment>,
    }
    let store = temp_store();
    store.live_begin("call", 0).unwrap();
    store
        .live_append_numbered_segment("call", TranscriptSource::Others, "Numbered", 1, Some(1), 1)
        .unwrap();
    let record = store.live_load("call").unwrap().unwrap();
    let written = serde_json::to_string(&record).unwrap();
    assert!(written.contains(r#""seq":1"#));

    let older: PreviousBuildRecord = serde_json::from_str(&written).unwrap();

    assert_eq!(older.session_id, "call");
    assert_eq!(older.segments.len(), 1);
    assert_eq!(older.segments[0].source, TranscriptSource::Others);
    assert_eq!(older.segments[0].utterance, "Numbered");
    assert_eq!(older.segments[0].speaker_label, None);
}
