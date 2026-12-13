//! Mirror Swift's bundled resource enumeration without runtime filesystem access.
use std::{env, fs, io::Write, path::PathBuf};

fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=assets/pieces");
    let mut names = Vec::new();
    for entry in fs::read_dir("assets/pieces")? {
        let path = entry?.path();
        if path.extension().is_some_and(|ext| ext == "musicxml") {
            names.push(path);
        }
    }
    names.sort();
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("pieces.rs");
    let mut manifest = fs::File::create(out)?;
    writeln!(manifest, "&[")?;
    for path in names {
        let slug = path
            .file_stem()
            .unwrap()
            .to_str()
            .expect("UTF-8 piece name");
        writeln!(
            manifest,
            r#"({slug:?}, include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/pieces/", {slug:?}, ".musicxml")) as &[u8]),"#
        )?;
    }
    writeln!(manifest, "]")
}
