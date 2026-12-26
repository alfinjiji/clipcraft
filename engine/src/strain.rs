//! How much the machine can take: whether it is hot or short of memory. The preview gets smaller
//! and less is kept ready before the system slows everything down or ends the app.

use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Nothing to worry about, some, or much.
pub type Level = u8;

struct Now {
    heat: Level,
    memory: Level,
    /// The system itself asked for memory, until then.
    asked: Option<Instant>,
    looked: Option<Instant>,
}
static NOW: Mutex<Now> = Mutex::new(Now { heat: 0, memory: 0, asked: None, looked: None });

/// Free and all memory in bytes, from what Linux and Android say about it.
fn parse(text: &str) -> Option<(u64, u64)> {
    let find = |name: &str| {
        let line = text.lines().find(|l| l.starts_with(name))?;
        line.split_whitespace().nth(1)?.parse::<u64>().ok()?.checked_mul(1024)
    };
    Some((find("MemAvailable:")?, find("MemTotal:")?))
}

fn shortage(free: u64, all: u64) -> Level {
    const MB: u64 = 1 << 20;
    match free {
        f if f < (all / 14).min(500 * MB) => 2,
        f if f < (all / 7).min(1000 * MB) => 1,
        _ => 0,
    }
}

/// Heat as the system tells it.
pub fn heat(level: Level) {
    NOW.lock().unwrap().heat = level.min(2);
}
pub fn hot() -> bool {
    NOW.lock().unwrap().heat > 1
}
/// The system wants memory back.
pub fn give_back() {
    NOW.lock().unwrap().asked = Some(Instant::now() + Duration::from_secs(20));
}

pub fn memory() -> Level {
    let mut n = NOW.lock().unwrap();
    if n.looked.is_none_or(|l| l.elapsed() > Duration::from_secs(2)) {
        n.looked = Some(Instant::now());
        let text = if cfg!(any(target_os = "linux", target_os = "android")) { std::fs::read_to_string("/proc/meminfo").ok() } else { None };
        n.memory = text.and_then(|t| parse(&t)).map_or(0, |(free, all)| shortage(free, all));
    }
    if n.asked.is_some_and(|a| a > Instant::now()) { 2 } else { n.memory }
}

pub fn level() -> Level {
    memory().max(NOW.lock().unwrap().heat)
}

/// What to keep of something of which there is plenty in good times.
pub fn share(most: usize) -> usize {
    (most >> memory()).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn little_memory_is_noticed() {
        let text = "MemTotal:        5800000 kB\\nMemFree:          100000 kB\\nMemAvailable:    2000000 kB\\n".replace("\\n", "\n");
        let (free, all) = parse(&text).unwrap();
        assert_eq!((free, all), (2_000_000 * 1024, 5_800_000 * 1024));
        assert_eq!(shortage(free, all), 0);
        assert_eq!(shortage(700 << 20, all), 1);
        assert_eq!(shortage(300 << 20, all), 2);
        // Plenty on a large machine, however small its part of the whole.
        assert_eq!(shortage(2000 << 20, 64 << 30), 0);
        assert!(parse("MemTotal: x kB").is_none() && parse("").is_none());
    }
}
