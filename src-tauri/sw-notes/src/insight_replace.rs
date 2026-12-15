use crate::insight_store::NewInsight;
use crate::store::{SessionStore, StoreError};

impl SessionStore {
    pub fn live_replace_insight(
        &self,
        session_id: &str,
        replaced_id: &str,
        insight: NewInsight,
        now_ms: u64,
    ) -> Result<bool, StoreError> {
        let message = insight.message.trim().to_string();
        let new_id = insight.id.clone().filter(|id| !id.is_empty());
        if message.is_empty() || new_id.is_none() {
            return Ok(false);
        }
        {
            let _guard = self.lock.lock().unwrap();
            if let Some(mut record) = self.read_live_raw(session_id)? {
                if let Some(earlier) = record
                    .insights
                    .iter_mut()
                    .find(|note| note.has_id(replaced_id))
                {
                    earlier.severity = insight.severity;
                    earlier.message = message;
                    earlier.source = insight.source;
                    earlier.id = new_id;
                    earlier.producer = insight.producer;
                    earlier.feedback = None;
                    earlier.feedback_withdraw_pending = false;
                    record.updated_at_ms = now_ms;
                    self.write_live_raw(&record)?;
                    return Ok(true);
                }
            }
        }
        self.live_append_new_insight(session_id, insight, now_ms)
    }
}

#[cfg(test)]
#[path = "insight_replace_tests.rs"]
mod tests;
