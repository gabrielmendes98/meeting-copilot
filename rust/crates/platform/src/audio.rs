//! Audio capture: the replacement for `native/audio-capture/main.swift`.
//!
//! On Windows (WASAPI, through cpal) `System` is a loopback capture of the default render device
//! (what the meeting participants say) and `Microphone` the default capture device. `Both` opens
//! the two. Unlike ScreenCaptureKit, the app's own audio is not excluded (it plays none).
//!
//! Frames are delivered as the devices produce them, in the device's own rate and channel count
//! (the `copilot-ai` mixer resamples). [`AudioFrame::at`] is the capture time of the frame's first
//! sample measured from the start of the session on one clock shared by both devices (the
//! performance counter WASAPI timestamps with). While audio capture is running a silent render
//! stream keeps the output device active, because WASAPI loopback delivers no packets at all
//! while nothing plays; with it, system audio arrives as one continuous stream (as
//! ScreenCaptureKit's did), silence included.
//!
//! `start_capture` can be called from any thread: it spawns a thread that owns the streams.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use copilot_core::{AudioFrame, AudioSource, CaptureDevice};

/// Swift `CaptureError.noAudio`, Windows wording: for when a session ends without any frame.
pub const NO_AUDIO_MESSAGE: &str =
    "No audio reached the capture. Check the selected source and its Windows privacy setting.";

/// Swift `CaptureError.microphoneDenied`, Windows wording.
pub const MICROPHONE_DENIED_MESSAGE: &str =
    "Microphone access is unavailable. Allow desktop apps in Windows Settings → Privacy → Microphone.";

/// A capture timestamp further than this from the callback time is treated as bogus
/// (`abs(presentation - now) < 2` in `main.swift` `mix`).
pub const MAX_TIMESTAMP_SKEW: Duration = Duration::from_secs(2);

/// Offset of a frame's first sample from the session origin. All arguments are nanoseconds on
/// the same clock; `now_ns` is when the block reached the callback. When the device's capture
/// timestamp is plausible (not before the session started, and within [`MAX_TIMESTAMP_SKEW`] of
/// `now_ns`) it is used; otherwise the frame is assumed to have just ended (`now - duration`), as
/// `main.swift` does. Times before the origin clamp to zero.
///
/// WASAPI stamps the first packet after `Start` (device position 0) with a time from before the
/// stream started; the origin check catches that.
pub fn frame_offset(capture_ns: u128, now_ns: u128, origin_ns: u128, frames: usize, sample_rate: u32) -> Duration {
    let duration_ns = if sample_rate == 0 { 0 } else { frames as u128 * 1_000_000_000 / u128::from(sample_rate) };
    let plausible = capture_ns != 0
        && capture_ns >= origin_ns
        && capture_ns.abs_diff(now_ns) < MAX_TIMESTAMP_SKEW.as_nanos();
    let first = if plausible {
        capture_ns
    } else {
        now_ns.saturating_sub(duration_ns)
    };
    let offset = first.saturating_sub(origin_ns);
    Duration::new((offset / 1_000_000_000) as u64, (offset % 1_000_000_000) as u32)
}

/// A device opened by a capture session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceInfo {
    pub device: CaptureDevice,
    pub name: String,
    pub sample_rate: u32,
    pub channels: u16,
    pub sample_format: String,
}

/// A running capture session. [`CaptureHandle::stop`] or dropping it stops the devices; the
/// frame sender is dropped when the capture thread exits.
pub struct CaptureHandle {
    stop_tx: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
    shared: Arc<Shared>,
    devices: Vec<DeviceInfo>,
}

#[derive(Default)]
#[cfg_attr(not(windows), allow(dead_code))]
struct Shared {
    error: Mutex<Option<String>>,
    frames: AtomicU64,
}

impl CaptureHandle {
    /// Stop capturing and wait for the capture thread to finish. Idempotent.
    pub fn stop(&mut self) {
        drop(self.stop_tx.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }

    /// The devices this session opened.
    pub fn devices(&self) -> &[DeviceInfo] {
        &self.devices
    }

    /// A fatal stream error (device unplugged, audio service stopped), if one happened. Capture
    /// from that device has stopped; the app should stop the session and show this message.
    pub fn error(&self) -> Option<String> {
        self.shared.error.lock().ok().and_then(|e| e.clone())
    }

    /// Frames delivered so far (zero at the end of a session means [`NO_AUDIO_MESSAGE`]).
    pub fn frames_delivered(&self) -> u64 {
        self.shared.frames.load(Ordering::Relaxed)
    }
}

impl Drop for CaptureHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Start capturing `source`, sending every block of samples to `tx`. Returns once the devices
/// are running (or failed to start).
pub fn start_capture(source: AudioSource, tx: Sender<AudioFrame>) -> Result<CaptureHandle, String> {
    imp::start(source, tx)
}

#[cfg(windows)]
mod imp {
    use super::*;
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{FromSample, SampleFormat, SizedSample};
    use std::sync::mpsc;

    use crate::permissions::{PermissionStatus, microphone_status};

    /// Nanoseconds on the performance-counter clock, scaled exactly like cpal's WASAPI
    /// `StreamInstant`s (100 ns units, then nanoseconds).
    fn qpc_now_ns() -> u128 {
        use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
        let mut counter = 0i64;
        let mut frequency = 0i64;
        unsafe {
            let _ = QueryPerformanceCounter(&mut counter);
            let _ = QueryPerformanceFrequency(&mut frequency);
        }
        if frequency <= 0 {
            return 0;
        }
        counter as u128 * 10_000_000 / frequency as u128 * 100
    }

    pub fn start(source: AudioSource, tx: Sender<AudioFrame>) -> Result<CaptureHandle, String> {
        if source != AudioSource::System
            && matches!(microphone_status(), PermissionStatus::Denied | PermissionStatus::Restricted)
        {
            return Err(MICROPHONE_DENIED_MESSAGE.into());
        }
        let shared = Arc::new(Shared::default());
        let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<Vec<DeviceInfo>, String>>(1);
        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let thread_shared = shared.clone();
        let thread = std::thread::Builder::new()
            .name("copilot-audio-capture".into())
            .spawn(move || run(source, tx, thread_shared, ready_tx, stop_rx))
            .map_err(|e| format!("Could not start audio capture: {e}"))?;
        match ready_rx.recv() {
            Ok(Ok(devices)) => Ok(CaptureHandle { stop_tx: Some(stop_tx), thread: Some(thread), shared, devices }),
            Ok(Err(message)) => {
                let _ = thread.join();
                Err(message)
            }
            Err(_) => {
                let _ = thread.join();
                Err("Audio capture stopped unexpectedly.".into())
            }
        }
    }

    fn run(
        source: AudioSource,
        tx: Sender<AudioFrame>,
        shared: Arc<Shared>,
        ready: mpsc::SyncSender<Result<Vec<DeviceInfo>, String>>,
        stop: mpsc::Receiver<()>,
    ) {
        let opened = open_all(source, &tx, &shared);
        drop(tx);
        let (streams, devices) = match opened {
            Ok(opened) => opened,
            Err(message) => {
                let _ = ready.send(Err(message));
                return;
            }
        };
        for stream in &streams {
            if let Err(e) = stream.play() {
                let _ = ready.send(Err(format!("Could not start audio capture: {e}")));
                return;
            }
        }
        let _ = ready.send(Ok(devices));
        // Block until `stop()` / drop of the handle drops the sender.
        let _ = stop.recv();
        for stream in &streams {
            let _ = stream.pause();
        }
        drop(streams);
    }

    type Opened = (Vec<cpal::Stream>, Vec<DeviceInfo>);

    fn open_all(source: AudioSource, tx: &Sender<AudioFrame>, shared: &Arc<Shared>) -> Result<Opened, String> {
        let host = cpal::default_host();
        let origin = qpc_now_ns();
        let mut streams = Vec::new();
        let mut devices = Vec::new();
        if source != AudioSource::Microphone {
            let output = host.default_output_device().ok_or("No audio output device is available to capture.")?;
            let (stream, info) = open_input(&output, true, CaptureDevice::System, origin, tx, shared)?;
            streams.push(stream);
            devices.push(info);
            // Best effort: without it loopback is silent-gapped, which only costs continuity.
            if let Ok(keep_alive) = silent_output(&output) {
                streams.push(keep_alive);
            }
        }
        if source != AudioSource::System {
            let input = host.default_input_device().ok_or("No microphone is available. Connect one or choose System audio in Settings.")?;
            let (stream, info) = open_input(&input, false, CaptureDevice::Microphone, origin, tx, shared)?;
            streams.push(stream);
            devices.push(info);
        }
        Ok((streams, devices))
    }

    fn device_name(device: &cpal::Device) -> String {
        device.description().map(|d| d.name().to_string()).unwrap_or_else(|_| "Unknown device".into())
    }

    fn start_error(kind: CaptureDevice, error: cpal::Error) -> String {
        if kind == CaptureDevice::Microphone && error.kind() == cpal::ErrorKind::PermissionDenied {
            return MICROPHONE_DENIED_MESSAGE.into();
        }
        let what = match kind {
            CaptureDevice::System => "system audio",
            CaptureDevice::Microphone => "the microphone",
        };
        format!("Could not capture {what}: {error}")
    }

    fn open_input(
        device: &cpal::Device,
        loopback: bool,
        kind: CaptureDevice,
        origin: u128,
        tx: &Sender<AudioFrame>,
        shared: &Arc<Shared>,
    ) -> Result<(cpal::Stream, DeviceInfo), String> {
        let supported = if loopback { device.default_output_config() } else { device.default_input_config() }
            .map_err(|e| start_error(kind, e))?;
        let config = supported.config();
        let format = supported.sample_format();
        let info = DeviceInfo {
            device: kind,
            name: device_name(device),
            sample_rate: config.sample_rate,
            channels: config.channels,
            sample_format: format.to_string(),
        };
        let stream = match format {
            SampleFormat::F32 => build::<f32>(device, config, kind, origin, tx, shared),
            SampleFormat::F64 => build::<f64>(device, config, kind, origin, tx, shared),
            SampleFormat::I8 => build::<i8>(device, config, kind, origin, tx, shared),
            SampleFormat::I16 => build::<i16>(device, config, kind, origin, tx, shared),
            SampleFormat::I24 => build::<cpal::I24>(device, config, kind, origin, tx, shared),
            SampleFormat::I32 => build::<i32>(device, config, kind, origin, tx, shared),
            SampleFormat::U8 => build::<u8>(device, config, kind, origin, tx, shared),
            SampleFormat::U16 => build::<u16>(device, config, kind, origin, tx, shared),
            other => return Err(format!("Unsupported audio sample format {other}.")),
        }
        .map_err(|e| start_error(kind, e))?;
        Ok((stream, info))
    }

    fn build<T>(
        device: &cpal::Device,
        config: cpal::StreamConfig,
        kind: CaptureDevice,
        origin: u128,
        tx: &Sender<AudioFrame>,
        shared: &Arc<Shared>,
    ) -> Result<cpal::Stream, cpal::Error>
    where
        T: SizedSample,
        f32: FromSample<T>,
    {
        let tx = tx.clone();
        let rate = config.sample_rate;
        let channels = config.channels;
        let data_shared = shared.clone();
        let error_shared = shared.clone();
        device.build_input_stream(
            config,
            move |data: &[T], info: &cpal::InputCallbackInfo| {
                if data.is_empty() || channels == 0 {
                    return;
                }
                // "Now" from the performance counter directly: the stream clock's own callback
                // stamp is stale on the first packet, like its capture stamp.
                let now = qpc_now_ns();
                let frames = data.len() / usize::from(channels);
                let at = frame_offset(info.timestamp().capture.as_nanos(), now, origin, frames, rate);
                let samples = data.iter().map(|&s| s.to_sample::<f32>()).collect();
                data_shared.frames.fetch_add(1, Ordering::Relaxed);
                let _ = tx.send(AudioFrame { device: kind, sample_rate: rate, channels, samples, at });
            },
            move |error: cpal::Error| record_error(&error_shared, kind, error),
            None,
        )
    }

    fn record_error(shared: &Shared, kind: CaptureDevice, error: cpal::Error) {
        use cpal::ErrorKind::*;
        // Rerouting to a new default device, glitches and refused realtime priority are not fatal.
        if matches!(error.kind(), DeviceChanged | Xrun | RealtimeDenied) {
            return;
        }
        if let Ok(mut slot) = shared.error.lock() {
            slot.get_or_insert_with(|| start_error(kind, error));
        }
    }

    /// A render stream that plays nothing (cpal pre-fills output buffers with silence).
    fn silent_output(device: &cpal::Device) -> Result<cpal::Stream, cpal::Error> {
        let supported = device.default_output_config()?;
        device.build_output_stream_raw(
            supported.config(),
            supported.sample_format(),
            |_data: &mut cpal::Data, _info: &cpal::OutputCallbackInfo| {},
            |_error| {},
            None,
        )
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    pub fn start(_source: AudioSource, _tx: Sender<AudioFrame>) -> Result<CaptureHandle, String> {
        Err(crate::not_supported("Audio capture"))
    }
}

/// Peak absolute sample value of interleaved samples.
pub fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0f32, |peak, s| peak.max(s.abs()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u128 = 1_000_000_000;

    #[test]
    fn uses_the_device_capture_time() {
        let origin = 100 * S;
        let at = frame_offset(101 * S + 500, 101 * S + 10_000_000, origin, 480, 48_000);
        assert_eq!(at, Duration::from_nanos(1_000_000_500));
    }

    #[test]
    fn bogus_capture_time_falls_back_to_callback_minus_duration() {
        let origin = 100 * S;
        // 480 frames at 48 kHz = 10 ms.
        let expected = Duration::from_millis(1_990);
        assert_eq!(frame_offset(0, 102 * S, origin, 480, 48_000), expected);
        assert_eq!(frame_offset(50 * S, 102 * S, origin, 480, 48_000), expected);
        assert_eq!(frame_offset(105 * S, 102 * S, origin, 480, 48_000), expected);
        // Just inside the skew window is still trusted.
        assert_eq!(frame_offset(100 * S + 1, 102 * S, origin, 480, 48_000), Duration::from_nanos(1));
    }

    #[test]
    fn capture_time_before_the_origin_is_not_trusted() {
        // The first WASAPI packet: stamped before the session began, delivered 134 ms in.
        let origin = 100 * S;
        let at = frame_offset(origin - 50_000_000, origin + 134_000_000, origin, 480, 48_000);
        assert_eq!(at, Duration::from_millis(124));
    }

    #[test]
    fn times_before_the_origin_clamp_to_zero() {
        assert_eq!(frame_offset(99 * S, 99 * S, 100 * S, 480, 48_000), Duration::ZERO);
        assert_eq!(frame_offset(0, 0, 100 * S, 480, 0), Duration::ZERO);
    }

    #[test]
    fn consecutive_blocks_line_up() {
        // Two 10 ms blocks captured back to back stay back to back on the session timeline.
        let origin = 7 * S;
        let first = frame_offset(8 * S, 8 * S + 12_000_000, origin, 441, 44_100);
        let second = frame_offset(8 * S + 10_000_000, 8 * S + 22_000_000, origin, 441, 44_100);
        assert_eq!(second - first, copilot_core::samples_to_duration(441, 44_100));
    }

    #[test]
    fn peak_is_absolute() {
        assert_eq!(peak(&[0.1, -0.7, 0.3]), 0.7);
        assert_eq!(peak(&[]), 0.0);
    }
}
