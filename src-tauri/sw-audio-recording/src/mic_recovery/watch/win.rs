use windows::core::{implement, Result as WinResult, PCWSTR};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::{
    eCapture, eCommunications, eConsole, EDataFlow, ERole, IMMDeviceEnumerator,
    IMMNotificationClient, IMMNotificationClient_Impl, MMDeviceEnumerator, DEVICE_STATE,
    DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
};

use super::super::MicDeviceEvent;
use super::DeviceEventSink;

#[implement(IMMNotificationClient)]
struct InputNotifier {
    sink: DeviceEventSink,
}

impl InputNotifier {
    fn send(&self, event: MicDeviceEvent) {
        (*self.sink)(event);
    }
}

impl IMMNotificationClient_Impl for InputNotifier_Impl {
    fn OnDeviceStateChanged(&self, device_id: &PCWSTR, new_state: DEVICE_STATE) -> WinResult<()> {
        if new_state == DEVICE_STATE_ACTIVE {
            self.send(MicDeviceEvent::DeviceArrived);
        } else {
            self.send(MicDeviceEvent::DeviceLost(device_id_text(device_id)));
        }
        Ok(())
    }

    fn OnDeviceAdded(&self, _device_id: &PCWSTR) -> WinResult<()> {
        self.send(MicDeviceEvent::DeviceArrived);
        Ok(())
    }

    fn OnDeviceRemoved(&self, device_id: &PCWSTR) -> WinResult<()> {
        self.send(MicDeviceEvent::DeviceLost(device_id_text(device_id)));
        Ok(())
    }

    fn OnDefaultDeviceChanged(
        &self,
        flow: EDataFlow,
        role: ERole,
        _default_device_id: &PCWSTR,
    ) -> WinResult<()> {
        if flow == eCapture && (role == eConsole || role == eCommunications) {
            self.send(MicDeviceEvent::DefaultInputChanged);
        }
        Ok(())
    }

    fn OnPropertyValueChanged(&self, _device_id: &PCWSTR, _key: &PROPERTYKEY) -> WinResult<()> {
        Ok(())
    }
}

fn device_id_text(device_id: &PCWSTR) -> Option<String> {
    if device_id.is_null() {
        return None;
    }
    unsafe { device_id.to_string() }.ok()
}

struct Registration {
    enumerator: IMMDeviceEnumerator,
    notifier: IMMNotificationClient,
}

impl Registration {
    fn register(sink: DeviceEventSink) -> Result<Self, String> {
        let enumerator: IMMDeviceEnumerator =
            unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
                .map_err(|err| format!("device enumerator unavailable: {err}"))?;
        let notifier: IMMNotificationClient = InputNotifier { sink }.into();
        unsafe { enumerator.RegisterEndpointNotificationCallback(&notifier) }
            .map_err(|err| format!("endpoint notifications unavailable: {err}"))?;
        Ok(Self {
            enumerator,
            notifier,
        })
    }
}

impl Drop for Registration {
    fn drop(&mut self) {
        let _ = unsafe {
            self.enumerator
                .UnregisterEndpointNotificationCallback(&self.notifier)
        };
    }
}

pub(super) struct Watch {
    registration: Option<Registration>,
    com_initialized: bool,
}

impl Watch {
    pub(super) fn start(sink: DeviceEventSink) -> Result<Self, String> {
        let mut watch = Self {
            registration: None,
            com_initialized: unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok(),
        };
        watch.registration = Some(Registration::register(sink)?);
        Ok(watch)
    }

    pub(super) fn follow_default_input(&mut self) {}
}

impl Drop for Watch {
    fn drop(&mut self) {
        drop(self.registration.take());
        if self.com_initialized {
            unsafe { CoUninitialize() };
        }
    }
}
