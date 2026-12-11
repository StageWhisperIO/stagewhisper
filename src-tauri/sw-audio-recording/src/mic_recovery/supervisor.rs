use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Instant;

use crossbeam_channel::{unbounded, Receiver, RecvTimeoutError, Sender};

use super::policy::{RecoveryPolicy, Step};
use super::watch::{DeviceEventSink, DeviceWatch};
use super::{
    MicDeviceEvent, MicNotice, MicOpener, MicRecoveryHost, OpenedInput, RebuildReason,
    RecoveryTiming, Signal, StreamTaps,
};

const LOG_PREFIX: &str = "[mic-recovery]";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) enum Watching {
    SystemDevices,
    Off,
}

pub struct MicSupervisor {
    signals: Sender<Signal>,
    thread: Option<JoinHandle<()>>,
}

impl MicSupervisor {
    pub fn spawn(
        opener: impl MicOpener,
        host: impl MicRecoveryHost,
        timing: RecoveryTiming,
    ) -> std::io::Result<Self> {
        Self::spawn_watching(opener, host, timing, Watching::SystemDevices)
    }

    pub(crate) fn spawn_watching<O: MicOpener, H: MicRecoveryHost>(
        opener: O,
        host: H,
        timing: RecoveryTiming,
        watching: Watching,
    ) -> std::io::Result<Self> {
        let (signals, signal_rx) = unbounded();
        let worker_signals = signals.clone();
        let thread = std::thread::Builder::new()
            .name("sw-mic-recovery".into())
            .spawn(move || {
                let worker = Worker {
                    opener,
                    host,
                    timing,
                    policy: RecoveryPolicy::new(timing, Instant::now()),
                    signals: worker_signals,
                    frames: Arc::new(AtomicU64::new(0)),
                    seen_frames: 0,
                    generation: 0,
                    current: None,
                };
                worker.run(&signal_rx, watching);
            })?;
        Ok(Self {
            signals,
            thread: Some(thread),
        })
    }

    pub fn notify(&self, event: MicDeviceEvent) {
        let _ = self.signals.send(Signal::Device(event));
    }
}

impl Drop for MicSupervisor {
    fn drop(&mut self) {
        let _ = self.signals.send(Signal::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Worker<O, H> {
    opener: O,
    host: H,
    timing: RecoveryTiming,
    policy: RecoveryPolicy,
    signals: Sender<Signal>,
    frames: Arc<AtomicU64>,
    seen_frames: u64,
    generation: u64,
    current: Option<OpenedInput>,
}

impl<O: MicOpener, H: MicRecoveryHost> Worker<O, H> {
    fn run(mut self, signal_rx: &Receiver<Signal>, watching: Watching) {
        let mut watch = match watching {
            Watching::SystemDevices => DeviceWatch::start(self.event_sink()),
            Watching::Off => None,
        };
        self.open_initial(watch.as_mut());

        loop {
            let received = signal_rx.recv_timeout(self.policy.next_wake(Instant::now()));
            let now = Instant::now();
            match received {
                Ok(Signal::Stop) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(Signal::Device(event)) => self.on_device_event(event, now),
                Ok(Signal::StreamFailed {
                    generation,
                    description,
                }) => self.on_stream_failed(generation, &description, now),
                Err(RecvTimeoutError::Timeout) => {}
            }
            self.observe_frames(now);
            self.step(now, watch.as_mut());
        }

        drop(self.current.take());
        drop(watch);
    }

    fn event_sink(&self) -> DeviceEventSink {
        let signals = self.signals.clone();
        Arc::new(move |event: MicDeviceEvent| {
            let _ = signals.send(Signal::Device(event));
        })
    }

    fn open_initial(&mut self, watch: Option<&mut DeviceWatch>) {
        let opened = self.open();
        let now = Instant::now();
        self.policy = RecoveryPolicy::new(self.timing, now);
        match opened {
            Ok(()) => {
                if let Some(watch) = watch {
                    watch.follow_default_input();
                }
            }
            Err(err) => {
                log::warn!(
                    "{LOG_PREFIX} no microphone could be opened: {err}; continuing with the other side only and retrying every {}s",
                    self.timing.retry_interval.as_secs()
                );
                if let Some(notice) = self.policy.rebuild_failed(now) {
                    self.announce(notice);
                }
            }
        }
    }

    fn open(&mut self) -> Result<(), String> {
        self.generation += 1;
        let taps = StreamTaps::new(
            self.generation,
            Arc::clone(&self.frames),
            self.signals.clone(),
        );
        let opened = self.opener.open(taps)?;
        log::info!(
            "{LOG_PREFIX} microphone open on {}",
            opened
                .device_id
                .as_deref()
                .unwrap_or("an unidentified device")
        );
        self.current = Some(opened);
        Ok(())
    }

    fn open_device(&self) -> Option<Option<&str>> {
        self.current
            .as_ref()
            .map(|opened| opened.device_id.as_deref())
    }

    fn on_device_event(&mut self, event: MicDeviceEvent, now: Instant) {
        let Some(reason) = rebuild_reason(&event, self.open_device(), self.policy.is_lost()) else {
            return;
        };
        log::info!("{LOG_PREFIX} {event:?}; rebuilding the microphone once notifications settle");
        self.policy.trigger(reason, now);
    }

    fn on_stream_failed(&mut self, generation: u64, description: &str, now: Instant) {
        if generation != self.generation || self.current.is_none() {
            return;
        }
        log::warn!("{LOG_PREFIX} microphone stream failed: {description}");
        self.policy.trigger(RebuildReason::StreamError, now);
    }

    fn observe_frames(&mut self, now: Instant) {
        let frames = self.frames.load(Ordering::Relaxed);
        if frames == self.seen_frames {
            return;
        }
        self.seen_frames = frames;
        if let Some(notice) = self.policy.frames_arrived(now) {
            self.announce(notice);
        }
    }

    fn step(&mut self, now: Instant, watch: Option<&mut DeviceWatch>) {
        match self.policy.poll(now) {
            Step::Idle => {}
            Step::Announce(notice) => self.announce(notice),
            Step::Rebuild(reason) => self.rebuild(reason, watch),
        }
    }

    fn rebuild(&mut self, reason: RebuildReason, watch: Option<&mut DeviceWatch>) {
        if reason == RebuildReason::DefaultInputChanged && self.still_on_default() {
            log::info!("{LOG_PREFIX} default input is still the open microphone; keeping it");
            return;
        }
        if reason == RebuildReason::NoFrames {
            log::warn!(
                "{LOG_PREFIX} no microphone audio for {}s; reopening the microphone",
                self.timing.frame_timeout.as_secs()
            );
        }
        drop(self.current.take());
        match self.open() {
            Ok(()) => {
                self.policy.rebuilt(reason, Instant::now());
                if let Some(watch) = watch {
                    watch.follow_default_input();
                }
                log::info!("{LOG_PREFIX} microphone rebuilt after {}", reason.as_str());
                self.host.rebuilt(reason);
            }
            Err(err) => {
                log::warn!(
                    "{LOG_PREFIX} could not reopen the microphone after {}: {err}; retrying in {}s",
                    reason.as_str(),
                    self.timing.retry_interval.as_secs()
                );
                self.host.rebuild_failed(reason, &err);
                if let Some(notice) = self.policy.rebuild_failed(Instant::now()) {
                    self.announce(notice);
                }
            }
        }
    }

    fn still_on_default(&self) -> bool {
        let Some(open) = self.open_device().flatten() else {
            return false;
        };
        self.opener.default_device_id().as_deref() == Some(open)
    }

    fn announce(&mut self, notice: MicNotice) {
        match notice {
            MicNotice::Lost => log::warn!(
                "{LOG_PREFIX} microphone lost; the call continues with the other side only"
            ),
            MicNotice::Restored => log::info!("{LOG_PREFIX} microphone is back"),
        }
        self.host.notice(notice);
    }
}

fn rebuild_reason(
    event: &MicDeviceEvent,
    open_device: Option<Option<&str>>,
    lost: bool,
) -> Option<RebuildReason> {
    match event {
        MicDeviceEvent::DefaultInputChanged => Some(RebuildReason::DefaultInputChanged),
        MicDeviceEvent::DeviceLost(None) => open_device.map(|_| RebuildReason::DeviceLost),
        MicDeviceEvent::DeviceLost(Some(lost_id)) => open_device
            .flatten()
            .filter(|open| *open == lost_id.as_str())
            .map(|_| RebuildReason::DeviceLost),
        MicDeviceEvent::DeviceArrived => lost.then_some(RebuildReason::Retry),
    }
}

#[cfg(test)]
#[path = "supervisor_tests.rs"]
mod tests;
