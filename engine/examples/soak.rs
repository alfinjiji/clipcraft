//! Uses the engine at random like a very busy person: `cargo run --example soak -- seconds file...`.
//! Prints the memory in use as it goes. A crash, a command that hangs or memory that keeps growing fails.

use clipcraft_engine::api::Engine;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const SECOND: i64 = 705_600_000;

fn megabytes() -> usize {
    let s = std::fs::read_to_string("/proc/self/statm").unwrap_or_default();
    s.split(' ').nth(1).and_then(|p| p.parse::<usize>().ok()).unwrap_or(0) * 4096 / 1_000_000
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let long = Duration::from_secs(args[0].parse().expect("seconds"));
    let dir = std::env::temp_dir().join(format!("soak-{}", std::process::id()));
    let engine = Engine::new(dir.join("data"), dir.join("cache")).unwrap();
    let (mut slowest, mut last) = ((Duration::ZERO, String::new()), Value::Null);
    let (mut seed, mut done, mut refused) = (0x9E37_79B9_7F4A_7C15u64, 0, 0);
    let mut random = |below: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % below.max(1) as u64) as usize
    };
    let mut call = |c: Value| -> Value {
        let begin = Instant::now();
        let r: Value = serde_json::from_str(&engine.call(&c.to_string())).unwrap();
        let took = begin.elapsed();
        if took > slowest.0 {
            slowest = (took, c.to_string());
        }
        assert!(took < Duration::from_secs(20), "{c} took {took:?}");
        done += 1;
        refused += r["error"].is_string() as u32;
        r["ok"].clone()
    };
    let paths: Vec<String> = args[1..].iter().map(|p| std::fs::canonicalize(p).unwrap().to_string_lossy().into()).collect();
    let options = call(json!({ "cmd": "options" }));
    let start = Instant::now();
    let (mut early, mut tick, mut round) = (0, 0, 0);
    while start.elapsed() < long {
        // One sitting: a project is made, worked on for a while, and thrown away.
        round += 1;
        let made = call(json!({ "cmd": "create", "name": "Soak", "width": 640, "height": 360, "fps": 30 }));
        let id = made["project"]["id"].clone();
        call(json!({ "cmd": "import", "paths": paths }));
        let begin = Instant::now();
        while begin.elapsed() < Duration::from_secs(20).min(long / 4) {
            let state = call(json!({ "cmd": "state" }));
            let p = &state["project"];
            let clips: Vec<&Value> = p["tracks"].as_array().unwrap().iter().flat_map(|t| t["clips"].as_array().unwrap()).collect();
            let assets: Vec<&String> = p["assets"].as_object().unwrap().keys().collect();
            let clip = clips.get(random(clips.len())).map_or(json!("none"), |c| c["id"].clone());
            let other = clips.get(random(clips.len())).map_or(json!("none"), |c| c["id"].clone());
            let end = state["duration"].as_i64().unwrap().max(SECOND);
            let at = random(end as usize) as i64;
            let mut pick = |list: &str| {
                let l = options[list].as_array().unwrap();
                l[random(l.len())].clone()
            };
            let (filter, effect, transition) = (pick("filters"), pick("effects"), pick("transitions"));
            let many = clips.len() > 25;
            let edit = match random(22) {
                0..3 if !assets.is_empty() && !many => {
                    json!({ "op": "add_media", "asset": assets[random(assets.len())], "at": at, "overlay": random(2) == 0 })
                }
                0..3 => json!({ "op": "delete", "clips": [clip] }),
                3 if random(4) == 0 => json!({ "op": "arrange", "clips": [clip, other], "layout": (["side", "stack", "grid", "corners"][random(4)]) }),
                3 if random(3) == 0 => json!({ "op": "roll", "clip": clip, "by": at - end / 2 }),
                3 if random(2) == 0 => json!({ "op": "slip", "clip": clip, "from": at }),
                3 => json!({ "op": "split", "clip": clip, "at": at }),
                4 => json!({ "op": "speed", "clip": clip, "speed": (0.5 + random(4) as f32) }),
                5 => json!({ "op": "props", "clip": clip, "patch": { "filter": filter } }),
                6 => json!({ "op": "props", "clip": clip, "patch": { "effect": effect } }),
                7 => json!({ "op": "props", "clip": clip, "patch": { "scale": 0.3 + random(20) as f32 / 10.0, "blur": random(2), "rotation": random(90), "round": random(2), "outline": random(2), "shade": random(2), "motion_blur": random(2), "pan": random(3) as f32 - 1.0 } }),
                8 => json!({ "op": "transition", "clip": clip, "kind": transition, "duration": SECOND / 2 }),
                9 => json!({ "op": "add_text", "at": at, "style": { "text": format!("Text {}", random(100)) } }),
                10 => json!({ "op": "wrap", "clips": [clip, other] }),
                11 => json!({ "op": "trim", "clip": clip, "end": at }),
                12 => { last = call(json!({ "cmd": "go_inside", "clip": clip })); continue }
                13 => { call(json!({ "cmd": "go_back" })); continue }
                14 => { call(json!({ "cmd": "undo" })); continue }
                15 => { call(json!({ "cmd": "redo" })); continue }
                16 => {
                    call(json!({ "cmd": "play" }));
                    std::thread::sleep(Duration::from_millis(random(700) as u64));
                    call(json!({ "cmd": "pause" }));
                    continue;
                }
                17 if random(8) == 0 && clips.len() < 8 => {
                    let to = dir.join("out.mp4");
                    call(json!({ "cmd": "export", "settings": { "path": to, "short": 240, "fps": 24, "quality": "small", "codec": "h264" } }));
                    std::thread::sleep(Duration::from_millis(random(1500) as u64));
                    call(json!({ "cmd": "cancel_export" }));
                    continue;
                }
                _ => {
                    call(json!({ "cmd": "seek", "t": at }));
                    std::thread::sleep(Duration::from_millis(random(60) as u64));
                    continue;
                }
            };
            last = call(json!({ "cmd": "edit", "edit": edit, "group": "" }));
            if start.elapsed().as_secs() >= tick {
                tick += 15;
                println!("{:4} s, sitting {round}: {} MB, {} clips", start.elapsed().as_secs(), megabytes(), clips.len());
            }
        }
        call(json!({ "cmd": "close" }));
        call(json!({ "cmd": "delete_project", "id": id }));
        call(json!({ "cmd": "erase", "id": id }));
        std::thread::sleep(Duration::from_millis(500));
        println!("after sitting {round}: {} MB", megabytes());
        if round == 3 {
            early = megabytes();
        }
    }
    drop(last);
    let _ = call;
    println!("{done} commands, {refused} refused, slowest {:?}: {}", slowest.0, &slowest.1[..slowest.1.len().min(120)]);
    drop(engine);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(early == 0 || megabytes() < early * 3 / 2 + 100, "memory keeps growing");
}
