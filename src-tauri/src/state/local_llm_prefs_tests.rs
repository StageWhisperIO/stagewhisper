use super::LocalLlmPrefs;

#[test]
fn saving_keeps_fields_written_by_the_desktop_app() {
    let desktop_written = r#"{
        "primaryResponder": "local",
        "selectedModelId": "gemma-4-e4b-it",
        "insightsEnabled": false,
        "coachingPrompt": "Coach me",
        "insightDepth": "deep",
        "insightLength": "short"
    }"#;

    let mut prefs: LocalLlmPrefs = serde_json::from_str(desktop_written).unwrap();
    prefs.selected_model_id = "gemma-4-e2b-it".to_string();
    let saved = serde_json::to_value(&prefs).unwrap();

    assert_eq!(saved["selectedModelId"], "gemma-4-e2b-it");
    assert_eq!(saved["insightsEnabled"], false);
    assert_eq!(saved["coachingPrompt"], "Coach me");
    assert_eq!(saved["insightDepth"], "deep");
    assert_eq!(saved["insightLength"], "short");
}

#[test]
fn a_fresh_install_writes_only_lite_fields() {
    let saved = serde_json::to_value(LocalLlmPrefs::default()).unwrap();

    assert_eq!(saved.as_object().unwrap().len(), 2);
}
