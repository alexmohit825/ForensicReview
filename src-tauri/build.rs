use flate2::write::GzEncoder;
use flate2::Compression;
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=resources/pdfium.dll");
    println!("cargo:rerun-if-changed=tauri.conf.json");

    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let dll_path = manifest_dir.join("resources").join("pdfium.dll");
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let gz_path = out_dir.join("pdfium.dll.gz");

    if dll_path.exists() {
        let raw = fs::read(&dll_path).expect("Failed to read resources/pdfium.dll");
        let out_file = File::create(&gz_path).expect("Failed to create pdfium.dll.gz");
        let mut encoder = GzEncoder::new(out_file, Compression::default());
        encoder.write_all(&raw).expect("Failed to compress pdfium.dll");
        encoder.finish().expect("Failed to finish pdfium.dll.gz");
    } else {
        panic!(
            "Missing src-tauri/resources/pdfium.dll! Run scripts/fetch-pdfium.ps1 first."
        );
    }

    tauri_build::build();
}
