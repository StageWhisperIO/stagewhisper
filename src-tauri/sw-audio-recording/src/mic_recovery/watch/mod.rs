use std::sync::Arc;

use super::MicDeviceEvent;

#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
use mac as platform;

#[cfg(target_os = "windows")]
mod win;
#[cfg(target_os = "windows")]
use win as platform;

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod platform {
    use super::DeviceEventSink;

    pub(super) struct Watch;

    impl Watch {
        pub(super) fn start(_sink: DeviceEventSink) -> Result<Self, String> {
            Err("device change notifications are not available on this platform".to_string())
        }

        pub(super) fn follow_default_input(&mut self) {}
    }
}

pub(crate) type DeviceEventSink = Arc<dyn Fn(MicDeviceEvent) + Send + Sync>;

pub(crate) struct DeviceWatch {
    platform: platform::Watch,
}

impl DeviceWatch {
    pub(crate) fn start(sink: DeviceEventSink) -> Option<Self> {
        platform::Watch::start(sink)
            .map(|platform| Self { platform })
            .map_err(|err| {
                log::warn!("[mic-recovery] microphone change notifications unavailable: {err}")
            })
            .ok()
    }

    pub(crate) fn follow_default_input(&mut self) {
        self.platform.follow_default_input();
    }
}
