use std::ffi::c_void;
use std::ptr::NonNull;

use objc2_core_audio::{
    kAudioDevicePropertyDeviceIsAlive, kAudioHardwarePropertyDefaultInputDevice,
    kAudioObjectUnknown, AudioObjectID, AudioObjectPropertyAddress, AudioObjectPropertySelector,
};

use super::super::MicDeviceEvent;
use super::DeviceEventSink;
use crate::process_tap::hal::{read_value, ListenerTarget, PropertyListener, SYSTEM_OBJECT};

pub(super) struct Watch {
    alive_listener: Option<PropertyListener>,
    _default_listener: PropertyListener,
    sink: Box<DeviceEventSink>,
}

impl Watch {
    pub(super) fn start(sink: DeviceEventSink) -> Result<Self, String> {
        let sink = Box::new(sink);
        let default_listener = PropertyListener::add(
            SYSTEM_OBJECT,
            kAudioHardwarePropertyDefaultInputDevice,
            listener_target(&sink),
        )?;
        let mut watch = Self {
            alive_listener: None,
            _default_listener: default_listener,
            sink,
        };
        watch.follow_default_input();
        Ok(watch)
    }

    pub(super) fn follow_default_input(&mut self) {
        self.alive_listener = None;
        let Some(device) = default_input_device() else {
            return;
        };
        self.alive_listener = PropertyListener::add(
            device,
            kAudioDevicePropertyDeviceIsAlive,
            listener_target(&self.sink),
        )
        .map_err(|err| log::warn!("[mic-recovery] cannot watch the microphone for removal: {err}"))
        .ok();
    }
}

fn listener_target(sink: &DeviceEventSink) -> ListenerTarget {
    ListenerTarget {
        proc_: property_changed,
        client_data: (sink as *const DeviceEventSink).cast_mut().cast(),
    }
}

fn default_input_device() -> Option<AudioObjectID> {
    read_value(
        SYSTEM_OBJECT,
        kAudioHardwarePropertyDefaultInputDevice,
        kAudioObjectUnknown,
    )
    .ok()
    .filter(|&device| device != kAudioObjectUnknown)
}

fn device_alive(device: AudioObjectID) -> bool {
    read_value(device, kAudioDevicePropertyDeviceIsAlive, 0u32).is_ok_and(|alive| alive != 0)
}

fn event_for(
    selector: AudioObjectPropertySelector,
    object: AudioObjectID,
) -> Option<MicDeviceEvent> {
    if selector == kAudioHardwarePropertyDefaultInputDevice {
        return Some(MicDeviceEvent::DefaultInputChanged);
    }
    if selector == kAudioDevicePropertyDeviceIsAlive && !device_alive(object) {
        return Some(MicDeviceEvent::DeviceLost(None));
    }
    None
}

unsafe extern "C-unwind" fn property_changed(
    object: AudioObjectID,
    address_count: u32,
    addresses: NonNull<AudioObjectPropertyAddress>,
    client_data: *mut c_void,
) -> i32 {
    let Some(sink) = NonNull::new(client_data.cast::<DeviceEventSink>()) else {
        return 0;
    };
    let sink = unsafe { sink.as_ref() };
    let addresses =
        unsafe { std::slice::from_raw_parts(addresses.as_ptr(), address_count as usize) };
    for address in addresses {
        if let Some(event) = event_for(address.mSelector, object) {
            (**sink)(event);
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use objc2_core_audio::{kAudioObjectPropertyElementMain, kAudioObjectPropertyScopeGlobal};

    use super::*;

    #[test]
    fn a_faked_default_input_notification_reaches_the_sink_as_a_default_change() {
        let received = Arc::new(Mutex::new(Vec::new()));
        let recorder = Arc::clone(&received);
        let sink: DeviceEventSink = Arc::new(move |event: MicDeviceEvent| {
            recorder.lock().unwrap().push(event);
        });
        let boxed = Box::new(sink);
        let target = listener_target(&boxed);
        let address = AudioObjectPropertyAddress {
            mSelector: kAudioHardwarePropertyDefaultInputDevice,
            mScope: kAudioObjectPropertyScopeGlobal,
            mElement: kAudioObjectPropertyElementMain,
        };

        let status = unsafe {
            (target.proc_)(
                SYSTEM_OBJECT,
                1,
                NonNull::from(&address),
                target.client_data,
            )
        };

        assert_eq!(status, 0);
        assert_eq!(
            *received.lock().unwrap(),
            vec![MicDeviceEvent::DefaultInputChanged]
        );
    }

    #[test]
    fn a_device_that_no_longer_answers_is_reported_lost() {
        assert_eq!(
            event_for(kAudioDevicePropertyDeviceIsAlive, kAudioObjectUnknown),
            Some(MicDeviceEvent::DeviceLost(None))
        );
    }

    #[test]
    fn unrelated_properties_are_ignored() {
        assert_eq!(event_for(0, SYSTEM_OBJECT), None);
    }
}
