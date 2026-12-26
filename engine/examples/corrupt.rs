//! Damages sample files at random and runs them through the parsers, each batch in its own
//! process: `cargo run --example corrupt -- seconds file...`. Any crash or hang fails.

use clipcraft_engine::media::{VideoDecoder, cache_audio, probe};
use clipcraft_engine::model::Project;
use std::process::Command;
use std::time::{Duration, Instant};

struct Random(u64);
impl Random {
    fn next(&mut self, below: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % below.max(1) as u64) as usize
    }
}

fn one(source: &str, seed: u64) {
    let mut r = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut data = std::fs::read(source).unwrap();
    // Headers matter most, so half the damage goes to either end of the file.
    for _ in 0..1 + r.next(40) {
        let n = data.len();
        let at = match r.next(4) {
            0 => r.next(n.min(4096)),
            1 => n - 1 - r.next(n.min(4096)),
            _ => r.next(n),
        };
        data[at] = [0, 0xff, 0x7f, 0x80, r.next(256) as u8][r.next(5)];
    }
    if r.next(8) == 0 {
        data.truncate(1 + r.next(data.len()));
    }
    if source.ends_with(".json") {
        if let Ok(p) = serde_json::from_slice::<Project>(&data) {
            let _ = p.validate();
        }
        return;
    }
    let dir = std::env::temp_dir().join(format!("corrupt-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(std::path::Path::new(source).file_name().unwrap());
    std::fs::write(&path, data).unwrap();
    if let Ok(a) = probe(&path.to_string_lossy()) {
        if let Ok(mut d) = VideoDecoder::open(&a.path, 160, 90) {
            for t in [0, a.duration / 2, a.duration, 0] {
                let _ = d.frame_at(t);
            }
        }
        let _ = cache_audio(&a, &dir);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ffmpeg_next::init().unwrap();
    ffmpeg_next::log::set_level(ffmpeg_next::log::Level::Quiet);
    if args[0] == "batch" {
        // A crash in a process of its own would go unnoticed.
        clipcraft_engine::reader::stay_here();
        let first: u64 = args[2].parse().unwrap();
        (first..first + 20).for_each(|seed| one(&args[1], seed));
        return;
    }
    let until = Instant::now() + Duration::from_secs(args[0].parse().expect("seconds"));
    let (mut seed, mut bad) = (0, 0);
    while Instant::now() < until {
        for f in &args[1..] {
            let mut child =
                Command::new(std::env::current_exe().unwrap()).args(["batch", f, &seed.to_string()]).spawn().unwrap();
            let began = Instant::now();
            let failed = loop {
                match child.try_wait().unwrap() {
                    Some(s) => break (!s.success()).then(|| s.to_string()),
                    None if began.elapsed() > Duration::from_secs(60) => {
                        let _ = child.kill();
                        break Some("hang".into());
                    }
                    None => std::thread::sleep(Duration::from_millis(5)),
                }
            };
            if let Some(why) = failed {
                bad += 1;
                println!("{f} seeds {seed}..{}: {why}", seed + 20);
            }
        }
        seed += 20;
    }
    println!("{} damaged versions of each file, {bad} bad batches", seed);
    std::process::exit((bad > 0) as i32);
}
