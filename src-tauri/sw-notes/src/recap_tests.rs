use std::sync::{Arc, Mutex};

use super::*;
use uuid::Uuid;

const SESSION: &str = "0b9f3f7e-8f2a-4d4e-9a51-3f1c0f2b7d10";
const BACKEND_SESSION: &str = "4f1d2c8a-0000-4000-8000-000000000001";

fn temp_store() -> SessionStore {
    let dir = std::env::temp_dir().join(format!(
        "sw_notes_recap_{}_{}",
        std::process::id(),
        Uuid::new_v4()
    ));
    SessionStore::new(dir, [0x3c; 32]).unwrap()
}

fn record_written_by_an_older_build() -> SessionRecord {
    serde_json::from_value(serde_json::json!({
        "session_id": SESSION,
        "relay_session_id": SESSION,
        "backend_session_id": BACKEND_SESSION,
        "started_at": "2026-12-10T10:00:00Z",
        "ended_at": "2026-12-10T10:30:00Z",
        "segments": [
            { "source": "you", "utterance": "Yes." },
            { "source": "others", "utterance": "Um, this is Ackme." },
            { "source": "others", "utterance": "Mm-hmm." },
            { "source": "you", "utterance": "Yes." }
        ],
        "chat": []
    }))
    .unwrap()
}

fn line(source: TranscriptSource, original: &str, cleaned: Option<&str>, at_ms: i64) -> RecapLine {
    RecapLine {
        source,
        original: original.to_string(),
        cleaned: cleaned.map(str::to_string),
        at_ms: Some(at_ms),
    }
}

fn recap() -> CallRecap {
    use TranscriptSource::{Others, You};
    CallRecap {
        backend_session_id: BACKEND_SESSION.to_string(),
        title: Some("Acme pilot".to_string()),
        summary: Some("They want a pilot.".to_string()),
        lines: vec![
            line(You, "Yes.", Some("Yes."), 1_000),
            line(Others, "Um, this is Ackme.", Some("This is Acme."), 2_000),
            line(Others, "Mm-hmm.", None, 3_000),
            line(You, "Yes.", Some("Yes, agreed."), 4_000),
        ],
        ..CallRecap::default()
    }
}

fn stored_with_recap(store: &SessionStore) -> SessionRecord {
    let record = record_written_by_an_older_build();
    store.save(&record).unwrap();
    assert!(store.save_recap(SESSION, &recap()).unwrap());
    record
}

fn recap_file_exists(store: &SessionStore) -> bool {
    store.dir().join(format!("{SESSION}.{RECAP_EXT}")).exists()
}

fn shown(recap: &CallRecap, record: &SessionRecord) -> Vec<(usize, String)> {
    recap
        .cleaned_segments(&record.segments)
        .into_iter()
        .map(|segment| (segment.segment_index, segment.utterance))
        .collect()
}

#[test]
fn a_call_without_a_recap_loads_as_before() {
    let store = temp_store();
    let record = record_written_by_an_older_build();
    store.save(&record).unwrap();

    assert_eq!(store.recap_for(&record).unwrap(), None);
    assert!(store.refined(&record).is_none());
    assert_eq!(store.list().unwrap()[0].recap_title, None);
}

#[test]
fn a_recap_is_kept_beside_the_call_and_the_call_file_stays_untouched() {
    let store = temp_store();
    let record = record_written_by_an_older_build();
    store.save(&record).unwrap();
    let files_before: Vec<(PathBuf, Vec<u8>)> = std::fs::read_dir(store.dir())
        .unwrap()
        .flatten()
        .map(|entry| (entry.path(), std::fs::read(entry.path()).unwrap()))
        .collect();

    assert!(store.save_recap(SESSION, &recap()).unwrap());

    assert!(!files_before.is_empty());
    for (path, bytes) in files_before {
        assert_eq!(std::fs::read(path).unwrap(), bytes);
    }
    assert_eq!(store.recap_for(&record).unwrap(), Some(recap()));
}

#[test]
fn the_recap_file_is_encrypted() {
    let store = temp_store();
    stored_with_recap(&store);
    let bytes = std::fs::read(store.dir().join(format!("{SESSION}.{RECAP_EXT}"))).unwrap();

    assert!(!String::from_utf8_lossy(&bytes).contains("Acme"));
}

#[test]
fn a_recap_file_with_fields_this_build_does_not_know_still_reads() {
    let parsed: CallRecap = serde_json::from_value(serde_json::json!({
        "backend_session_id": BACKEND_SESSION,
        "title": "Acme pilot",
        "added_later": { "anything": true }
    }))
    .unwrap();

    assert_eq!(parsed.recap_title(), Some("Acme pilot"));
    assert!(parsed.lines.is_empty());
}

#[test]
fn cleaned_lines_land_on_the_segments_they_came_from_and_dropped_ones_disappear() {
    let record = record_written_by_an_older_build();

    assert_eq!(
        shown(&recap(), &record),
        vec![
            (0, "Yes.".to_string()),
            (1, "This is Acme.".to_string()),
            (3, "Yes, agreed.".to_string()),
        ]
    );
    assert_eq!(
        recap().segment_times_ms(&record.segments),
        vec![Some(1_000), Some(2_000), Some(3_000), Some(4_000)]
    );
}

#[test]
fn a_line_the_user_corrected_keeps_the_users_words() {
    let mut record = record_written_by_an_older_build();
    record.segments[1].utterance = "This is ACME Sp. z o.o.".to_string();

    assert_eq!(
        shown(&recap(), &record)[1],
        (1, "This is ACME Sp. z o.o.".to_string())
    );
}

#[test]
fn the_refined_record_keeps_every_segment_in_its_place() {
    let store = temp_store();
    stored_with_recap(&store);

    let refined = store.load_refined(SESSION).unwrap().unwrap();

    assert_eq!(refined.segments.len(), 4);
    assert_eq!(refined.segments[1].utterance, "This is Acme.");
    assert_eq!(refined.segments[2].utterance, "Mm-hmm.");
    assert_eq!(refined.title.as_deref(), Some("Acme pilot"));
}

#[test]
fn a_title_the_user_typed_wins_over_the_recap() {
    let mut record = record_written_by_an_older_build();
    record.title = Some("My own name".to_string());
    record.title_is_auto = false;
    assert_eq!(recap().title_for(&record), None);

    record.title_is_auto = true;
    assert_eq!(recap().title_for(&record).as_deref(), Some("Acme pilot"));
}

#[test]
fn the_list_carries_the_recap_title_as_soon_as_the_recap_is_stored() {
    let store = temp_store();
    let record = record_written_by_an_older_build();
    store.save(&record).unwrap();
    assert_eq!(store.list().unwrap()[0].recap_title, None);
    std::thread::sleep(std::time::Duration::from_millis(20));

    store.save_recap(SESSION, &recap()).unwrap();

    let listed = store.list().unwrap();
    assert_eq!(listed[0].recap_title.as_deref(), Some("Acme pilot"));
    assert_eq!(listed[0].title, None);
}

#[test]
fn storing_a_recap_tells_the_library_index_the_call_changed() {
    let store = temp_store();
    let record = record_written_by_an_older_build();
    store.save(&record).unwrap();
    let before = store.session_file_stat(SESSION).unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = seen.clone();
    store.set_change_observer(Some(Arc::new(move |change| {
        sink.lock().unwrap().push(change);
    })));
    std::thread::sleep(std::time::Duration::from_millis(20));

    store.save_recap(SESSION, &recap()).unwrap();

    assert_eq!(
        *seen.lock().unwrap(),
        vec![SessionChange::Saved(SESSION.to_string())]
    );
    let after = store.session_file_stat(SESSION).unwrap();
    assert!(after.modified_ms > before.modified_ms);
    assert_eq!(store.session_file_stats(), vec![after]);
}

#[test]
fn a_recap_of_another_call_is_neither_stored_nor_read() {
    let store = temp_store();
    let mut record = stored_with_recap(&store);
    let other = CallRecap {
        backend_session_id: "someone-else".to_string(),
        ..recap()
    };
    assert!(!store.save_recap(SESSION, &other).unwrap());

    record.backend_session_id = None;
    assert_eq!(store.recap_for(&record).unwrap(), None);
}

#[test]
fn deleting_a_call_deletes_its_recap() {
    let store = temp_store();
    stored_with_recap(&store);
    assert!(recap_file_exists(&store));

    store.delete(SESSION).unwrap();

    assert!(!recap_file_exists(&store));
}

#[test]
fn a_recap_never_arrives_for_a_deleted_call() {
    let store = temp_store();
    stored_with_recap(&store);
    store.delete(SESSION).unwrap();

    assert!(!store.save_recap(SESSION, &recap()).unwrap());
    assert!(!recap_file_exists(&store));
}

#[test]
fn hiding_recaps_brings_the_original_back_and_tells_the_library_index() {
    let store = temp_store();
    let record = stored_with_recap(&store);
    let shown = store.session_file_stat(SESSION).unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = seen.clone();
    store.set_change_observer(Some(Arc::new(move |change| {
        sink.lock().unwrap().push(change);
    })));

    store.show_recaps(true);
    assert!(seen.lock().unwrap().is_empty());
    store.show_recaps(false);

    assert_eq!(
        *seen.lock().unwrap(),
        vec![SessionChange::Saved(SESSION.to_string())]
    );
    assert_eq!(
        store.load_refined(SESSION).unwrap().unwrap().title,
        record.title
    );
    assert_ne!(store.session_file_stat(SESSION).unwrap(), shown);
    assert!(store.recap_for(&record).unwrap().is_some());

    store.show_recaps(true);
    assert_eq!(store.session_file_stat(SESSION).unwrap(), shown);
}
