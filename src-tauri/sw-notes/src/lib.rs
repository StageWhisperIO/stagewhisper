pub mod accumulate;
pub mod blocks;
pub mod call_knowledge;
pub mod chat_stream;
pub mod chat_turns;
pub mod chunking;
pub mod cleaned_transcript;
pub mod finalize;
pub mod insight_feedback;
mod insight_proof;
mod insight_replace;
mod insight_store;
pub mod insights;
pub mod numbered_lines;
pub mod ordering;
pub mod outcome;
pub mod recap;
pub mod recap_wire;
pub mod session_chat;
pub mod store;
pub mod store_changes;
pub mod summary;
mod summary_index;

pub const HOST_TEXT_MAX_CHARS: usize = 16_000;

pub use accumulate::{TranscriptAccumulator, TranscriptSource};
pub use blocks::{
    build_block_summary_message, build_relay_block_summary_message, carried_playbook_state,
    BlockSummary, BLOCK_CHAR_TARGET, BLOCK_PROMPT_BUDGET_CHARS,
};
pub use call_knowledge::CallExcerpt;
pub use chat_stream::{ActivityData, UiChunk};
pub use chat_turns::{
    ChunkSink, TerminalResult, TerminationOutcome, TurnHandle, TurnOutcome, TurnPersistence,
    TurnRegistry, TurnSnapshot,
};
pub use chunking::chunk_to_char_budget;
pub use cleaned_transcript::{fits_transcript, transcript_fingerprint, CleanedSegment};
pub use insight_feedback::{
    FeedbackSurface, InsightFeedback, InsightProducer, InsightVerdict, NotHelpfulReason,
    UnpublishedInsightFeedback,
};
pub use insight_proof::InsightProof;
pub use insight_store::NewInsight;
pub use numbered_lines::NumberedLine;
pub use ordering::{OrderedUtterance, TranscriptOrderer};
pub use outcome::{LabelWriteResult, OutcomeWrite, OutcomeWriteResult, UnpublishedOutcome};
pub use recap::{CallRecap, RecapInsight, RecapLine, RecapMoment, RecapView};
pub use session_chat::{
    build_hosted_chat_history, build_relay_chat_context, build_relay_chat_outbound,
    build_relay_chat_outbound_with_screen_context, build_session_chat_prompt,
    render_session_transcript, strip_prompt_delimiters, tail_chars, CHAT_CONTEXT_CHARS,
    HOSTED_CHAT_HISTORY_CHARS, HOSTED_QUESTION_CHARS, RELAY_CHAT_TEXT_LIMIT, SUMMARY_CONTEXT_CHARS,
    TRANSCRIPT_CONTEXT_CHARS,
};
pub use store::{
    derive_title, CallOutcome, ChatAppendOutcome, ChatMsg, InsightNote, InsightSource,
    OutcomeConverted, OutcomeFelt, OutcomeLabel, OutcomeProvenance, SessionRecord, SessionStore,
    SessionSummary, StoreError,
};
pub use store_changes::{SessionChange, SessionChangeObserver, SessionFileStat};
pub use summary::{
    build_local_summary_message, build_relay_summary_message, LOCAL_PROMPT_BUDGET_CHARS,
};
