use std::sync::Mutex;
use std::time::Duration;

use super::*;

const WAIT_LIMIT: Duration = Duration::from_secs(5);

const STEADY: RecoveryTiming = RecoveryTiming {
    debounce: Duration::from_millis(20),
    settle_limit: Duration::from_millis(100),
    frame_timeout: Duration::from_secs(600),
    retry_interval: Duration::from_millis(150),
};

const SILENT: RecoveryTiming = RecoveryTiming {
    debounce: Duration::from_millis(20),
    settle_limit: Duration::from_millis(100),
    frame_timeout: Duration::from_millis(200),
    retry_interval: Duration::from_secs(600),
};

#[derive(Default)]
struct FakeDevices {
    default_id: Option<String>,
    unavailable: bool,
    opened: Vec<String>,
    taps: Vec<StreamTaps>,
}

struct FakeOpener(Arc<Mutex<FakeDevices>>);

impl MicOpener for FakeOpener {
    fn open(&mut self, taps: StreamTaps) -> Result<OpenedInput, String> {
        let mut devices = self.0.lock().unwrap();
        if devices.unavailable {
            return Err("no microphone input device available".to_string());
        }
        let device_id = devices.default_id.clone();
        devices.opened.push(device_id.clone().unwrap_or_default());
        devices.taps.push(taps);
        Ok(OpenedInput {
            stream: Box::new(()),
            device_id,
        })
    }

    fn default_device_id(&self) -> Option<String> {
        self.0.lock().unwrap().default_id.clone()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Seen {
    Rebuilt(RebuildReason),
    Failed(RebuildReason),
    Notice(MicNotice),
}

struct RecordingHost(Arc<Mutex<Vec<Seen>>>);

impl MicRecoveryHost for RecordingHost {
    fn rebuilt(&mut self, reason: RebuildReason) {
        self.0.lock().unwrap().push(Seen::Rebuilt(reason));
    }

    fn rebuild_failed(&mut self, reason: RebuildReason, _error: &str) {
        self.0.lock().unwrap().push(Seen::Failed(reason));
    }

    fn notice(&mut self, notice: MicNotice) {
        self.0.lock().unwrap().push(Seen::Notice(notice));
    }
}

struct Harness {
    devices: Arc<Mutex<FakeDevices>>,
    seen: Arc<Mutex<Vec<Seen>>>,
    supervisor: Option<MicSupervisor>,
}

impl Harness {
    fn start(timing: RecoveryTiming, default_id: Option<&str>) -> Self {
        let devices = Arc::new(Mutex::new(FakeDevices {
            default_id: default_id.map(str::to_string),
            unavailable: default_id.is_none(),
            ..FakeDevices::default()
        }));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let supervisor = MicSupervisor::spawn_watching(
            FakeOpener(Arc::clone(&devices)),
            RecordingHost(Arc::clone(&seen)),
            timing,
            Watching::Off,
        )
        .unwrap();
        Self {
            devices,
            seen,
            supervisor: Some(supervisor),
        }
    }

    fn supervisor(&self) -> &MicSupervisor {
        self.supervisor.as_ref().unwrap()
    }

    fn opened(&self) -> Vec<String> {
        self.devices.lock().unwrap().opened.clone()
    }

    fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }

    fn taps(&self, index: usize) -> StreamTaps {
        self.devices.lock().unwrap().taps[index].clone()
    }

    fn plug_in(&self, device_id: &str) {
        let mut devices = self.devices.lock().unwrap();
        devices.default_id = Some(device_id.to_string());
        devices.unavailable = false;
    }

    fn wait_for(&self, what: &str, condition: impl Fn(&Self) -> bool) {
        let deadline = Instant::now() + WAIT_LIMIT;
        while !condition(self) {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

#[test]
fn a_faked_default_input_change_reopens_the_microphone_on_the_new_default() {
    let harness = Harness::start(STEADY, Some("built-in"));
    harness.wait_for("the first open", |h| h.opened().len() == 1);

    harness.plug_in("headset");
    harness
        .supervisor()
        .notify(MicDeviceEvent::DefaultInputChanged);

    harness.wait_for("the rebuild", |h| {
        h.seen()
            .contains(&Seen::Rebuilt(RebuildReason::DefaultInputChanged))
    });
    assert_eq!(harness.opened(), ["built-in", "headset"]);
}

#[test]
fn a_burst_of_default_changes_reopens_the_microphone_once() {
    let harness = Harness::start(STEADY, Some("built-in"));
    harness.wait_for("the first open", |h| h.opened().len() == 1);

    harness.plug_in("headset");
    for _ in 0..5 {
        harness
            .supervisor()
            .notify(MicDeviceEvent::DefaultInputChanged);
    }

    harness.wait_for("the rebuild", |h| h.opened().len() == 2);
    std::thread::sleep(STEADY.settle_limit * 2);
    assert_eq!(harness.opened().len(), 2);
}

#[test]
fn a_default_change_that_keeps_the_open_microphone_does_not_reopen_it() {
    let harness = Harness::start(STEADY, Some("built-in"));
    harness.wait_for("the first open", |h| h.opened().len() == 1);

    harness
        .supervisor()
        .notify(MicDeviceEvent::DefaultInputChanged);
    std::thread::sleep(STEADY.settle_limit * 3);

    assert_eq!(harness.opened(), ["built-in"]);
    assert!(harness.seen().is_empty());
}

#[test]
fn a_stream_error_reopens_the_microphone_and_a_late_error_from_the_old_stream_is_ignored() {
    let harness = Harness::start(STEADY, Some("built-in"));
    harness.wait_for("the first open", |h| h.opened().len() == 1);
    let first_stream = harness.taps(0);

    harness
        .supervisor()
        .notify(MicDeviceEvent::DeviceLost(Some("built-in".to_string())));
    harness.wait_for("the rebuild", |h| h.opened().len() == 2);

    first_stream.stream_failed("device invalidated".to_string());
    std::thread::sleep(STEADY.settle_limit * 3);
    assert_eq!(harness.opened().len(), 2);

    harness
        .taps(1)
        .stream_failed("device invalidated".to_string());
    harness.wait_for("the stream error rebuild", |h| {
        h.seen()
            .contains(&Seen::Rebuilt(RebuildReason::StreamError))
    });
    assert_eq!(harness.opened().len(), 3);
}

#[test]
fn losing_the_only_microphone_tells_the_user_and_retries_until_one_is_plugged_in() {
    let harness = Harness::start(STEADY, None);
    harness.wait_for("the loss notice", |h| {
        h.seen().contains(&Seen::Notice(MicNotice::Lost))
    });
    harness.wait_for("a failed retry", |h| {
        h.seen().contains(&Seen::Failed(RebuildReason::Retry))
    });
    assert!(harness.opened().is_empty());

    harness.plug_in("usb");
    harness.wait_for("the retry that opens it", |h| h.opened().len() == 1);
    harness.taps(0).frame_arrived();

    harness.wait_for("the restored notice", |h| {
        h.seen().contains(&Seen::Notice(MicNotice::Restored))
    });
    let notices: Vec<Seen> = harness
        .seen()
        .into_iter()
        .filter(|seen| matches!(seen, Seen::Notice(_)))
        .collect();
    assert_eq!(
        notices,
        [
            Seen::Notice(MicNotice::Lost),
            Seen::Notice(MicNotice::Restored)
        ]
    );
}

#[test]
fn a_microphone_that_delivers_nothing_is_reopened_then_reported_lost() {
    let harness = Harness::start(SILENT, Some("built-in"));

    harness.wait_for("the no-frames rebuild", |h| {
        h.seen().contains(&Seen::Rebuilt(RebuildReason::NoFrames))
    });
    harness.wait_for("the loss notice", |h| {
        h.seen().contains(&Seen::Notice(MicNotice::Lost))
    });
    assert_eq!(harness.opened().len(), 2);
}

#[test]
fn stopping_the_supervisor_releases_the_opener_and_its_stream() {
    let mut harness = Harness::start(STEADY, Some("built-in"));
    harness.wait_for("the first open", |h| h.opened().len() == 1);

    drop(harness.supervisor.take());

    assert_eq!(Arc::strong_count(&harness.devices), 1);
}

#[test]
fn only_events_about_the_open_microphone_or_a_lost_one_lead_to_a_rebuild() {
    let open = Some(Some("mic"));
    assert_eq!(
        rebuild_reason(&MicDeviceEvent::DefaultInputChanged, open, false),
        Some(RebuildReason::DefaultInputChanged)
    );
    assert_eq!(
        rebuild_reason(&MicDeviceEvent::DeviceLost(Some("mic".into())), open, false),
        Some(RebuildReason::DeviceLost)
    );
    assert_eq!(
        rebuild_reason(
            &MicDeviceEvent::DeviceLost(Some("speaker".into())),
            open,
            false
        ),
        None
    );
    assert_eq!(
        rebuild_reason(&MicDeviceEvent::DeviceLost(None), open, false),
        Some(RebuildReason::DeviceLost)
    );
    assert_eq!(
        rebuild_reason(&MicDeviceEvent::DeviceLost(None), None, true),
        None
    );
    assert_eq!(
        rebuild_reason(&MicDeviceEvent::DeviceArrived, open, false),
        None
    );
    assert_eq!(
        rebuild_reason(&MicDeviceEvent::DeviceArrived, None, true),
        Some(RebuildReason::Retry)
    );
}
