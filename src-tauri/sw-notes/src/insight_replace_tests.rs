use super::*;

const SESSION: &str = "0b9f3f7e-8f2a-4d4e-9a51-3f1c0f2b7d10";

fn temp_store() -> SessionStore {
    let dir = std::env::temp_dir().join(format!(
        "sw_notes_insight_replace_{}_{}",
        std::process::id(),
        uuid::Uuid::new_v4()
    ));
    let store = SessionStore::new(dir, [0x3c; 32]).unwrap();
    store.live_begin(SESSION, 1_000).unwrap();
    store
}

fn cue(id: &str, message: &str) -> NewInsight {
    NewInsight {
        id: Some(id.into()),
        severity: "green".into(),
        message: message.into(),
        ..NewInsight::default()
    }
}

fn shown(store: &SessionStore) -> Vec<(Option<String>, String)> {
    store
        .live_load(SESSION)
        .unwrap()
        .unwrap()
        .insights
        .into_iter()
        .map(|note| (note.id, note.message))
        .collect()
}

#[test]
fn the_end_of_turn_cue_takes_the_mid_turn_cues_place() {
    let store = temp_store();
    store
        .live_append_new_insight(SESSION, cue("a", "Ask about budget"), 2_000)
        .unwrap();
    store
        .live_append_new_insight(SESSION, cue("b", "Confirm the date"), 3_000)
        .unwrap();

    store
        .live_replace_insight(
            SESSION,
            "a",
            cue("c", "Ask which budget line is left"),
            4_000,
        )
        .unwrap();

    assert_eq!(
        shown(&store),
        vec![
            (Some("c".into()), "Ask which budget line is left".into()),
            (Some("b".into()), "Confirm the date".into()),
        ]
    );
}

#[test]
fn a_replacement_for_a_cue_that_is_gone_is_simply_added() {
    let store = temp_store();

    store
        .live_replace_insight(SESSION, "missing", cue("c", "Ask who signs off"), 4_000)
        .unwrap();

    assert_eq!(
        shown(&store),
        vec![(Some("c".into()), "Ask who signs off".into())]
    );
}
