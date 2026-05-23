use std::fs::File;
use std::io::{BufWriter, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use std::time::{SystemTime, UNIX_EPOCH};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::audio::selection::select_input_device;
use crate::audio::{
    ActiveAudioProcessInfo, AudioBackend, AudioError, BackendCapabilities, CaptureFormat,
    CaptureReport, CaptureRequest, CaptureScope, CaptureTarget, InputDeviceInfo, OutputDeviceInfo,
};

use super::platform;

pub struct CpalNativeBackend;

impl CpalNativeBackend {
    pub fn new() -> Self {
        Self
    }
}

impl Default for CpalNativeBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioBackend for CpalNativeBackend {
    fn backend_name(&self) -> &'static str {
        "cpal-native"
    }

    fn capabilities(&self) -> BackendCapabilities {
        BackendCapabilities {
            system_loopback_capture: true,
            per_app_capture: platform::supports_per_app_capture(),
            note: platform::capability_note(),
        }
    }

    fn list_output_devices(&self) -> Result<Vec<OutputDeviceInfo>, AudioError> {
        let host = cpal::default_host();
        let default_name = host
            .default_output_device()
            .and_then(|d| d.name().ok())
            .unwrap_or_default();

        let mut devices = Vec::new();
        for (idx, device) in host
            .output_devices()
            .map_err(|e| AudioError::Message(format!("failed to read output devices: {e}")))?
            .enumerate()
        {
            let name = device
                .name()
                .unwrap_or_else(|_| format!("unknown-output-device-{idx}"));
            devices.push(OutputDeviceInfo {
                id: format!("cpal-output-{idx}"),
                is_default: name == default_name,
                name,
            });
        }

        Ok(devices)
    }

    fn list_input_devices(&self) -> Result<Vec<InputDeviceInfo>, AudioError> {
        list_input_devices_with_host(&cpal::default_host())
    }

    fn list_active_audio_processes(&self) -> Result<Vec<ActiveAudioProcessInfo>, AudioError> {
        platform::list_active_audio_processes()
    }

    fn capture_blocking(&self, request: &CaptureRequest) -> Result<CaptureReport, AudioError> {
        if let CaptureScope::Processes(_) = &request.scope {
            return platform::capture_processes(request);
        }

        let host = cpal::default_host();
        let inputs = list_input_devices_with_host(&host)?;
        let selected = select_input_device(
            &inputs,
            request.input_device_hint.as_deref(),
            request.prefer_loopback,
        )
        .ok_or_else(|| {
            AudioError::Message(
                "no input device found; configure a loopback-capable input first".to_string(),
            )
        })?;

        let device = find_input_device_by_name(&host, &selected.info.name)?;

        let config = device
            .default_input_config()
            .map_err(|e| AudioError::Message(format!("failed to get default input config: {e}")))?;

        let sample_rate = request.sample_rate.unwrap_or(config.sample_rate().0);
        let channels = request.channels.unwrap_or(config.channels());
        let stop_flag = request.stop_flag.clone();

        let sink = Arc::new(prepare_capture_sink(request, sample_rate, channels)?);
        let captured_samples = Arc::new(AtomicUsize::new(0));
        let stream_error = Arc::new(Mutex::new(None::<String>));

        let err_fn = |err| eprintln!("audio stream error: {err}");
        let mut stream_config: cpal::StreamConfig = config.clone().into();
        stream_config.sample_rate = cpal::SampleRate(sample_rate);
        stream_config.channels = channels;

        let stream = match config.sample_format() {
            cpal::SampleFormat::F32 => {
                let sink = Arc::clone(&sink);
                let captured_samples = Arc::clone(&captured_samples);
                let stream_error = Arc::clone(&stream_error);
                device
                    .build_input_stream(
                        &stream_config,
                        move |data: &[f32], _| {
                            write_f32_chunk(data, &sink, &captured_samples, &stream_error);
                        },
                        err_fn,
                        None,
                    )
                    .map_err(|e| {
                        AudioError::Message(format!("failed to build f32 input stream: {e}"))
                    })?
            }
            cpal::SampleFormat::I16 => {
                let sink = Arc::clone(&sink);
                let captured_samples = Arc::clone(&captured_samples);
                let stream_error = Arc::clone(&stream_error);
                device
                    .build_input_stream(
                        &stream_config,
                        move |data: &[i16], _| {
                            write_i16_chunk(data, &sink, &captured_samples, &stream_error);
                        },
                        err_fn,
                        None,
                    )
                    .map_err(|e| {
                        AudioError::Message(format!("failed to build i16 input stream: {e}"))
                    })?
            }
            cpal::SampleFormat::U16 => {
                let sink = Arc::clone(&sink);
                let captured_samples = Arc::clone(&captured_samples);
                let stream_error = Arc::clone(&stream_error);
                device
                    .build_input_stream(
                        &stream_config,
                        move |data: &[u16], _| {
                            write_u16_chunk(data, &sink, &captured_samples, &stream_error);
                        },
                        err_fn,
                        None,
                    )
                    .map_err(|e| {
                        AudioError::Message(format!("failed to build u16 input stream: {e}"))
                    })?
            }
            sample_format => {
                return Err(AudioError::Message(format!(
                    "unsupported sample format: {sample_format:?}"
                )));
            }
        };

        stream
            .play()
            .map_err(|e| AudioError::Message(format!("failed to start input stream: {e}")))?;
        let started_at_ms = now_ms();
        if let Some(duration) = request.duration_secs {
            std::thread::sleep(Duration::from_secs(duration as u64));
        } else if let Some(flag) = stop_flag {
            while !flag.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(50));
            }
        } else {
            return Err(AudioError::Message(
                "manual capture requires stop flag when duration is not set".to_string(),
            ));
        }
        drop(stream);
        let ended_at_ms = now_ms();

        let samples = captured_samples.load(Ordering::Relaxed);

        if let Some(error) = take_stream_error(&stream_error)? {
            return Err(AudioError::Message(error));
        }

        finalize_capture_sink(&sink)?;

        if samples == 0 {
            return Err(AudioError::Message(
                "captured audio is empty; check input routing or loopback device".to_string(),
            ));
        }

        Ok(CaptureReport {
            captured_samples: samples,
            sample_rate,
            channels,
            started_at_ms,
            ended_at_ms,
            selected_input_device: selected.info,
            selection_reason: selected.reason,
            matched_processes: Vec::new(),
        })
    }
}

fn list_input_devices_with_host(host: &cpal::Host) -> Result<Vec<InputDeviceInfo>, AudioError> {
    let default_name = host
        .default_input_device()
        .and_then(|d| d.name().ok())
        .unwrap_or_default();

    let mut devices = Vec::new();
    for (idx, device) in host
        .input_devices()
        .map_err(|e| AudioError::Message(format!("failed to read input devices: {e}")))?
        .enumerate()
    {
        let name = device
            .name()
            .unwrap_or_else(|_| format!("unknown-input-device-{idx}"));
        let score = crate::audio::selection::loopback_score(&name);
        devices.push(InputDeviceInfo {
            id: format!("cpal-input-{idx}"),
            is_default: name == default_name,
            is_loopback_candidate: score > 0,
            loopback_score: score,
            name,
        });
    }

    Ok(devices)
}

fn find_input_device_by_name(
    host: &cpal::Host,
    wanted_name: &str,
) -> Result<cpal::Device, AudioError> {
    host.input_devices()
        .map_err(|e| AudioError::Message(format!("failed to list input devices: {e}")))?
        .find(|device| device.name().ok().as_deref() == Some(wanted_name))
        .ok_or_else(|| {
            AudioError::Message(format!(
                "selected input device '{wanted_name}' is no longer available"
            ))
        })
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn f32_to_i16(sample: f32) -> i16 {
    let clamped = sample.clamp(-1.0, 1.0);
    (clamped * i16::MAX as f32).round() as i16
}

type SharedWavWriter = Arc<Mutex<Option<hound::WavWriter<BufWriter<File>>>>>;
type SharedStreamError = Arc<Mutex<Option<String>>>;

enum StreamingCaptureSink {
    Wav(SharedWavWriter),
    StdoutPcm,
}

fn prepare_capture_sink(
    request: &CaptureRequest,
    sample_rate: u32,
    channels: u16,
) -> Result<StreamingCaptureSink, AudioError> {
    match &request.target {
        CaptureTarget::File(path) => {
            if !matches!(request.format, CaptureFormat::Wav) {
                return Err(AudioError::Message(
                    "native backend currently supports file output in WAV format only".to_string(),
                ));
            }

            let spec = hound::WavSpec {
                channels,
                sample_rate,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            };
            let writer = hound::WavWriter::create(path, spec)
                .map_err(|e| AudioError::Message(format!("failed to create wav writer: {e}")))?;
            Ok(StreamingCaptureSink::Wav(Arc::new(Mutex::new(Some(
                writer,
            )))))
        }
        CaptureTarget::StdoutPcm => Ok(StreamingCaptureSink::StdoutPcm),
    }
}

fn finalize_capture_sink(sink: &StreamingCaptureSink) -> Result<(), AudioError> {
    match sink {
        StreamingCaptureSink::Wav(writer) => {
            let writer = writer
                .lock()
                .map_err(|_| AudioError::Message("failed to lock wav writer".to_string()))?
                .take();
            if let Some(writer) = writer {
                writer.finalize().map_err(|e| {
                    AudioError::Message(format!("failed to finalize wav file: {e}"))
                })?;
            }
        }
        StreamingCaptureSink::StdoutPcm => {
            std::io::stdout()
                .lock()
                .flush()
                .map_err(|e| AudioError::Message(format!("stdout flush failed: {e}")))?;
        }
    }
    Ok(())
}

fn write_f32_chunk(
    data: &[f32],
    sink: &StreamingCaptureSink,
    captured_samples: &AtomicUsize,
    stream_error: &SharedStreamError,
) {
    write_chunk(
        data.iter().copied(),
        data.len(),
        sink,
        captured_samples,
        stream_error,
    );
}

fn write_i16_chunk(
    data: &[i16],
    sink: &StreamingCaptureSink,
    captured_samples: &AtomicUsize,
    stream_error: &SharedStreamError,
) {
    write_chunk(
        data.iter().map(|sample| *sample as f32 / i16::MAX as f32),
        data.len(),
        sink,
        captured_samples,
        stream_error,
    );
}

fn write_u16_chunk(
    data: &[u16],
    sink: &StreamingCaptureSink,
    captured_samples: &AtomicUsize,
    stream_error: &SharedStreamError,
) {
    write_chunk(
        data.iter()
            .map(|sample| (*sample as f32 / u16::MAX as f32) * 2.0 - 1.0),
        data.len(),
        sink,
        captured_samples,
        stream_error,
    );
}

fn write_chunk<I>(
    samples: I,
    sample_count: usize,
    sink: &StreamingCaptureSink,
    captured_samples: &AtomicUsize,
    stream_error: &SharedStreamError,
) where
    I: IntoIterator<Item = f32>,
{
    if has_stream_error(stream_error) {
        return;
    }

    let write_result = match sink {
        StreamingCaptureSink::Wav(writer) => write_wav_chunk(samples, writer),
        StreamingCaptureSink::StdoutPcm => write_stdout_pcm_chunk(samples),
    };

    match write_result {
        Ok(()) => {
            captured_samples.fetch_add(sample_count, Ordering::Relaxed);
        }
        Err(error) => {
            store_stream_error(stream_error, error);
        }
    }
}

fn write_wav_chunk<I>(samples: I, writer: &SharedWavWriter) -> Result<(), String>
where
    I: IntoIterator<Item = f32>,
{
    let mut guard = writer
        .lock()
        .map_err(|_| "failed to lock wav writer".to_string())?;
    let writer = guard
        .as_mut()
        .ok_or_else(|| "wav writer already finalized".to_string())?;

    for sample in samples {
        writer
            .write_sample(f32_to_i16(sample))
            .map_err(|e| format!("failed to write wav sample: {e}"))?;
    }
    Ok(())
}

fn write_stdout_pcm_chunk<I>(samples: I) -> Result<(), String>
where
    I: IntoIterator<Item = f32>,
{
    let mut out = std::io::stdout().lock();
    for sample in samples {
        out.write_all(&f32_to_i16(sample).to_le_bytes())
            .map_err(|e| format!("stdout write failed: {e}"))?;
    }
    Ok(())
}

fn has_stream_error(stream_error: &SharedStreamError) -> bool {
    stream_error
        .lock()
        .map(|error| error.is_some())
        .unwrap_or(true)
}

fn store_stream_error(stream_error: &SharedStreamError, error: String) {
    if let Ok(mut slot) = stream_error.lock() {
        if slot.is_none() {
            *slot = Some(error);
        }
    }
}

fn take_stream_error(stream_error: &SharedStreamError) -> Result<Option<String>, AudioError> {
    stream_error
        .lock()
        .map(|mut error| error.take())
        .map_err(|_| AudioError::Message("failed to lock stream error".to_string()))
}
