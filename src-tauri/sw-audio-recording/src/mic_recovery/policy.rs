use std::time::{Duration, Instant};

const DEBOUNCE: Duration = Duration::from_millis(500);
const SETTLE_LIMIT: Duration = Duration::from_secs(2);
const RETRY_INTERVAL: Duration = Duration::from_secs(30);
const MIN_WAKE: Duration = Duration::from_millis(10);
const MAX_WAKE: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RebuildReason {
    DefaultInputChanged,
    DeviceLost,
    StreamError,
    NoFrames,
    Retry,
}

impl RebuildReason {
    pub const fn as_str(self) -> &'static str {
        match self {
            RebuildReason::DefaultInputChanged => "default_input_changed",
            RebuildReason::DeviceLost => "device_lost",
            RebuildReason::StreamError => "stream_error",
            RebuildReason::NoFrames => "no_frames",
            RebuildReason::Retry => "retry",
        }
    }

    fn merged_with(self, later: RebuildReason) -> RebuildReason {
        if self == RebuildReason::DefaultInputChanged {
            later
        } else {
            self
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MicNotice {
    Lost,
    Restored,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecoveryTiming {
    pub debounce: Duration,
    pub settle_limit: Duration,
    pub frame_timeout: Duration,
    pub retry_interval: Duration,
}

impl RecoveryTiming {
    pub const fn with_frame_timeout(frame_timeout: Duration) -> Self {
        Self {
            debounce: DEBOUNCE,
            settle_limit: SETTLE_LIMIT,
            frame_timeout,
            retry_interval: RETRY_INTERVAL,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Idle,
    Rebuild(RebuildReason),
    Announce(MicNotice),
}

#[derive(Clone, Copy, Debug)]
struct Pending {
    reason: RebuildReason,
    first_at: Instant,
    due_at: Instant,
}

#[derive(Clone, Copy, Debug)]
enum Capture {
    Running {
        since: Instant,
        last_frame_at: Option<Instant>,
        on_probation: bool,
    },
    Lost {
        retry_at: Instant,
    },
}

pub(crate) struct RecoveryPolicy {
    timing: RecoveryTiming,
    pending: Option<Pending>,
    capture: Capture,
    announced_lost: bool,
}

impl RecoveryPolicy {
    pub(crate) fn new(timing: RecoveryTiming, now: Instant) -> Self {
        Self {
            timing,
            pending: None,
            capture: Capture::Running {
                since: now,
                last_frame_at: None,
                on_probation: false,
            },
            announced_lost: false,
        }
    }

    pub(crate) fn is_lost(&self) -> bool {
        matches!(self.capture, Capture::Lost { .. })
    }

    pub(crate) fn trigger(&mut self, reason: RebuildReason, now: Instant) {
        let timing = self.timing;
        match self.pending.as_mut() {
            Some(pending) => {
                pending.reason = pending.reason.merged_with(reason);
                pending.due_at =
                    (now + timing.debounce).min(pending.first_at + timing.settle_limit);
            }
            None => {
                self.pending = Some(Pending {
                    reason,
                    first_at: now,
                    due_at: now + timing.debounce,
                })
            }
        }
    }

    pub(crate) fn frames_arrived(&mut self, now: Instant) -> Option<MicNotice> {
        self.capture = match self.capture {
            Capture::Running { since, .. } => Capture::Running {
                since,
                last_frame_at: Some(now),
                on_probation: false,
            },
            Capture::Lost { .. } => Capture::Running {
                since: now,
                last_frame_at: Some(now),
                on_probation: false,
            },
        };
        if !self.announced_lost {
            return None;
        }
        self.announced_lost = false;
        Some(MicNotice::Restored)
    }

    pub(crate) fn poll(&mut self, now: Instant) -> Step {
        if let Some(pending) = self.pending {
            if now < pending.due_at {
                return Step::Idle;
            }
            self.pending = None;
            return Step::Rebuild(pending.reason);
        }
        match self.capture {
            Capture::Lost { retry_at } if now >= retry_at => Step::Rebuild(RebuildReason::Retry),
            Capture::Lost { .. } => Step::Idle,
            Capture::Running {
                since,
                last_frame_at,
                on_probation,
            } => {
                let quiet_since = last_frame_at.unwrap_or(since);
                if now.saturating_duration_since(quiet_since) < self.timing.frame_timeout {
                    return Step::Idle;
                }
                if !on_probation {
                    return Step::Rebuild(RebuildReason::NoFrames);
                }
                self.capture = Capture::Lost {
                    retry_at: now + self.timing.retry_interval,
                };
                self.announce_lost().map_or(Step::Idle, Step::Announce)
            }
        }
    }

    pub(crate) fn rebuilt(&mut self, reason: RebuildReason, now: Instant) {
        self.capture = Capture::Running {
            since: now,
            last_frame_at: None,
            on_probation: reason == RebuildReason::NoFrames || self.announced_lost,
        };
    }

    pub(crate) fn rebuild_failed(&mut self, now: Instant) -> Option<MicNotice> {
        self.capture = Capture::Lost {
            retry_at: now + self.timing.retry_interval,
        };
        self.announce_lost()
    }

    pub(crate) fn next_wake(&self, now: Instant) -> Duration {
        let deadline = match (self.pending, self.capture) {
            (Some(pending), _) => pending.due_at,
            (None, Capture::Lost { retry_at }) => retry_at,
            (
                None,
                Capture::Running {
                    since,
                    last_frame_at,
                    ..
                },
            ) => last_frame_at.unwrap_or(since) + self.timing.frame_timeout,
        };
        deadline
            .saturating_duration_since(now)
            .clamp(MIN_WAKE, MAX_WAKE)
    }

    fn announce_lost(&mut self) -> Option<MicNotice> {
        if self.announced_lost {
            return None;
        }
        self.announced_lost = true;
        Some(MicNotice::Lost)
    }
}

#[cfg(test)]
#[path = "policy_tests.rs"]
mod tests;
