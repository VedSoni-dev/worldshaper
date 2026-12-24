//! Embeds every content/<folder>/*.ron so that adding content = adding a file.
use std::{env, fs, io::Write, path::Path};
fn main() {
    let root = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("content");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut out = fs::File::create(Path::new(&env::var("OUT_DIR").unwrap()).join("files.rs")).unwrap();
    writeln!(out, "pub static FILES: &[(&str, &str, &str)] = &[").unwrap();
    let mut dirs: Vec<_> = fs::read_dir(&root).unwrap().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect(); dirs.sort();
    for d in dirs {
        println!("cargo:rerun-if-changed={}", d.display());
        let mut files: Vec<_> = fs::read_dir(&d).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "ron")).collect(); files.sort();
        for f in files { println!("cargo:rerun-if-changed={}", f.display());
            writeln!(out, "({:?}, {:?}, include_str!({:?})),", d.file_name().unwrap().to_str().unwrap(), f.file_stem().unwrap().to_str().unwrap(), f.to_str().unwrap()).unwrap(); }
    }
    writeln!(out, "];").unwrap();
}
