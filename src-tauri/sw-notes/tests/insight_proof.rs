use serde_json::json;
use sw_notes::{InsightNote, InsightProof, NewInsight, SessionStore};

fn temp_store(tag: &str) -> SessionStore {
    let dir = std::env::temp_dir().join(format!("sw_notes_proof_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    SessionStore::new(dir, [0x42; 32]).unwrap()
}

fn seats() -> InsightProof {
    InsightProof::from_wire(
        Some("source"),
        Some(&json!({"text": "43 seats", "label": "HubSpot"})),
    )
    .unwrap()
}

#[test]
fn a_live_insight_keeps_its_proof() {
    let store = temp_store("live");
    store.live_begin("sess-proof", 1_000).unwrap();

    store
        .live_append_new_insight(
            "sess-proof",
            NewInsight {
                severity: "orange".to_string(),
                message: "They have 43 seats".to_string(),
                proof: Some(seats()),
                ..NewInsight::default()
            },
            9_000,
        )
        .unwrap();

    let live = store.live_load("sess-proof").unwrap().unwrap();
    assert_eq!(live.insights[0].proof, Some(seats()));
}

#[test]
fn an_insight_written_by_an_older_build_reads_without_a_proof() {
    let note: InsightNote = serde_json::from_value(json!({
        "offset_ms": 4_000,
        "severity": "green",
        "message": "Ask about the timeline",
        "segment_index": 2
    }))
    .unwrap();

    assert_eq!(note.proof, None);
}

#[test]
fn an_insight_without_a_proof_is_written_as_older_builds_wrote_it() {
    let note = InsightNote {
        offset_ms: 4_000,
        severity: "green".to_string(),
        message: "Ask about the timeline".to_string(),
        ..InsightNote::default()
    };

    assert!(serde_json::to_value(&note).unwrap().get("proof").is_none());
}

#[test]
fn a_malformed_proof_on_disk_reads_as_none_and_keeps_the_insight() {
    let note: InsightNote = serde_json::from_value(json!({
        "offset_ms": 4_000,
        "severity": "green",
        "message": "Ask about the timeline",
        "proof": "43 seats"
    }))
    .unwrap();

    assert_eq!(note.proof, None);
    assert_eq!(note.message, "Ask about the timeline");
}

#[test]
fn a_proof_round_trips_through_the_saved_shape() {
    let note = InsightNote {
        offset_ms: 4_000,
        severity: "green".to_string(),
        message: "They have 43 seats".to_string(),
        proof: Some(seats()),
        ..InsightNote::default()
    };

    let saved = serde_json::to_value(&note).unwrap();

    assert_eq!(
        saved["proof"],
        json!({"basis": "source", "text": "43 seats", "label": "HubSpot"})
    );
    assert_eq!(serde_json::from_value::<InsightNote>(saved).unwrap(), note);
}
