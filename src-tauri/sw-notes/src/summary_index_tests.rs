use std::sync::atomic::Ordering;

use crate::accumulate::{TranscriptSegment, TranscriptSource};
use crate::insight_feedback::{FeedbackSurface, InsightFeedback, InsightProducer};
use crate::store::{InsightNote, SessionRecord, SessionStore, SessionSummary};
use crate::summary_index::INDEX_FILE;
use crate::InsightVerdict;

fn record(session_id: &str, ended_at: &str) -> SessionRecord {
    SessionRecord {
        session_id: session_id.to_string(),
        relay_session_id: session_id.to_string(),
        backend_session_id: None,
        started_at: "2026-05-25T10:00:00Z".to_string(),
        ended_at: ended_at.to_string(),
        title: None,
        title_is_auto: false,
        segments: vec![TranscriptSegment {
            source: TranscriptSource::You,
            utterance: "hello world".to_string(),
            speaker_id: None,
            speaker_label: None,
            seq: None,
            turn: None,
        }],
        insights: vec![],
        blocks: vec![],
        notes_markdown: None,
        notes_status: Some("pending".to_string()),
        notes_error: None,
        notes_root_message_id: None,
        notes_pending_root_message_id: None,
        chat: vec![],
        attendees: vec![],
        calendar_event_id: None,
        playbook: None,
        outcome: None,
    }
}

fn store(tag: &str) -> SessionStore {
    let dir = std::env::temp_dir().join(format!("sw_notes_index_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    SessionStore::new(dir, [0x42; 32]).unwrap()
}

fn decrypted(store: &SessionStore) -> usize {
    store.decrypted_session_files.load(Ordering::SeqCst)
}

fn full_scan(store: &SessionStore) -> Vec<SessionSummary> {
    let mut summaries: Vec<SessionSummary> = store
        .session_file_stats()
        .into_iter()
        .filter_map(|stat| store.load(&stat.session_id).ok().flatten())
        .map(|record| SessionSummary {
            session_id: record.session_id,
            title: record.title,
            ended_at: record.ended_at,
            has_notes: record.notes_markdown.is_some(),
            notes_status: record.notes_status,
            outcome: record.outcome,
            recap_title: None,
        })
        .collect();
    summaries.sort_by(|a, b| b.ended_at.cmp(&a.ended_at));
    summaries
}

fn ids(summaries: &[SessionSummary]) -> Vec<String> {
    summaries.iter().map(|s| s.session_id.clone()).collect()
}

#[test]
fn a_second_list_decrypts_no_unchanged_session_file() {
    let store = store("second");
    store.save(&record("a", "2026-05-20T10:00:00Z")).unwrap();
    store.save(&record("b", "2026-05-21T10:00:00Z")).unwrap();
    store.list().unwrap();
    assert_eq!(decrypted(&store), 2);

    store.list().unwrap();

    assert_eq!(decrypted(&store), 2);
    let _ = std::fs::remove_dir_all(store.dir());
}

#[test]
fn a_session_rewritten_by_an_older_build_is_picked_up() {
    let store = store("older");
    store.save(&record("a", "2026-05-20T10:00:00Z")).unwrap();
    store.list().unwrap();
    let mut changed = record("a", "2026-05-20T10:00:00Z");
    changed.title = Some("Renamed by an older build with a longer title".to_string());
    let index_bytes = std::fs::read(store.dir().join(INDEX_FILE)).unwrap();
    store.save(&changed).unwrap();
    std::fs::write(store.dir().join(INDEX_FILE), index_bytes).unwrap();

    let list = store.list().unwrap();

    assert_eq!(
        list[0].title.as_deref(),
        Some("Renamed by an older build with a longer title")
    );
    let _ = std::fs::remove_dir_all(store.dir());
}

#[test]
fn a_new_session_file_appears_and_only_it_is_decrypted() {
    let store = store("new");
    store.save(&record("a", "2026-05-20T10:00:00Z")).unwrap();
    store.list().unwrap();
    store.save(&record("b", "2026-05-21T10:00:00Z")).unwrap();

    let list = store.list().unwrap();

    assert_eq!(ids(&list), vec!["b", "a"]);
    assert_eq!(decrypted(&store), 2);
    let _ = std::fs::remove_dir_all(store.dir());
}

#[test]
fn a_deleted_session_file_disappears_from_the_list_and_the_index() {
    let store = store("deleted");
    store.save(&record("a", "2026-05-20T10:00:00Z")).unwrap();
    store.save(&record("b", "2026-05-21T10:00:00Z")).unwrap();
    store.list().unwrap();
    store.delete("a").unwrap();

    assert_eq!(ids(&store.list().unwrap()), vec!["b"]);
    let before = decrypted(&store);
    assert_eq!(ids(&store.list().unwrap()), vec!["b"]);
    assert_eq!(decrypted(&store), before);
    let _ = std::fs::remove_dir_all(store.dir());
}

#[test]
fn a_corrupt_index_is_rebuilt_without_error() {
    let store = store("corrupt");
    store.save(&record("a", "2026-05-20T10:00:00Z")).unwrap();
    store.list().unwrap();
    std::fs::write(store.dir().join(INDEX_FILE), b"not an index").unwrap();

    let list = store.list().unwrap();

    assert_eq!(ids(&list), vec!["a"]);
    assert_eq!(decrypted(&store), 2);
    store.list().unwrap();
    assert_eq!(decrypted(&store), 2);
    let _ = std::fs::remove_dir_all(store.dir());
}

#[test]
fn an_index_with_an_unknown_version_is_rebuilt() {
    let store = store("version");
    store.save(&record("a", "2026-05-20T10:00:00Z")).unwrap();
    store.list().unwrap();
    let future = serde_json::to_vec(&serde_json::json!({"version": 99, "entries": []})).unwrap();
    let encrypted = sw_crypto::encrypt_bytes(&[0x42; 32], &future).unwrap();
    std::fs::write(store.dir().join(INDEX_FILE), encrypted).unwrap();

    let list = store.list().unwrap();

    assert_eq!(ids(&list), vec!["a"]);
    let _ = std::fs::remove_dir_all(store.dir());
}

#[test]
fn an_index_encrypted_with_another_key_is_rebuilt() {
    let store = store("wrongkey");
    store.save(&record("a", "2026-05-20T10:00:00Z")).unwrap();
    let foreign = serde_json::to_vec(&serde_json::json!({"version": 1, "entries": []})).unwrap();
    let encrypted = sw_crypto::encrypt_bytes(&[0x01; 32], &foreign).unwrap();
    std::fs::write(store.dir().join(INDEX_FILE), encrypted).unwrap();

    assert_eq!(ids(&store.list().unwrap()), vec!["a"]);
    let _ = std::fs::remove_dir_all(store.dir());
}

#[test]
fn the_index_file_is_not_mistaken_for_a_session_file() {
    let store = store("ext");
    store.save(&record("a", "2026-05-20T10:00:00Z")).unwrap();
    store.list().unwrap();

    assert!(store.dir().join(INDEX_FILE).exists());
    assert_eq!(store.session_file_stats().len(), 1);
    let _ = std::fs::remove_dir_all(store.dir());
}

#[test]
fn the_indexed_list_equals_the_full_scan_output() {
    let store = store("equal");
    let mut notes = record("c", "2026-05-22T10:00:00Z");
    notes.notes_markdown = Some("# Notes".to_string());
    notes.notes_status = Some("completed".to_string());
    notes.title = Some("Titled".to_string());
    store.save(&record("a", "2026-05-20T10:00:00Z")).unwrap();
    store.save(&record("b", "2026-05-21T10:00:00Z")).unwrap();
    store.save(&notes).unwrap();
    std::fs::write(store.dir().join("broken.swsession"), b"garbage").unwrap();

    let first = store.list().unwrap();
    let second = store.list().unwrap();

    let expected = serde_json::to_value(full_scan(&store)).unwrap();
    assert_eq!(serde_json::to_value(&first).unwrap(), expected);
    assert_eq!(serde_json::to_value(&second).unwrap(), expected);
    let _ = std::fs::remove_dir_all(store.dir());
}

fn with_unpublished_signals_verdict(session_id: &str, backend: Option<&str>) -> SessionRecord {
    let mut rated = record(session_id, "2026-05-20T10:00:00Z");
    rated.backend_session_id = backend.map(str::to_string);
    rated.insights = vec![InsightNote {
        message: "Ask what waiting costs".to_string(),
        id: Some("sig".to_string()),
        producer: Some(InsightProducer::Signals),
        feedback: Some(InsightFeedback {
            verdict: InsightVerdict::Helpful,
            rated_at: "2026-05-20T10:01:00Z".to_string(),
            surface: FeedbackSurface::Live,
            reason: None,
            asked_in_recap: false,
            publish_pending: true,
        }),
        ..InsightNote::default()
    }];
    rated
}

#[test]
fn only_sessions_with_a_publishable_verdict_are_flagged_and_the_flag_is_cached() {
    let store = store("feedback_flag");
    store
        .save(&with_unpublished_signals_verdict(
            "pending",
            Some("backend-1"),
        ))
        .unwrap();
    store
        .save(&with_unpublished_signals_verdict("never-captured", None))
        .unwrap();
    store
        .save(&record("plain", "2026-05-21T10:00:00Z"))
        .unwrap();

    assert_eq!(
        store.sessions_with_unpublished_insight_feedback(),
        vec!["pending"]
    );
    let decrypted_once = decrypted(&store);
    assert_eq!(
        store.sessions_with_unpublished_insight_feedback(),
        vec!["pending"]
    );
    assert_eq!(decrypted(&store), decrypted_once);
    let _ = std::fs::remove_dir_all(store.dir());
}

#[test]
fn an_index_written_before_the_feedback_flag_existed_is_rebuilt() {
    let store = store("feedback_upgrade");
    store
        .save(&with_unpublished_signals_verdict(
            "pending",
            Some("backend-1"),
        ))
        .unwrap();
    let stat = store.session_file_stats().remove(0);
    let older_index = serde_json::json!({
        "version": 1,
        "entries": [{
            "file_id": stat.session_id,
            "len": stat.len,
            "modified_ms": stat.modified_ms,
            "summary": {"session_id": "pending", "ended_at": "2026-05-20T10:00:00Z", "has_notes": false}
        }]
    });
    let encrypted =
        sw_crypto::encrypt_bytes(&[0x42; 32], &serde_json::to_vec(&older_index).unwrap()).unwrap();
    std::fs::write(store.dir().join(INDEX_FILE), encrypted).unwrap();

    assert_eq!(
        store.sessions_with_unpublished_insight_feedback(),
        vec!["pending"]
    );
    let _ = std::fs::remove_dir_all(store.dir());
}
