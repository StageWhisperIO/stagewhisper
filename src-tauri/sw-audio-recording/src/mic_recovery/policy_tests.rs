use super::*;

const FRAME_TIMEOUT: Duration = Duration::from_secs(10);

fn timing() -> RecoveryTiming {
    RecoveryTiming::with_frame_timeout(FRAME_TIMEOUT)
}

fn ms(value: u64) -> Duration {
    Duration::from_millis(value)
}

fn running_with_frames(start: Instant) -> RecoveryPolicy {
    let mut policy = RecoveryPolicy::new(timing(), start);
    assert_eq!(policy.frames_arrived(start), None);
    policy
}

#[test]
fn a_running_microphone_that_keeps_delivering_frames_is_never_rebuilt() {
    let start = Instant::now();
    let mut policy = running_with_frames(start);
    for second in 1..120 {
        let now = start + Duration::from_secs(second);
        policy.frames_arrived(now);
        assert_eq!(policy.poll(now), Step::Idle);
    }
}

#[test]
fn a_burst_of_notifications_collapses_into_one_rebuild_after_the_debounce() {
    let start = Instant::now();
    let mut policy = running_with_frames(start);
    policy.trigger(RebuildReason::DefaultInputChanged, start);
    policy.trigger(RebuildReason::DefaultInputChanged, start + ms(100));
    policy.trigger(RebuildReason::DefaultInputChanged, start + ms(300));

    assert_eq!(policy.poll(start + ms(500)), Step::Idle);
    assert_eq!(policy.poll(start + ms(799)), Step::Idle);
    assert_eq!(
        policy.poll(start + ms(800)),
        Step::Rebuild(RebuildReason::DefaultInputChanged)
    );
    policy.frames_arrived(start + ms(801));
    assert_eq!(policy.poll(start + ms(900)), Step::Idle);
}

#[test]
fn notifications_that_never_stop_still_rebuild_within_the_settle_limit() {
    let start = Instant::now();
    let mut policy = running_with_frames(start);
    let mut now = start;
    while now < start + timing().settle_limit {
        policy.trigger(RebuildReason::DefaultInputChanged, now);
        policy.frames_arrived(now);
        now += ms(200);
    }
    assert_eq!(
        policy.poll(start + timing().settle_limit),
        Step::Rebuild(RebuildReason::DefaultInputChanged)
    );
}

#[test]
fn a_dead_device_in_the_same_burst_wins_over_a_default_change() {
    let start = Instant::now();
    let mut policy = running_with_frames(start);
    policy.trigger(RebuildReason::DefaultInputChanged, start);
    policy.trigger(RebuildReason::DeviceLost, start + ms(50));
    policy.trigger(RebuildReason::DefaultInputChanged, start + ms(60));
    assert_eq!(
        policy.poll(start + ms(560)),
        Step::Rebuild(RebuildReason::DeviceLost)
    );
}

#[test]
fn ten_seconds_without_frames_rebuilds_the_microphone() {
    let start = Instant::now();
    let mut policy = running_with_frames(start);
    assert_eq!(policy.poll(start + FRAME_TIMEOUT - ms(1)), Step::Idle);
    assert_eq!(
        policy.poll(start + FRAME_TIMEOUT),
        Step::Rebuild(RebuildReason::NoFrames)
    );
}

#[test]
fn a_microphone_that_stays_silent_after_a_rebuild_is_reported_lost_once_and_retried_every_thirty_seconds(
) {
    let start = Instant::now();
    let mut policy = running_with_frames(start);
    let rebuilt_at = start + FRAME_TIMEOUT;
    assert_eq!(
        policy.poll(rebuilt_at),
        Step::Rebuild(RebuildReason::NoFrames)
    );
    policy.rebuilt(RebuildReason::NoFrames, rebuilt_at);

    let given_up_at = rebuilt_at + FRAME_TIMEOUT;
    assert_eq!(policy.poll(given_up_at), Step::Announce(MicNotice::Lost));
    assert!(policy.is_lost());
    assert_eq!(
        policy.poll(given_up_at + timing().retry_interval - ms(1)),
        Step::Idle
    );
    let retry_at = given_up_at + timing().retry_interval;
    assert_eq!(policy.poll(retry_at), Step::Rebuild(RebuildReason::Retry));

    policy.rebuilt(RebuildReason::Retry, retry_at);
    assert_eq!(policy.poll(retry_at + FRAME_TIMEOUT), Step::Idle);
    assert!(policy.is_lost());
}

#[test]
fn a_failed_reopen_reports_the_loss_once_and_retries_every_thirty_seconds() {
    let start = Instant::now();
    let mut policy = running_with_frames(start);
    policy.trigger(RebuildReason::DeviceLost, start);
    let rebuild_at = start + timing().debounce;
    assert_eq!(
        policy.poll(rebuild_at),
        Step::Rebuild(RebuildReason::DeviceLost)
    );

    assert_eq!(policy.rebuild_failed(rebuild_at), Some(MicNotice::Lost));
    let mut now = rebuild_at;
    for _ in 0..3 {
        assert_eq!(
            policy.poll(now + timing().retry_interval - ms(1)),
            Step::Idle
        );
        now += timing().retry_interval;
        assert_eq!(policy.poll(now), Step::Rebuild(RebuildReason::Retry));
        assert_eq!(policy.rebuild_failed(now), None);
    }
}

#[test]
fn the_first_frames_after_a_loss_report_the_microphone_back_once() {
    let start = Instant::now();
    let mut policy = running_with_frames(start);
    assert_eq!(policy.rebuild_failed(start), Some(MicNotice::Lost));
    let retry_at = start + timing().retry_interval;
    assert_eq!(policy.poll(retry_at), Step::Rebuild(RebuildReason::Retry));
    policy.rebuilt(RebuildReason::Retry, retry_at);

    assert_eq!(
        policy.frames_arrived(retry_at + ms(20)),
        Some(MicNotice::Restored)
    );
    assert_eq!(policy.frames_arrived(retry_at + ms(40)), None);
    assert!(!policy.is_lost());
}

#[test]
fn a_successful_rebuild_after_a_device_change_is_not_announced() {
    let start = Instant::now();
    let mut policy = running_with_frames(start);
    policy.trigger(RebuildReason::DefaultInputChanged, start);
    let rebuild_at = start + timing().debounce;
    assert_eq!(
        policy.poll(rebuild_at),
        Step::Rebuild(RebuildReason::DefaultInputChanged)
    );
    policy.rebuilt(RebuildReason::DefaultInputChanged, rebuild_at);
    assert_eq!(policy.frames_arrived(rebuild_at + ms(10)), None);
}

#[test]
fn the_wake_up_interval_stays_between_ten_milliseconds_and_one_second() {
    let start = Instant::now();
    let mut policy = running_with_frames(start);
    assert_eq!(policy.next_wake(start), MAX_WAKE);
    policy.trigger(RebuildReason::StreamError, start);
    assert_eq!(policy.next_wake(start + ms(200)), ms(300));
    assert_eq!(policy.next_wake(start + ms(600)), MIN_WAKE);
}

#[test]
fn the_reasons_have_stable_names() {
    let names = [
        RebuildReason::DefaultInputChanged,
        RebuildReason::DeviceLost,
        RebuildReason::StreamError,
        RebuildReason::NoFrames,
        RebuildReason::Retry,
    ]
    .map(RebuildReason::as_str);
    assert_eq!(
        names,
        [
            "default_input_changed",
            "device_lost",
            "stream_error",
            "no_frames",
            "retry"
        ]
    );
}
