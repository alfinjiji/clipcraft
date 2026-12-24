//! ClipCraft engine. `model` and `edit` are pure; `media`, `render`, `player` and
//! `export` own native resources; `api` and `ffi` are the boundary with the interface.

pub mod api;
pub mod audio;
pub mod edit;
pub mod export;
pub mod ffi;
pub mod media;
pub mod model;
pub mod player;
pub mod raster;
pub mod render;
pub mod store;
