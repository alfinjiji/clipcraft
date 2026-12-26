//! Reads media files for ClipCraft in a process of its own that may do nothing else.
fn main() {
    clipcraft_engine::reader::serve();
}
