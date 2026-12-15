pub mod aec;
pub mod asr;
pub mod audio_processing;
#[cfg(feature = "diarization")]
pub mod diarization;
pub mod download;
pub mod mic_recovery;
pub mod output_route;
pub mod pipeline;
pub mod reference_gate;
pub mod transcriber;
pub mod vad;
#[cfg(feature = "vocab-boost")]
pub mod vocab;

mod mic_input;
pub use mic_input::{build_mic_input_stream, default_input_id, open_default_input, OpenedMic};

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
mod loopback_binder;
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
mod loopback_mix;
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
mod loopback_repair;

#[cfg(target_os = "windows")]
mod system_loopback;
#[cfg(target_os = "windows")]
pub use system_loopback::{build_system_output_stream_streaming, LoopbackCapture as RUHear};

#[cfg(target_os = "macos")]
mod process_tap;
#[cfg(target_os = "macos")]
pub use process_tap::{build_system_output_stream_streaming, ProcessTapCapture as RUHear};
#[cfg(target_os = "macos")]
pub mod system_audio_access;
