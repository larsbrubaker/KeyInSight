//! Swift PDFRasterizationTests plus an end-to-end Audiveris command fixture.
use super::*;
use pdf_writer::{Content, Pdf as Writer, Rect, Ref};
use tiff::decoder::{Decoder, DecodingResult};

fn make_pdf(path: &Path, pages: i32, w: f32, h: f32) {
    let mut pdf = Writer::new();
    let tree = Ref::new(2);
    pdf.catalog(Ref::new(1)).pages(tree);
    pdf.pages(tree)
        .kids((0..pages).map(|i| Ref::new(i + 4)))
        .count(pages);
    let mut contents = Content::new();
    contents.rect(w / 4.0, h / 4.0, w / 2.0, 8.0).fill_nonzero();
    pdf.stream(Ref::new(3), &contents.finish());
    for i in 0..pages {
        pdf.page(Ref::new(i + 4))
            .parent(tree)
            .media_box(Rect::new(0.0, 0.0, w, h))
            .contents(Ref::new(3));
    }
    fs::write(path, pdf.finish()).unwrap();
}

fn render(pages: i32, w: f32, h: f32) -> Decoder<File> {
    let dir = tempfile::tempdir().unwrap();
    let pdf = dir.path().join("score.pdf");
    let tiff = dir.path().join("pages.tiff");
    make_pdf(&pdf, pages, w, h);
    rasterize(&pdf, &tiff).unwrap();
    Decoder::new(File::open(tiff).unwrap()).unwrap()
}

#[test]
fn oversized_pages_land_under_the_pixel_budget() {
    let mut image = render(2, 1920.0, 2716.0);
    for i in 0..2 {
        if i > 0 {
            image.next_image().unwrap();
        }
        let (w, h) = image.dimensions().unwrap();
        assert!(w * h <= 16_000_000 && w > 1000);
        assert_eq!(image.colortype().unwrap(), tiff::ColorType::Gray(8));
    }
    assert!(!image.more_images());
}

#[test]
fn normal_pages_keep_full_300_dpi() {
    let mut image = render(1, 612.0, 792.0);
    assert_eq!(image.dimensions().unwrap(), (2550, 3300));
    let DecodingResult::U8(pixels) = image.read_image().unwrap() else {
        panic!("expected grayscale")
    };
    assert!(pixels.contains(&0) && pixels.contains(&255));
}

#[cfg(unix)]
#[test]
fn command_imports_compressed_score_and_caches_without_overwriting() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let pdf = dir.path().join("Test score.pdf");
    make_pdf(&pdf, 1, 72.0, 72.0);
    let mut zip = zip::ZipWriter::new(File::create(dir.path().join("fixture.mxl")).unwrap());
    for (name, data) in [
        ("META-INF/container.xml","<container/>"),
        ("score.xml","<score-partwise><part><measure><note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration></note></measure></part></score-partwise>"),
    ] {
        zip.start_file(name,zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(data.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    let command = dir.path().join("Audiveris");
    fs::write(
        &command,
        r#"#!/bin/sh
set -eu
test "$1 $2 $3 $5" = "-batch -export -output --"
test -s "$6"
cp "$(dirname "$0")/fixture.mxl" "$4/test.mxl"
"#,
    )
    .unwrap();
    fs::set_permissions(&command, fs::Permissions::from_mode(0o755)).unwrap();
    let piece = convert(&pdf, &command).unwrap();
    assert_eq!(piece.title, "Test score");
    let cache = pdf.with_extension("musicxml");
    assert_eq!(
        MusicXmlImporter::parse(&fs::read(&cache).unwrap(), "cached")
            .unwrap()
            .exercise,
        piece.exercise
    );
    fs::write(&cache, "existing").unwrap();
    convert(&pdf, &command).unwrap();
    assert_eq!(fs::read_to_string(cache).unwrap(), "existing");
}

/// A small archive can hold a score that would fill the memory, and the size it gives for that score is
/// only what its writer says, so both a true size and a false one have to be refused.
#[test]
fn a_score_too_large_to_read_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("lying.mxl");
    let mut zip = zip::ZipWriter::new(File::create(&path).unwrap());
    zip.start_file("score.xml", zip::write::SimpleFileOptions::default())
        .unwrap();
    let megabyte = vec![b' '; 1024 * 1024];
    for _ in 0..65 {
        zip.write_all(&megabyte).unwrap();
    }
    zip.finish().unwrap();
    let refused = |path| read_score(path).map(|data| data.len()).unwrap_err();
    assert_eq!(refused(&path).to_string(), "MusicXML exceeds 64 MB");

    let real = (65 * 1024 * 1024_u32).to_le_bytes();
    let mut archive = fs::read(&path).unwrap();
    let mut changed = 0;
    for at in 0..archive.len() - 4 {
        if archive[at..at + 4] == real {
            archive[at..at + 4].copy_from_slice(&100_u32.to_le_bytes());
            changed += 1;
        }
    }
    assert_eq!(changed, 2, "the file's own header and the directory's");
    fs::write(&path, archive).unwrap();
    refused(&path);
}
