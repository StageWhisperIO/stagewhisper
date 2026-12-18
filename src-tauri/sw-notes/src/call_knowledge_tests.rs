use super::*;
use crate::accumulate::TranscriptSegment;
use crate::store::SessionRecord;
use crate::TranscriptSource;
use uuid::Uuid;

const SESSION: &str = "0b9f3f7e-8f2a-4d4e-9a51-3f1c0f2b7d10";
const BACKEND_SESSION: &str = "4f1d2c8a-0000-4000-8000-000000000001";

fn temp_store() -> SessionStore {
    let dir = std::env::temp_dir().join(format!(
        "sw_notes_call_knowledge_{}_{}",
        std::process::id(),
        Uuid::new_v4()
    ));
    SessionStore::new(dir, [0x3c; 32]).unwrap()
}

fn finished_call() -> SessionRecord {
    serde_json::from_value(serde_json::json!({
        "session_id": SESSION,
        "relay_session_id": SESSION,
        "backend_session_id": BACKEND_SESSION,
        "started_at": "2026-11-30T10:00:00Z",
        "ended_at": "2026-11-30T10:30:00Z",
        "segments": [],
    }))
    .unwrap()
}

fn deal() -> CallExcerpt {
    CallExcerpt {
        source_id: "hubspot".into(),
        title: "Acme deal".into(),
        text: "Amount: 12384 for 43 seats".into(),
        url: Some("https://example.com/deal".into()),
    }
}

#[test]
fn the_excerpts_found_during_a_call_outlive_it() {
    let store = temp_store();
    store
        .save_call_knowledge(BACKEND_SESSION, &[deal()])
        .unwrap();

    assert_eq!(store.call_knowledge_for(BACKEND_SESSION), vec![deal()]);
}

#[test]
fn the_excerpts_are_encrypted_on_disk() {
    let store = temp_store();
    store
        .save_call_knowledge(BACKEND_SESSION, &[deal()])
        .unwrap();

    let on_disk = std::fs::read(store.call_knowledge_path_for(BACKEND_SESSION).unwrap()).unwrap();
    assert!(!String::from_utf8_lossy(&on_disk).contains("12384"));
}

#[test]
fn a_call_without_lookups_has_no_excerpts() {
    assert!(temp_store().call_knowledge_for(BACKEND_SESSION).is_empty());
}

#[test]
fn deleting_the_session_deletes_its_excerpts() {
    let store = temp_store();
    store.save(&finished_call()).unwrap();
    store
        .save_call_knowledge(BACKEND_SESSION, &[deal()])
        .unwrap();

    store.delete(SESSION).unwrap();

    assert!(store.call_knowledge_for(BACKEND_SESSION).is_empty());
    assert!(!store
        .call_knowledge_path_for(BACKEND_SESSION)
        .unwrap()
        .exists());
}

fn call(session: &str, backend: &str, started_at: &str) -> SessionRecord {
    let mut record = finished_call();
    record.session_id = session.to_string();
    record.relay_session_id = session.to_string();
    record.backend_session_id = Some(backend.to_string());
    record.started_at = started_at.to_string();
    record.ended_at = started_at.to_string();
    record.segments = ["one", "two"]
        .iter()
        .map(|utterance| TranscriptSegment {
            source: TranscriptSource::Others,
            utterance: utterance.to_string(),
            speaker_id: None,
            speaker_label: None,
            seq: None,
            turn: None,
        })
        .collect();
    record
}

fn excerpts_on_disk(store: &SessionStore, backend: &str) -> bool {
    store.call_knowledge_path_for(backend).unwrap().exists()
}

#[test]
fn splitting_a_call_deletes_the_excerpts_neither_half_can_reach() {
    let store = temp_store();
    store
        .save(&call(SESSION, BACKEND_SESSION, "2026-11-30T10:00:00Z"))
        .unwrap();
    store
        .save_call_knowledge(BACKEND_SESSION, &[deal()])
        .unwrap();

    store.split(SESSION, 1).unwrap();

    assert!(!excerpts_on_disk(&store, BACKEND_SESSION));
}

#[test]
fn merging_two_calls_deletes_the_excerpts_the_merged_call_cannot_reach() {
    let store = temp_store();
    let other_session = "7c2e1a90-3b4d-4e5f-8a6b-1c2d3e4f5a6b";
    let other_backend = "4f1d2c8a-0000-4000-8000-000000000002";
    store
        .save(&call(SESSION, BACKEND_SESSION, "2026-11-30T10:00:00Z"))
        .unwrap();
    store
        .save(&call(other_session, other_backend, "2026-11-30T11:00:00Z"))
        .unwrap();
    store
        .save_call_knowledge(BACKEND_SESSION, &[deal()])
        .unwrap();
    store.save_call_knowledge(other_backend, &[deal()]).unwrap();

    store.merge(SESSION, other_session).unwrap();

    assert!(!excerpts_on_disk(&store, BACKEND_SESSION));
    assert!(!excerpts_on_disk(&store, other_backend));
}

#[test]
fn merging_two_parts_of_one_call_keeps_its_excerpts() {
    let store = temp_store();
    let other_session = "7c2e1a90-3b4d-4e5f-8a6b-1c2d3e4f5a6b";
    store
        .save(&call(SESSION, BACKEND_SESSION, "2026-11-30T10:00:00Z"))
        .unwrap();
    store
        .save(&call(
            other_session,
            BACKEND_SESSION,
            "2026-11-30T11:00:00Z",
        ))
        .unwrap();
    store
        .save_call_knowledge(BACKEND_SESSION, &[deal()])
        .unwrap();

    store.merge(SESSION, other_session).unwrap();

    assert_eq!(store.call_knowledge_for(BACKEND_SESSION), vec![deal()]);
}
