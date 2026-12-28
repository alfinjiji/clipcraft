//! Draws the preview pictures for filters, effects, transitions, animations and templates with the
//! real renderer: `cargo run --example looks -- first.png second.png ../app/assets/looks`

use clipcraft_engine::edit::{Edit, Editor};
use clipcraft_engine::media::{FramePool, probe};
use clipcraft_engine::model::*;
use clipcraft_engine::render::Renderer;
use std::path::Path;

fn main() -> Result<(), String> {
    ffmpeg_next::init().map_err(|e| e.to_string())?;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [first, second, out, only @ ..] = args.as_slice() else { return Err("usage: looks first.png second.png out-dir".into()) };
    let wanted = |name: &str| only.is_empty() || only.iter().any(|o| name.starts_with(o.as_str()));
    let mut ed = Editor::new(Project::new("looks", 1280, 720, 30));
    for path in [first, second] {
        let a = probe(path)?;
        ed.add_asset(a.clone());
        ed.apply(Edit::AddMedia { asset: a.id, at: ed.project.duration(), overlay: false, sound: false }, "")?;
    }
    let mut r = Renderer::new()?;
    let mut pool = FramePool::new((320, 180));
    let mut shot = |name: String, t: Time, change: &dyn Fn(&mut Vec<Clip>)| -> Result<(), String> {
        if !wanted(&name) {
            return Ok(());
        }
        let mut p = (*ed.project).clone();
        change(&mut p.tracks[0].clips);
        let (f, e) = r.render(&p, t, (240, 134), &mut pool, 0)?;
        if let Some(e) = e.first() {
            return Err(e.clone());
        }
        let size = tiny_skia::IntSize::from_wh(f.width, f.height).ok_or("size")?;
        let png = tiny_skia::Pixmap::from_vec(f.data, size).ok_or("picture")?;
        png.save_png(Path::new(out).join(name + ".png")).map_err(|e| e.to_string())
    };
    // An instant at which every moving effect is away from rest.
    // With names after the folder, only pictures that begin with one of them are made anew.
    let t = FLICKS * 14 / 30;
    for x in FILTERS {
        shot(format!("filter_{x}"), t, &|c| c[0].props.filter = x.to_string())?;
    }
    for x in EFFECTS {
        let t = if *x == "pulse" { t + FLICKS / 5 } else { t };
        shot(format!("effect_{x}"), t, &|c| {
            c[0].props.effect = x.to_string();
            c[0].props.effect_amount = 0.6;
        })?;
    }
    for x in ANIMS {
        shot(format!("anim_{x}"), FLICKS * 3 / 10, &|c| {
            c[0].props.anim_in = x.to_string();
            c[0].props.anim_in_time = FLICKS;
        })?;
    }
    for x in TRANSITIONS {
        let t = 3 * FLICKS - FLICKS / 8;
        shot(format!("transition_{x}"), t, &|c| {
            c[1].transition = Some(Transition { kind: x.to_string(), duration: FLICKS });
        })?;
    }
    let photos: Vec<Asset> = ed.project.assets.values().cloned().collect();
    for t in clipcraft_engine::template::built_in() {
        if !wanted(&format!("template_{}", t.name.to_lowercase().replace(' ', "_"))) {
            continue;
        }
        let p = clipcraft_engine::template::fill(&t, &photos, "x")?;
        let size = if p.width > p.height { (320, 180) } else { (180, 320) };
        // A moment with writing on it, if there is one.
        let words = p.tracks.iter().flat_map(|t| &t.clips).find(|c| matches!(c.content, Content::Text(_)));
        let at = words.map_or(p.duration() / 3, |c| c.start + c.duration * 3 / 5);
        let (f, e) = Renderer::new()?.render(&p, at, size, &mut FramePool::new(size), 0)?;
        if let Some(e) = e.first() {
            return Err(e.clone());
        }
        let size = tiny_skia::IntSize::from_wh(f.width, f.height).ok_or("size")?;
        let png = tiny_skia::Pixmap::from_vec(f.data, size).ok_or("picture")?;
        let name = t.name.to_lowercase().replace(' ', "_");
        png.save_png(Path::new(out).join(format!("template_{name}.png"))).map_err(|e| e.to_string())?;
    }
    let mut raster = clipcraft_engine::raster::Raster::default();
    for x in SHAPES.iter().chain(MOVING).filter(|x| wanted(&format!("shape_{x}"))) {
        let white = [0.945, 0.953, 0.969, 1.0];
        let i = if MOVING.contains(x) { raster.moving(x, white, 96, 1.1) } else { raster.shape(x, white, 96) };
        let size = tiny_skia::IntSize::from_wh(i.width, i.height).ok_or("size")?;
        let png = tiny_skia::Pixmap::from_vec(i.data.clone(), size).ok_or("picture")?;
        png.save_png(Path::new(out).join(format!("shape_{x}.png"))).map_err(|e| e.to_string())?;
    }
    Ok(())
}
