fn main() {
    println!("cargo::rustc-check-cfg=cfg(speech)");
    println!("cargo::rerun-if-changed=models/speech.bin");
    if std::path::Path::new("models/speech.bin").is_file() {
        println!("cargo::rustc-cfg=speech");
    }
}
