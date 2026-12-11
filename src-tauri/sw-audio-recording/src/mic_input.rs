use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, InputCallbackInfo, SampleFormat, SizedSample, StreamConfig, StreamError};

type MicResult<T> = Result<T, Box<dyn std::error::Error>>;

const TARGET_SAMPLE_RATE: f32 = 16000.0;

pub struct OpenedMic {
    pub stream: cpal::Stream,
    pub device_id: Option<String>,
}

pub fn build_mic_input_stream(
    on_mic_data: impl FnMut(Vec<i16>) + Send + 'static,
) -> MicResult<cpal::Stream> {
    let device = default_input()?;
    build_input_stream(&device, on_mic_data, |err: StreamError| {
        log::error!("mic input stream error: {}", err);
    })
}

pub fn open_default_input(
    on_mic_data: impl FnMut(Vec<i16>) + Send + 'static,
    on_error: impl FnMut(StreamError) + Send + 'static,
) -> MicResult<OpenedMic> {
    let device = default_input()?;
    let stream = build_input_stream(&device, on_mic_data, on_error)?;
    Ok(OpenedMic {
        stream,
        device_id: device_id(&device),
    })
}

pub fn default_input_id() -> Option<String> {
    cpal::default_host()
        .default_input_device()
        .as_ref()
        .and_then(device_id)
}

fn default_input() -> MicResult<Device> {
    Ok(cpal::default_host()
        .default_input_device()
        .ok_or("no microphone input device available")?)
}

fn device_id(device: &Device) -> Option<String> {
    device.id().ok().map(|id| id.1)
}

fn build_input_stream(
    device: &Device,
    on_mic_data: impl FnMut(Vec<i16>) + Send + 'static,
    on_error: impl FnMut(StreamError) + Send + 'static,
) -> MicResult<cpal::Stream> {
    let supported_config = device.default_input_config()?;
    let sample_rate = supported_config.sample_rate() as f32;
    let shape = Downmix {
        channels: supported_config.channels() as usize,
        ratio: sample_rate / TARGET_SAMPLE_RATE,
    };
    let sample_format = supported_config.sample_format();
    let config: StreamConfig = supported_config.into();

    let stream = match sample_format {
        SampleFormat::F32 => {
            build_downmixed::<f32>(device, &config, shape, |v| v, on_mic_data, on_error)?
        }
        SampleFormat::I16 => build_downmixed::<i16>(
            device,
            &config,
            shape,
            |v: i16| v as f32 / i16::MAX as f32,
            on_mic_data,
            on_error,
        )?,
        SampleFormat::I32 => build_downmixed::<i32>(
            device,
            &config,
            shape,
            |v: i32| v as f32 / i32::MAX as f32,
            on_mic_data,
            on_error,
        )?,
        SampleFormat::U16 => build_downmixed::<u16>(
            device,
            &config,
            shape,
            |v: u16| (v as f32 - 32768.0) / 32768.0,
            on_mic_data,
            on_error,
        )?,
        unsupported => {
            return Err(format!("unsupported mic sample format: {:?}", unsupported).into());
        }
    };

    stream.play()?;

    Ok(stream)
}

#[derive(Clone, Copy)]
struct Downmix {
    channels: usize,
    ratio: f32,
}

fn build_downmixed<T: SizedSample + 'static>(
    device: &Device,
    config: &StreamConfig,
    shape: Downmix,
    to_unit: fn(T) -> f32,
    mut on_mic_data: impl FnMut(Vec<i16>) + Send + 'static,
    on_error: impl FnMut(StreamError) + Send + 'static,
) -> Result<cpal::Stream, cpal::BuildStreamError> {
    device.build_input_stream(
        config,
        move |data: &[T], _: &InputCallbackInfo| {
            let converted = downmix(data, shape, to_unit);
            if !converted.is_empty() {
                on_mic_data(converted);
            }
        },
        on_error,
        None,
    )
}

fn downmix<T: Copy>(data: &[T], shape: Downmix, to_unit: fn(T) -> f32) -> Vec<i16> {
    let Downmix { channels, ratio } = shape;
    let samples_per_channel = data.len() / channels;
    let mut converted = Vec::new();

    let mut i = 0.0_f32;
    while i < samples_per_channel as f32 {
        let idx = i as usize;
        if idx < samples_per_channel {
            let mut mixed: f32 = 0.0;
            for ch in 0..channels {
                let pos = idx * channels + ch;
                if pos < data.len() {
                    mixed += to_unit(data[pos]);
                }
            }
            mixed /= channels as f32;
            let sample_i16 = (mixed.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
            converted.push(sample_i16);
        }
        i += ratio;
    }

    converted
}

#[cfg(test)]
mod tests {
    use super::*;

    fn i16_unit(v: i16) -> f32 {
        v as f32 / i16::MAX as f32
    }

    #[test]
    fn stereo_frames_are_averaged_into_one_channel() {
        let shape = Downmix {
            channels: 2,
            ratio: 1.0,
        };
        let converted = downmix(&[i16::MAX, 0, 1000, 3000], shape, i16_unit);
        assert_eq!(converted.len(), 2);
        assert!((converted[0] as i32 - i16::MAX as i32 / 2).abs() <= 1);
        assert!((converted[1] as i32 - 2000).abs() <= 1);
    }

    #[test]
    fn a_48k_input_keeps_every_third_frame_for_16k() {
        let shape = Downmix {
            channels: 1,
            ratio: 3.0,
        };
        let data: Vec<i16> = (0..9).map(|v| v * 100).collect();
        let converted = downmix(&data, shape, i16_unit);
        assert_eq!(converted.len(), 3);
        assert!((converted[1] as i32 - 300).abs() <= 1);
    }

    #[test]
    fn unsigned_silence_maps_to_zero() {
        let shape = Downmix {
            channels: 1,
            ratio: 1.0,
        };
        let converted = downmix(&[32768u16; 4], shape, |v: u16| {
            (v as f32 - 32768.0) / 32768.0
        });
        assert_eq!(converted, vec![0; 4]);
    }

    #[test]
    fn float_samples_beyond_full_scale_are_clamped() {
        let shape = Downmix {
            channels: 1,
            ratio: 1.0,
        };
        let converted = downmix(&[2.0f32, -2.0], shape, |v: f32| v);
        assert_eq!(converted, vec![i16::MAX, -i16::MAX]);
    }
}
