use serde_json::json;
use sw_notes::{
    FeedbackSurface, InsightFeedback, InsightVerdict, NotHelpfulReason, SessionRecord, SessionStore,
};

const SESSION: &str = "sess-reason";
const INSIGHT: &str = "sig";

fn store_with_signals_insight() -> SessionStore {
    let dir = std::env::temp_dir().join(format!(
        "sw_notes_feedback_reason_{}_{}",
        std::process::id(),
        uuid::Uuid::new_v4()
    ));
    let store = SessionStore::new(dir, [0x2b; 32]).unwrap();
    let record: SessionRecord = serde_json::from_value(json!({
        "session_id": SESSION,
        "relay_session_id": SESSION,
        "backend_session_id": "backend-7",
        "started_at": "2026-10-30T10:00:00Z",
        "ended_at": "2026-10-30T10:30:00Z",
        "segments": [],
        "insights": [{
            "offset_ms": 4_000,
            "severity": "green",
            "message": "Ask why",
            "id": INSIGHT,
            "producer": "signals",
        }],
    }))
    .unwrap();
    store.save(&record).unwrap();
    store
}

fn not_helpful(rated_at: &str) -> InsightFeedback {
    InsightFeedback {
        verdict: InsightVerdict::NotHelpful,
        rated_at: rated_at.to_string(),
        surface: FeedbackSurface::Live,
        reason: None,
        asked_in_recap: false,
        publish_pending: false,
    }
}

#[test]
fn a_reason_given_while_the_thumb_is_being_published_is_not_settled_with_it() {
    let store = store_with_signals_insight();
    let thumb = not_helpful("2026-10-30T11:00:00Z");
    let explained = thumb.clone().with_reason(Some(NotHelpfulReason::Wrong));
    for rating in [thumb.clone(), explained] {
        store
            .set_insight_feedback(SESSION, INSIGHT, Some(rating))
            .unwrap();
    }

    store
        .mark_insight_feedback_published(SESSION, INSIGHT, Some(&thumb))
        .unwrap();

    let waiting = store.unpublished_insight_feedback().unwrap();
    assert_eq!(waiting.len(), 1);
    assert_eq!(
        waiting[0].feedback.as_ref().unwrap().reason,
        Some(NotHelpfulReason::Wrong)
    );
}

#[test]
fn repeating_a_verdict_keeps_when_and_where_it_was_first_given() {
    let first = not_helpful("2026-10-30T11:00:00Z");
    let later = InsightFeedback {
        surface: FeedbackSurface::Library,
        ..not_helpful("2026-10-30T12:00:00Z")
    }
    .with_reason(Some(NotHelpfulReason::Obvious));

    assert_eq!(
        later.clone().following(Some(&first)),
        first.clone().with_reason(Some(NotHelpfulReason::Obvious))
    );
    assert_eq!(first.clone().following(Some(&later)).reason, None);
    let helpful = InsightFeedback {
        verdict: InsightVerdict::Helpful,
        ..later
    };
    assert_eq!(helpful.clone().following(Some(&first)), helpful);
}
