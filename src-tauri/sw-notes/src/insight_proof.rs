use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const SOURCE_BASIS: &str = "source";
pub const CALL_BASIS: &str = "call";
pub const ADVICE_BASIS: &str = "advice";
const BASES: [&str; 3] = [SOURCE_BASIS, CALL_BASIS, ADVICE_BASIS];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InsightProof {
    pub basis: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timestamp_ms: Option<u64>,
}

fn text_field(proof: Option<&Value>, key: &str) -> Option<String> {
    proof
        .and_then(|value| value.get(key))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

impl InsightProof {
    pub fn from_wire(basis: Option<&str>, proof: Option<&Value>) -> Option<Self> {
        let basis = basis.map(str::trim)?;
        if !BASES.contains(&basis) {
            return None;
        }
        Some(Self {
            basis: basis.to_string(),
            text: text_field(proof, "text").unwrap_or_default(),
            label: text_field(proof, "label"),
            line_id: text_field(proof, "line_id"),
            timestamp_ms: proof
                .and_then(|value| value.get("timestamp_ms"))
                .and_then(Value::as_u64),
        })
    }

    pub fn shown_line(&self, clock: impl Fn(u64) -> String) -> Option<String> {
        if self.basis == ADVICE_BASIS || self.text.is_empty() {
            return None;
        }
        let place = match (self.basis.as_str(), &self.label, self.timestamp_ms) {
            (SOURCE_BASIS, Some(label), _) => label.clone(),
            (SOURCE_BASIS, None, _) => "Your records".to_string(),
            (_, _, Some(at_ms)) => format!("Said at {}", clock(at_ms)),
            _ => "Said on this call".to_string(),
        };
        Some(format!("{place} · {}", self.text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn clock(at_ms: u64) -> String {
        format!("{:02}:{:02}", at_ms / 60_000, (at_ms / 1000) % 60)
    }

    #[test]
    fn a_call_proof_keeps_its_line_and_time() {
        let proof = InsightProof::from_wire(
            Some("call"),
            Some(&json!({"text": " plan ends in March ", "line_id": "utt-0012", "timestamp_ms": 134_000})),
        )
        .unwrap();

        assert_eq!(proof.text, "plan ends in March");
        assert_eq!(proof.line_id.as_deref(), Some("utt-0012"));
        assert_eq!(
            proof.shown_line(clock).as_deref(),
            Some("Said at 02:14 · plan ends in March")
        );
    }

    #[test]
    fn a_source_proof_names_the_app() {
        let proof = InsightProof::from_wire(
            Some("source"),
            Some(&json!({"text": "43 seats", "label": "HubSpot"})),
        )
        .unwrap();

        assert_eq!(
            proof.shown_line(clock).as_deref(),
            Some("HubSpot · 43 seats")
        );
    }

    #[test]
    fn advice_keeps_its_basis_and_shows_no_line() {
        let proof = InsightProof::from_wire(Some("advice"), None).unwrap();

        assert_eq!(proof.text, "");
        assert_eq!(proof.shown_line(clock), None);
    }

    #[test]
    fn no_basis_or_an_unknown_one_means_no_proof() {
        assert_eq!(
            InsightProof::from_wire(None, Some(&json!({"text": "x"}))),
            None
        );
        assert_eq!(InsightProof::from_wire(Some("guess"), None), None);
    }

    #[test]
    fn fields_of_the_wrong_type_are_dropped_not_the_proof() {
        let proof = InsightProof::from_wire(
            Some("source"),
            Some(&json!({"text": 43, "label": ["x"], "timestamp_ms": "soon"})),
        )
        .unwrap();

        assert_eq!(proof.basis, "source");
        assert_eq!(proof.text, "");
        assert_eq!(proof.label, None);
        assert_eq!(proof.timestamp_ms, None);
    }

    #[test]
    fn empty_fields_stay_off_the_wire() {
        let proof = InsightProof::from_wire(Some("advice"), None).unwrap();

        assert_eq!(
            serde_json::to_value(proof).unwrap(),
            json!({"basis": "advice"})
        );
    }
}
