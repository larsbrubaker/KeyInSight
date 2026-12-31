//! MusicXML files made to hang or fill the app that opens them. Each must be read in about the time
//! any file of its size takes, and give what the same file without the trap gives, or the importer's
//! ordinary error.

use std::fmt::Write;
use std::time::{Duration, Instant};

use crate::score::{ImportError, MusicXmlImporter};

const TRAPS: usize = 200_000;

/// One whole note, with `attributes` written into its `<note>` tag.
fn piece(attributes: &str) -> String {
    format!(
        "<score-partwise><part id=\"P1\"><measure number=\"1\">\
         <attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>\
         <note{attributes}><pitch><step>C</step><octave>4</octave></pitch>\
         <duration>4</duration><type>whole</type></note>\
         </measure></part></score-partwise>"
    )
}

fn assert_harmless(attributes: &str) {
    let file = piece(attributes);
    let start = Instant::now();
    let imported = MusicXmlImporter::parse(file.as_bytes(), "t");
    let took = start.elapsed();
    assert_eq!(imported, MusicXmlImporter::parse(piece("").as_bytes(), "t"));
    assert!(imported.is_ok());
    assert!(took < Duration::from_secs(5), "took {took:?}");
}

/// RUSTSEC-2026-0194: every attribute's name was compared with all those before it, so a tag with
/// very many of them took tens of seconds.
#[test]
fn a_tag_with_very_many_attributes_is_read_at_once() {
    let mut attributes = String::new();
    for i in 0..TRAPS {
        write!(attributes, " a{i}=\"\"").unwrap();
    }
    assert_harmless(&attributes);
}

/// RUSTSEC-2026-0195: a reader that resolves namespaces kept every declaration, without limit. The
/// importer has none to resolve, and must go on reading them as the plain attributes they are here.
#[test]
fn a_tag_with_very_many_namespaces_is_read_at_once() {
    let mut attributes = String::new();
    for i in 0..TRAPS {
        write!(attributes, " xmlns:n{i}=\"urn:{i}\"").unwrap();
    }
    assert_harmless(&attributes);
}

/// Escapes are resolved wherever they stand in a text, and a text with one that XML doesn't have is left
/// out whole, up to the next tag or comment, without losing the rest of the file.
#[test]
fn escapes_in_a_title_are_resolved_or_the_text_left_out() {
    let title = |written: &str| {
        let work = format!("<score-partwise><work><work-title>{written}</work-title></work>");
        let file = piece("").replace("<score-partwise>", &work);
        MusicXmlImporter::parse(file.as_bytes(), "none")
            .unwrap()
            .title
    };
    assert_eq!(title("Tom &amp; Jerry &#233;&#x42;"), "Tom & Jerry éB");
    assert_eq!(
        title("one &amp; two<!-- - --> three &foo; four"),
        "one & two"
    );
    assert_eq!(title("rock & roll"), "none");
}

/// The piece with `levels` tags, one inside the other, where `at` stands in it.
fn nested(at: &str, levels: usize) -> String {
    let deep = format!("{at}{}x{}", "<a>".repeat(levels), "</a>".repeat(levels));
    piece("").replacen(at, &deep, 1)
}

/// Reading a text and dropping the tree both go one call deeper for each level of tags, so a file with
/// very many levels overflowed the stack, and that ends the whole app.
#[test]
fn a_file_with_very_many_levels_is_refused() {
    for at in ["<score-partwise>", "<note>", "<step>"] {
        let file = nested(at, TRAPS);
        let imported = MusicXmlImporter::parse(file.as_bytes(), "t");
        assert_eq!(imported, Err(ImportError::NotMusicXml), "in {at}");
    }
    let unclosed = "<score-partwise>".repeat(TRAPS);
    assert_eq!(
        MusicXmlImporter::parse(unclosed.as_bytes(), "t"),
        Err(ImportError::NotMusicXml)
    );
}

/// Far more levels than a score has (about ten) are no reason to refuse it.
#[test]
fn a_file_with_many_levels_is_read() {
    let file = nested("<note>", 50);
    let imported = MusicXmlImporter::parse(file.as_bytes(), "t");
    assert!(imported.is_ok());
    let plain = piece("");
    assert_eq!(imported, MusicXmlImporter::parse(plain.as_bytes(), "t"));
}

/// The same limit holds for a score read from a PDF.
#[test]
fn a_recognized_score_with_very_many_levels_is_refused() {
    let file = nested("<step>", TRAPS);
    assert_eq!(
        MusicXmlImporter::adapt_omr(file.as_bytes(), "t"),
        Err(ImportError::NotMusicXml)
    );
}
