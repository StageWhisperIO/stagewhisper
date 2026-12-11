mod policy;
mod supervisor;
mod watch;

use std::any::Any;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use crossbeam_channel::Sender;

pub use policy::{MicNotice, RebuildReason, RecoveryTiming};
pub use supervisor::MicSupervisor;

pub type MicSink = Box<dyn FnMut(Vec<i16>) + Send>;
pub type MicSinkFactory = Box<dyn FnMut() -> MicSink + Send>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MicDeviceEvent {
    DefaultInputChanged,
    DeviceLost(Option<String>),
    DeviceArrived,
}

pub(crate) enum Signal {
    Device(MicDeviceEvent),
    StreamFailed {
        generation: u64,
        description: String,
    },
    Stop,
}

pub struct OpenedInput {
    pub stream: Box<dyn Any>,
    pub device_id: Option<String>,
}

#[derive(Clone)]
pub struct StreamTaps {
    generation: u64,
    frames: Arc<AtomicU64>,
    failed: Arc<AtomicBool>,
    signals: Sender<Signal>,
}

impl StreamTaps {
    pub(crate) fn new(generation: u64, frames: Arc<AtomicU64>, signals: Sender<Signal>) -> Self {
        Self {
            generation,
            frames,
            failed: Arc::new(AtomicBool::new(false)),
            signals,
        }
    }

    pub fn frame_arrived(&self) {
        self.frames.fetch_add(1, Ordering::Relaxed);
    }

    pub fn stream_failed(&self, description: String) {
        if self.failed.swap(true, Ordering::AcqRel) {
            return;
        }
        let _ = self.signals.send(Signal::StreamFailed {
            generation: self.generation,
            description,
        });
    }
}

pub trait MicOpener: Send + 'static {
    fn open(&mut self, taps: StreamTaps) -> Result<OpenedInput, String>;
    fn default_device_id(&self) -> Option<String>;
}

pub trait MicRecoveryHost: Send + 'static {
    fn rebuilt(&mut self, reason: RebuildReason);
    fn rebuild_failed(&mut self, reason: RebuildReason, error: &str);
    fn notice(&mut self, notice: MicNotice);
}

pub struct DefaultInputOpener {
    make_sink: MicSinkFactory,
}

impl DefaultInputOpener {
    pub fn new(make_sink: MicSinkFactory) -> Self {
        Self { make_sink }
    }
}

impl MicOpener for DefaultInputOpener {
    fn open(&mut self, taps: StreamTaps) -> Result<OpenedInput, String> {
        let mut sink = (self.make_sink)();
        let frame_taps = taps.clone();
        let opened = crate::open_default_input(
            move |chunk| {
                frame_taps.frame_arrived();
                sink(chunk);
            },
            move |err| taps.stream_failed(err.to_string()),
        )
        .map_err(|err| err.to_string())?;
        Ok(OpenedInput {
            stream: Box::new(opened.stream),
            device_id: opened.device_id,
        })
    }

    fn default_device_id(&self) -> Option<String> {
        crate::default_input_id()
    }
}
