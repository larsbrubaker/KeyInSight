//! MusicXML files made to hang or fill the app that opens them. Each must be read in about the time
//! any file of its size takes, and give what the same file without the trap gives.

use std::fmt::Write;
use std::time::{Duration, Instant};

use crate::score::MusicXmlImporter;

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
