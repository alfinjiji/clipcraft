fn main() {
    println!("cargo::rustc-check-cfg=cfg(speech)");
    println!("cargo::rerun-if-changed=models/speech.bin");
    if std::path::Path::new("models/speech.bin").is_file() {
        println!("cargo::rustc-cfg=speech");
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // The speech code asks the registry for the processor's name.
        println!("cargo::rustc-link-arg=-ladvapi32");
    }
}
