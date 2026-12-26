fn main() {
    // Models that are not in the repository.
    for (name, file) in [("speech", "models/speech.bin"), ("split", "models/voice.onnx"), ("erase", "models/fill.onnx"), ("emoji", "models/emoji.ttf")] {
        println!("cargo::rustc-check-cfg=cfg({name})");
        println!("cargo::rerun-if-changed={file}");
        if std::path::Path::new(file).is_file() {
            println!("cargo::rustc-cfg={name}");
        }
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // The speech code asks the registry for the processor's name.
        println!("cargo::rustc-link-arg=-ladvapi32");
    }
}
