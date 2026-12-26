//! Voice-over: microphone to a WAV file, lined up with what was playing.

use crate::model::*;
use crate::player::Shared;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SizedSample};
use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

/// Two hours of stereo at 48 kHz stays well inside what a WAV header can describe.
const MAX_SECONDS: u64 = 2 * 3600;

#[derive(Default)]
struct Meter {
    /// Timeline time of the first kept sample; negative until there is one.
    at: AtomicI64,
    frames: AtomicU64,
    /// Loudest recent sample, 0..1, as bits.
    level: AtomicU32,
    lost: AtomicBool,
}

pub struct Recording {
    stream: cpal::Stream,
    meter: Arc<Meter>,
    writer: std::thread::JoinHandle<Result<(), String>>,
    pub path: PathBuf,
    rate: u32,
}

fn listen<T>(
    device: &cpal::Device, config: cpal::StreamConfig, shared: Arc<Shared>, meter: Arc<Meter>, to: Sender<Vec<i16>>, with_film: bool,
) -> Result<cpal::Stream, cpal::Error>
where
    T: SizedSample,
    i16: FromSample<T>,
{
    let channels = config.channels as usize;
    let (rate, lost) = (config.sample_rate as u64, meter.clone());
    device.build_input_stream(
        config,
        move |data: &[T], info: &cpal::InputCallbackInfo| {
            if meter.at.load(SeqCst) < 0 {
                // With a film, wait until it moves so that both start together.
                let Some(now) = shared.heard(with_film) else { return };
                let ts = info.timestamp();
                let late = ts.callback.duration_since(ts.capture).as_secs_f64().min(0.5);
                meter.at.store((now - from_seconds(late)).max(0), SeqCst);
            }
            if meter.frames.load(SeqCst) > MAX_SECONDS * rate {
                return;
            }
            // One channel: a voice has no sides, and phones often fill only one of two.
            let mono: Vec<i16> = data
                .chunks_exact(channels)
                .map(|f| f.iter().map(|s| i16::from_sample(*s)).max_by_key(|s| s.unsigned_abs()).unwrap_or(0))
                .collect();
            let loud = mono.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0) as f32 / 32768.0;
            let old = f32::from_bits(meter.level.load(SeqCst));
            meter.level.store(loud.max(old * 0.8).to_bits(), SeqCst);
            meter.frames.fetch_add(mono.len() as u64, SeqCst);
            let _ = to.send(mono);
        },
        move |_| lost.lost.store(true, SeqCst),
        None,
    )
}

pub fn header(rate: u32, channels: u16, bytes: u32) -> Vec<u8> {
    header_of(rate, channels, 2, bytes)
}

/// `deep` is how many bytes one number has.
pub fn header_of(rate: u32, channels: u16, deep: u16, bytes: u32) -> Vec<u8> {
    let mut h = Vec::with_capacity(44);
    h.extend(b"RIFF");
    h.extend((bytes + 36).to_le_bytes());
    h.extend(b"WAVEfmt ");
    h.extend(16u32.to_le_bytes());
    h.extend(1u16.to_le_bytes());
    h.extend(channels.to_le_bytes());
    h.extend(rate.to_le_bytes());
    h.extend((rate * (channels * deep) as u32).to_le_bytes());
    h.extend((channels * deep).to_le_bytes());
    h.extend((deep * 8).to_le_bytes());
    h.extend(b"data");
    h.extend(bytes.to_le_bytes());
    h
}

fn write(path: PathBuf, rate: u32, from: Receiver<Vec<i16>>) -> Result<(), String> {
    let e = |e: std::io::Error| format!("cannot save the recording: {e}");
    let mut f = BufWriter::new(File::create(path).map_err(e)?);
    f.write_all(&header(rate, 1, 0)).map_err(e)?;
    let mut bytes = 0u32;
    for part in from {
        f.write_all(bytemuck::cast_slice(&part)).map_err(e)?;
        bytes += part.len() as u32 * 2;
    }
    f.seek(SeekFrom::Start(0)).map_err(e)?;
    f.write_all(&header(rate, 1, bytes)).map_err(e)?;
    f.into_inner().map_err(|x| x.to_string())?.sync_all().map_err(e)
}

impl Recording {
    /// `with_film`: line up with playback, which the caller starts next.
    pub fn start(path: PathBuf, shared: Arc<Shared>, with_film: bool) -> Result<Self, String> {
        let device = cpal::default_host().default_input_device().ok_or("no microphone was found")?;
        let e = |e: cpal::Error| format!("the microphone could not be used: {e}");
        let supported = device.default_input_config().map_err(e)?;
        let format = supported.sample_format();
        let meter = Arc::new(Meter { at: AtomicI64::new(-1), ..Default::default() });
        let config = supported.config();
        let rate = config.sample_rate;
        let (tx, rx) = channel();
        let (d, m) = (&device, meter.clone());
        let stream = match format {
            cpal::SampleFormat::F32 => listen::<f32>(d, config, shared, m, tx, with_film),
            cpal::SampleFormat::I16 => listen::<i16>(d, config, shared, m, tx, with_film),
            cpal::SampleFormat::I32 => listen::<i32>(d, config, shared, m, tx, with_film),
            cpal::SampleFormat::U8 => listen::<u8>(d, config, shared, m, tx, with_film),
            cpal::SampleFormat::U16 => listen::<u16>(d, config, shared, m, tx, with_film),
            _ => return Err("this microphone's format is not supported".into()),
        }
        .map_err(e)?;
        let to = path.clone();
        let writer = std::thread::spawn(move || write(to, rate, rx));
        stream.play().map_err(e)?;
        Ok(Recording { stream, meter, writer, path, rate })
    }

    /// Seconds recorded, level 0..1, and whether the microphone went away.
    pub fn status(&self) -> (f64, f32, bool) {
        let m = &self.meter;
        (m.frames.load(SeqCst) as f64 / self.rate as f64, f32::from_bits(m.level.load(SeqCst)), m.lost.load(SeqCst))
    }

    /// Finishes the file. Returns where on the timeline it belongs.
    pub fn stop(self) -> Result<Time, String> {
        let _ = self.stream.pause();
        drop(self.stream); // Ends the writer's channel.
        self.writer.join().map_err(|_| "the recording could not be saved".to_string())??;
        match self.meter.at.load(SeqCst) {
            t if t >= 0 && self.meter.frames.load(SeqCst) > 0 => Ok(t),
            _ => Err("nothing was recorded".into()),
        }
    }
}

/// Only one at a time.
pub type Recorder = Mutex<Option<Recording>>;
