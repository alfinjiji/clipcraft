//! Takes voices and music apart, with a small network built into the library.
//! `models/fetch.sh` downloads it before building; without it `available` says no.

use crate::media::Pcm;
use rustfft::{FftPlanner, num_complex::Complex};
use std::collections::HashMap;
use std::io::Write;
use std::path::Path;
use std::sync::{Arc, OnceLock};
use tract_onnx::pb;
use tract_onnx::prelude::*;
use tract_onnx::tract_hir::internal::{Framework, f16};
use tract_onnx::tract_hir::internal::TractErrorContext;

#[cfg(split)]
static MODEL: &[u8] = include_bytes!("../models/voice.onnx");
#[cfg(not(split))]
static MODEL: &[u8] = &[];

/// The network was taught with windows of 4096 samples at 44.1 kHz; this is as long at 48 kHz.
const WINDOW: usize = 4460;
const HOP: usize = WINDOW / 4;
/// What the network looks at in one go: moments, and pitches from the lowest.
const MOMENTS: usize = 512;
const PITCHES: usize = 1024;
/// Moments at each end that are only there to be looked at.
const EDGE: usize = 32;
const STEP: usize = MOMENTS - 2 * EDGE;

pub fn available() -> bool {
    !MODEL.is_empty()
}

/// What the sound of an asset is called when only `keep` ("voice" or "music") is left.
pub fn name(asset: &str, keep: &str) -> String {
    format!("{asset}.only_{keep}")
}

/// Only the layers themselves, in full precision. The file also works out paddings and
/// swaps axes around them, in ways the library that runs it does not know.
fn plain(mut m: pb::ModelProto) -> Option<pb::ModelProto> {
    let g = m.graph.as_mut()?;
    let half = pb::tensor_proto::DataType::Float16 as i32;
    for t in g.initializer.iter_mut().filter(|t| t.data_type == half) {
        let one = |b: &[u8]| f16::from_le_bytes([b[0], b[1]]).to_f32().to_le_bytes();
        t.raw_data = t.raw_data.chunks_exact(2).flat_map(one).collect();
        t.data_type = pb::tensor_proto::DataType::Float as i32;
    }
    let mut same: HashMap<String, String> = HashMap::new();
    let mut nodes = vec![];
    for mut n in std::mem::take(&mut g.node) {
        let axis = n.attribute.iter().find(|a| a.name == "axis").map(|a| a.i);
        match n.op_type.as_str() {
            "Pad" | "Slice" | "Transpose" | "Cast" => {
                same.insert(n.output.first()?.clone(), n.input.first()?.clone());
                continue;
            }
            "Conv" | "ConvTranspose" | "BatchNormalization" | "Relu" | "LeakyRelu" | "Sigmoid" | "Identity" => {}
            "Concat" if axis == Some(1) => {}
            _ => continue,
        }
        // One before and two behind, which the file adds or cuts off by itself.
        let twice = n.attribute.iter().any(|a| a.name == "strides" && a.ints == [2, 2]);
        if let Some(a) = n.attribute.iter_mut().find(|a| a.name == "pads" && twice) {
            a.ints = vec![1, 1, 2, 2];
        }
        nodes.push(n);
    }
    for i in nodes.iter_mut().flat_map(|n| &mut n.input) {
        // Never round in circles, whatever the file says.
        for _ in 0..same.len() {
            let Some(x) = same.get(i) else { break };
            *i = x.clone();
        }
    }
    let last = nodes.iter().find(|n| n.op_type == "Sigmoid")?.output.first()?.clone();
    g.node = nodes;
    g.value_info.clear();
    g.output.truncate(1);
    g.output.first_mut()?.name = last;
    Some(m)
}

fn network() -> Result<&'static Arc<TypedSimplePlan>, String> {
    static NET: OnceLock<Result<Arc<TypedSimplePlan>, String>> = OnceLock::new();
    NET.get_or_init(|| {
        let onnx = tract_onnx::onnx();
        onnx.proto_model_for_read(&mut &MODEL[..])
            .and_then(|m| plain(m).context("not the expected file"))
            .and_then(|m| onnx.model_for_proto_model(&m))
            .and_then(|m| m.with_input_fact(0, f32::fact([1, 2, MOMENTS, PITCHES]).into()))
            .and_then(|m| m.with_output_fact(0, Default::default()))
            .and_then(|m| m.into_optimized())
            .and_then(|m| m.into_runnable())
            .map_err(|e| format!("cannot start taking voices apart: {e:#}"))
    })
    .as_ref()
    .map_err(|e| e.clone())
}

/// How much of each pitch at each moment is voice, for left and right.
fn voice(loud: &[f32]) -> Result<Vec<f32>, String> {
    let e = |e: TractError| format!("cannot take voices apart: {e}");
    let x = Tensor::from_shape(&[1, 2, MOMENTS, PITCHES], loud).map_err(e)?;
    let out = network()?.run(tvec!(x.into())).map_err(e)?;
    let out = out[0].clone().into_tensor();
    Ok(out.try_as_plain_ram().map_err(e)?.as_slice::<f32>().map_err(e)?.iter().map(|v| v * v).collect())
}

/// Writes the voices and the rest of a sound to two files. The two add up to the sound.
/// Answers false if it was stopped, and then nothing is written.
pub fn cache(pcm: &Pcm, to: [&Path; 2], stop: &dyn Fn() -> bool) -> Result<bool, String> {
    let e = |e: std::io::Error| format!("cannot write the cache: {e}");
    if to.iter().all(|t| t.exists()) {
        return Ok(true);
    }
    let src = pcm.samples();
    let tmp = to.map(|t| t.with_extension("tmp"));
    let mut files = vec![];
    for t in &tmp {
        files.push(std::io::BufWriter::new(std::fs::File::create(t).map_err(e)?));
    }
    let mut plans = FftPlanner::<f32>::new();
    let (there, back) = (plans.plan_fft_forward(WINDOW), plans.plan_fft_inverse(WINDOW));
    let curve: Vec<f32> = (0..WINDOW).map(|i| 0.5 - 0.5 * (i as f32 / WINDOW as f32 * std::f32::consts::TAU).cos()).collect();
    // Four windows overlap everywhere; their squares add up to 1.5.
    let scale = 1.0 / (1.5 * WINDOW as f32);
    // Moment `m` is the window that ends one hop after sample `m * HOP`.
    let first = |m: i64| (m + 1) * HOP as i64 - WINDOW as i64;
    let last = src.len().div_ceil(HOP) + 3;
    let mut sum = vec![[0f32; 2]; WINDOW + STEP * HOP];
    let mut done = false;
    for part in 0..last.div_ceil(STEP) {
        if stop() {
            done = true;
            break;
        }
        let from = (part * STEP) as i64 - EDGE as i64;
        // Left and right travel as the two halves of one complex number.
        let mut waves = vec![Complex::<f32>::default(); MOMENTS * WINDOW];
        for (m, w) in waves.chunks_exact_mut(WINDOW).enumerate() {
            let at = first(from + m as i64);
            for (i, (w, c)) in w.iter_mut().zip(&curve).enumerate() {
                if let Some(s) = usize::try_from(at + i as i64).ok().and_then(|i| src.get(i)) {
                    *w = Complex::new(s[0] as f32, s[1] as f32) * *c / 32768.0;
                }
            }
            there.process(w);
        }
        let mut loud = vec![0f32; 2 * MOMENTS * PITCHES];
        let (left, right) = loud.split_at_mut(MOMENTS * PITCHES);
        let sides = |w: &[Complex<f32>], k: usize| {
            let (a, b) = (w[k], w[(WINDOW - k) % WINDOW].conj());
            ((a + b) / 2.0, (a - b) / Complex::new(0.0, 2.0))
        };
        for (m, w) in waves.chunks_exact(WINDOW).enumerate() {
            for k in 0..PITCHES {
                let (l, r) = sides(w, k);
                let scale = 4096.0 / WINDOW as f32;
                left[m * PITCHES + k] = l.norm() * scale;
                right[m * PITCHES + k] = r.norm() * scale;
            }
        }
        let share = if loud.iter().all(|v| *v < 1e-3) { vec![0.0; loud.len()] } else { voice(&loud)? };
        for m in EDGE..MOMENTS - EDGE {
            let w = &mut waves[m * WINDOW..][..WINDOW];
            let rows = [0, 1].map(|side| &share[(side * MOMENTS + m) * PITCHES..][..PITCHES]);
            // Above what the network hears, voices are taken to be as strong as just below.
            let above = rows.map(|r| r[PITCHES - 64..].iter().sum::<f32>() / 64.0);
            for k in 0..=WINDOW / 2 {
                let (l, r) = sides(w, k);
                let gain = |side: usize| if k < PITCHES { rows[side][k] } else { above[side] };
                let (l, r) = (l * gain(0), r * gain(1));
                let i = Complex::new(0.0, 1.0);
                w[k] = l + r * i;
                if k > 0 && k < WINDOW - k {
                    w[WINDOW - k] = l.conj() + r.conj() * i;
                }
            }
            back.process(w);
            let at = (m - EDGE) * HOP;
            for ((s, w), c) in sum[at..].iter_mut().zip(w.iter()).zip(&curve) {
                s[0] += w.re * c * scale;
                s[1] += w.im * c * scale;
            }
        }
        let at = first((part * STEP) as i64);
        for (i, v) in sum[..STEP * HOP].iter().enumerate() {
            let Some(s) = usize::try_from(at + i as i64).ok().and_then(|i| src.get(i)) else { continue };
            let voice = v.map(|v| (v * 32768.0).round().clamp(-32768.0, 32767.0) as i16);
            let rest = [0, 1].map(|c| s[c].saturating_sub(voice[c]));
            files[0].write_all(bytemuck::bytes_of(&voice)).map_err(e)?;
            files[1].write_all(bytemuck::bytes_of(&rest)).map_err(e)?;
        }
        sum.copy_within(STEP * HOP.., 0);
        sum[WINDOW..].fill([0.0; 2]);
    }
    if done {
        tmp.iter().for_each(|t| drop(std::fs::remove_file(t)));
        return Ok(false);
    }
    for (f, (tmp, to)) in files.into_iter().zip(tmp.iter().zip(to)) {
        f.into_inner().map_err(|x| x.to_string())?.sync_all().map_err(e)?;
        std::fs::rename(tmp, to).map_err(e)?;
    }
    Ok(true)
}

#[cfg(all(test, split))]
mod tests {
    use super::*;
    use crate::media::RATE;

    #[test]
    fn a_voice_leaves_the_music() {
        let dir = std::env::temp_dir().join(format!("clipcraft-split-{}", crate::model::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let spoken = dir.join("v.wav");
        let text = "The boat left the harbour before the sun came up, and nobody on the shore had seen who was steering it.";
        assert!(std::process::Command::new("espeak-ng").args(["-s", "150", "-w"]).arg(&spoken).arg(text).status().unwrap().success());
        let mut a = crate::media::probe(&spoken.to_string_lossy()).unwrap();
        a.id = "v".into();
        crate::media::cache_audio(&a, &dir).unwrap();
        let speech = Pcm::load(&crate::media::pcm_path(&dir, "v")).unwrap();
        let seconds = 14;
        let music = crate::music::make("neon", seconds as f32);
        let mut all = vec![[0i16; 2]; RATE as usize * seconds + 777];
        let mut voice = all.clone();
        for (i, s) in all.iter_mut().enumerate() {
            voice[i] = speech.samples().get(i).map_or([0; 2], |s| s.map(|v| (v as f32 * 0.8) as i16));
            let m = music.get(i).copied().unwrap_or_default();
            *s = [0, 1].map(|c| (voice[i][c] as f32 + m[c] as f32 * 0.6) as i16);
        }
        let (v, m) = (dir.join("a.pcm"), dir.join("b.pcm"));
        let all = Pcm::made(all);
        assert!(!cache(&all, [&v, &m], &|| true).unwrap() && !v.exists() && !m.exists());
        let clock = std::time::Instant::now();
        assert!(cache(&all, [&v, &m], &|| false).unwrap());
        eprintln!("{:?} for {seconds} s", clock.elapsed());
        let (v, m) = (Pcm::load(&v).unwrap(), Pcm::load(&m).unwrap());
        assert_eq!((v.samples().len(), m.samples().len()), (all.samples().len(), all.samples().len()));
        // Together they are the sound again.
        let near = |i: usize, c: usize| (v.samples()[i][c] as i32 + m.samples()[i][c] as i32 - all.samples()[i][c] as i32).abs() <= 1;
        assert!((0..all.samples().len()).all(|i| near(i, 0) && near(i, 1)));
        let far = |x: &[[i16; 2]]| -> f64 { x.iter().zip(&voice).map(|(a, b)| (a[0] as f64 - b[0] as f64).powi(2)).sum() };
        let gain = 10.0 * (far(all.samples()) / far(v.samples())).log10();
        eprintln!("{gain:.1} dB");
        assert!(gain > 10.0, "{gain}");
        drop((v, m, speech)); // Windows keeps files that are in use.
        std::fs::remove_dir_all(dir).unwrap();
    }
}
