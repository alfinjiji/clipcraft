//! ClipCraft engine. `model` and `edit` are pure; `media`, `render`, `player` and
//! `export` own native resources; `api` and `ffi` are the boundary with the interface.

#[cfg(target_os = "android")]
pub mod android;
pub mod align;
pub mod api;
pub mod audio;
pub mod body;
pub mod edit;
pub mod export;
pub mod face;
pub mod ffi;
pub mod find;
pub mod flow;
pub mod follow;
pub mod fx;
pub mod lut;
pub mod media;
pub mod model;
pub mod music;
pub mod player;
pub mod proxy;
pub mod raster;
pub mod record;
pub mod render;
pub mod scopes;
pub mod screen;
pub mod sound;
pub mod speech;
pub mod split;
pub mod store;
pub mod study;
pub mod template;
pub mod translate;
pub mod voice;
