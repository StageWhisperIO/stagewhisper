use super::*;
use crate::accumulate::TranscriptSegment;
use uuid::Uuid;

const SESSION: &str = "0b9f3f7e-8f2a-4d4e-9a51-3f1c0f2b7d10";

fn temp_store() -> SessionStore {
    let dir = std::env::temp_dir().join(format!(
        "sw_notes_cleaned_transcript_{}_{}",
        std::process::id(),
        Uuid::new_v4()
    ));
    SessionStore::new(dir, [0x3c; 32]).unwrap()
}

fn record_written_by_an_older_build() -> SessionRecord {
    serde_json::from_value(serde_json::json!({
        "session_id": SESSION,
        "relay_session_id": SESSION,
        "backend_session_id": "4f1d2c8a-0000-4000-8000-000000000001",
        "started_at": "2026-11-20T10:00:00Z",
        "ended_at": "2026-11-20T10:30:00Z",
        "segments": [
            { "source": "you", "utterance": "Hi, thanks for joining." },
            { "source": "others", "utterance": "Mm-hmm." },
            { "source": "others", "utterance": "So, um, what does it cost?", "speaker_id": "spk-1", "speaker_label": "Ana" }
        ],
        "insights": [{ "offset_ms": 1000, "severity": "info", "message": "Ask about budget", "segment_index": 1 }],
        "chat": []
    }))
    .unwrap()
}

fn cleaned() -> Vec<CleanedSegment> {
    vec![
        CleanedSegment {
            segment_index: 0,
            utterance: "Hi, thanks for joining.".to_string(),
        },
        CleanedSegment {
            segment_index: 2,
            utterance: "So, what does it cost?".to_string(),
        },
    ]
}

fn stored_with_cleanup(store: &SessionStore) -> SessionRecord {
    let record = record_written_by_an_older_build();
    store.save(&record).unwrap();
    let fingerprint = transcript_fingerprint(&record.segments);
    assert!(store
        .save_cleaned_segments(SESSION, &fingerprint, cleaned())
        .unwrap());
    record
}

fn cleaned_file_exists(store: &SessionStore, session_id: &str) -> bool {
    store.dir().join(format!("{session_id}.swclean")).exists()
}

#[test]
fn a_cleaned_transcript_is_read_back_beside_the_record_it_was_made_from() {
    let store = temp_store();
    stored_with_cleanup(&store);

    let record = store.load(SESSION).unwrap().unwrap();

    assert_eq!(
        store.cleaned_segments_for(&record).unwrap(),
        Some(cleaned())
    );
}

#[test]
fn the_record_an_older_build_reads_is_byte_for_byte_what_it_was_before_cleanup() {
    let store = temp_store();
    let record = record_written_by_an_older_build();
    store.save(&record).unwrap();
    let before = std::fs::read(store.path_for(SESSION).unwrap()).unwrap();
    let before_plain = decrypt_bytes(&[0x3c; 32], &before).unwrap();

    let fingerprint = transcript_fingerprint(&record.segments);
    store
        .save_cleaned_segments(SESSION, &fingerprint, cleaned())
        .unwrap();

    let after = std::fs::read(store.path_for(SESSION).unwrap()).unwrap();
    assert_eq!(decrypt_bytes(&[0x3c; 32], &after).unwrap(), before_plain);
    let reread: serde_json::Value = serde_json::from_slice(&before_plain).unwrap();
    assert!(reread.get("cleaned_segments").is_none());
}

#[test]
fn a_record_without_a_cleanup_reads_as_raw_only() {
    let store = temp_store();
    let record = record_written_by_an_older_build();
    store.save(&record).unwrap();

    assert_eq!(store.cleaned_segments_for(&record).unwrap(), None);
}

#[test]
fn a_cleanup_saved_by_a_newer_build_with_extra_fields_still_reads() {
    let store = temp_store();
    let record = record_written_by_an_older_build();
    store.save(&record).unwrap();
    let file = serde_json::json!({
        "source_fingerprint": transcript_fingerprint(&record.segments),
        "segments": [{ "segment_index": 2, "utterance": "What does it cost?", "confidence": 0.9 }],
        "model": "future",
    });
    let encrypted = encrypt_bytes(&[0x3c; 32], &serde_json::to_vec(&file).unwrap()).unwrap();
    std::fs::write(store.dir().join(format!("{SESSION}.swclean")), encrypted).unwrap();

    let segments = store.cleaned_segments_for(&record).unwrap().unwrap();

    assert_eq!(segments[0].utterance, "What does it cost?");
}

#[test]
fn a_cleanup_an_older_build_kept_still_shows_until_the_shared_one_replaces_it() {
    let store = temp_store();
    let record = record_written_by_an_older_build();
    store.save(&record).unwrap();
    let fingerprint = transcript_fingerprint(&record.segments);
    let file = serde_json::json!({
        "source_fingerprint": fingerprint,
        "segments": [{ "segment_index": 2, "utterance": "What does it cost?" }],
    });
    let encrypted = encrypt_bytes(&[0x3c; 32], &serde_json::to_vec(&file).unwrap()).unwrap();
    std::fs::write(store.dir().join(format!("{SESSION}.swclean")), encrypted).unwrap();

    assert!(store.cleaned_segments_for(&record).unwrap().is_some());
    assert!(!store.holds_shared_cleanup(&record).unwrap());

    assert!(store
        .save_cleaned_segments(SESSION, &fingerprint, cleaned())
        .unwrap());

    assert!(store.holds_shared_cleanup(&record).unwrap());
    assert_eq!(
        store.cleaned_segments_for(&record).unwrap(),
        Some(cleaned())
    );
}

#[test]
fn editing_the_transcript_drops_its_cleanup() {
    let store = temp_store();
    let record = stored_with_cleanup(&store);
    let edited: Vec<TranscriptSegment> = record.segments[..1].to_vec();

    store.replace_segments(SESSION, edited).unwrap();

    let reloaded = store.load(SESSION).unwrap().unwrap();
    assert_eq!(store.cleaned_segments_for(&reloaded).unwrap(), None);
    assert!(!cleaned_file_exists(&store, SESSION));
}

#[test]
fn a_transcript_rewritten_elsewhere_no_longer_shows_the_stale_cleanup() {
    let store = temp_store();
    let mut record = stored_with_cleanup(&store);
    record.segments[2].utterance = "Something else entirely.".to_string();
    store.save(&record).unwrap();

    assert_eq!(store.cleaned_segments_for(&record).unwrap(), None);
}

#[test]
fn renaming_a_speaker_keeps_the_cleanup() {
    let store = temp_store();
    let mut record = stored_with_cleanup(&store);
    record.segments[2].speaker_label = Some("Ana Kowalska".to_string());
    store.save(&record).unwrap();

    assert_eq!(
        store.cleaned_segments_for(&record).unwrap(),
        Some(cleaned())
    );
}

#[test]
fn a_cleanup_of_a_transcript_that_changed_meanwhile_is_not_saved() {
    let store = temp_store();
    let record = record_written_by_an_older_build();
    store.save(&record).unwrap();
    let stale = transcript_fingerprint(&record.segments[..2]);

    assert!(!store
        .save_cleaned_segments(SESSION, &stale, cleaned())
        .unwrap());
    assert!(!cleaned_file_exists(&store, SESSION));
}

#[test]
fn a_cleanup_pointing_past_the_transcript_or_out_of_order_is_not_saved() {
    let store = temp_store();
    let record = record_written_by_an_older_build();
    store.save(&record).unwrap();
    let fingerprint = transcript_fingerprint(&record.segments);
    let past_the_end = vec![CleanedSegment {
        segment_index: 3,
        utterance: "invented".to_string(),
    }];
    let mut out_of_order = cleaned();
    out_of_order.reverse();

    assert!(!store
        .save_cleaned_segments(SESSION, &fingerprint, past_the_end)
        .unwrap());
    assert!(!store
        .save_cleaned_segments(SESSION, &fingerprint, out_of_order)
        .unwrap());
}

#[test]
fn a_cleanup_for_a_missing_session_is_not_saved() {
    let store = temp_store();

    assert!(!store
        .save_cleaned_segments(SESSION, "0000000000000000", cleaned())
        .unwrap());
}

#[test]
fn deleting_a_session_deletes_its_cleanup() {
    let store = temp_store();
    stored_with_cleanup(&store);

    store.delete(SESSION).unwrap();

    assert!(!cleaned_file_exists(&store, SESSION));
}

#[test]
fn splitting_a_session_leaves_no_cleanup_behind() {
    let store = temp_store();
    stored_with_cleanup(&store);

    let (first, second) = store.split(SESSION, 1).unwrap();

    assert!(!cleaned_file_exists(&store, SESSION));
    assert!(!cleaned_file_exists(&store, &first));
    assert!(!cleaned_file_exists(&store, &second));
}

#[test]
fn the_library_list_ignores_cleanup_files() {
    let store = temp_store();
    stored_with_cleanup(&store);

    let sessions = store.list().unwrap();

    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].session_id, SESSION);
}

#[test]
fn the_fingerprint_follows_text_and_side_but_not_speaker_labels() {
    let record = record_written_by_an_older_build();
    let mut relabelled = record.segments.clone();
    relabelled[2].speaker_label = None;
    let mut reworded = record.segments.clone();
    reworded[0].utterance.push('!');
    let mut moved = record.segments.clone();
    moved[1].source = crate::accumulate::TranscriptSource::You;

    let original = transcript_fingerprint(&record.segments);

    assert_eq!(transcript_fingerprint(&relabelled), original);
    assert_ne!(transcript_fingerprint(&reworded), original);
    assert_ne!(transcript_fingerprint(&moved), original);
    assert_ne!(transcript_fingerprint(&record.segments[..2]), original);
}
