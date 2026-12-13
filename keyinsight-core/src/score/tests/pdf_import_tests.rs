//! Ports OMRScoreAdapterTests from PDFImportTests.swift.
use crate::score::{
    Exercise, ImportedPiece, MusicXmlEncoder, MusicXmlImporter, NoteDuration::*, ScoreNote,
};

fn adapt(divisions: i32, beats: i32, body: &str) -> ImportedPiece {
    let xml=format!("<score-partwise><movement-title>OMR Piece</movement-title><part><measure>
        <attributes><divisions>{divisions}</divisions><time><beats>{beats}</beats><beat-type>4</beat-type></time>
        <staves>2</staves></attributes>{body}</measure></part></score-partwise>");
    MusicXmlImporter::adapt_omr(xml.as_bytes(), "fallback").unwrap()
}

fn note(step: &str, octave: i32, duration: i32, staff: i32) -> String {
    format!("<note><pitch><step>{step}</step><octave>{octave}</octave></pitch><duration>{duration}</duration><staff>{staff}</staff></note>")
}

fn upper(step: &str, duration: i32) -> String {
    note(step, 4, duration, 1)
}

const REWIND: &str = "<backup><duration>16</duration></backup>";

fn assert_full(notes: &[ScoreNote]) {
    assert_eq!(
        notes
            .iter()
            .filter(|n| !n.chord_with_previous)
            .map(|n| n.duration.units())
            .sum::<i32>(),
        48
    );
}

#[test]
fn flattens_voices_into_chords() {
    let piece = adapt(
        4,
        4,
        &[
            note("C", 5, 16, 1),
            REWIND.into(),
            upper("E", 4),
            upper("F", 4),
            upper("G", 4),
            upper("A", 4),
            REWIND.into(),
            note("C", 3, 16, 2),
        ]
        .concat(),
    );
    assert_eq!(piece.title, "OMR Piece");
    let events = piece.exercise.match_events();
    assert_eq!(events.len(), 4);
    assert_eq!(events[0].pitches, [64, 72, 48]);
    assert_eq!(events[1].pitches, [65]);
    assert_full(&piece.exercise.notes);
    assert_full(&piece.exercise.bass_notes);
}

fn durations(ex: &Exercise) -> Vec<crate::score::NoteDuration> {
    ex.notes.iter().map(|n| n.duration).collect()
}

#[test]
fn sixteenths_survive_adaptation() {
    let piece = adapt(
        4,
        4,
        &[
            upper("C", 1),
            upper("D", 1),
            upper("E", 1),
            upper("F", 1),
            upper("G", 12),
        ]
        .concat(),
    );
    assert_eq!(
        durations(&piece.exercise),
        [Sixteenth, Sixteenth, Sixteenth, Sixteenth, DottedHalf]
    );
}

#[test]
fn triplets_snap_to_the_triplet_grid() {
    let piece = adapt(
        6,
        2,
        &[
            upper("C", 2),
            upper("E", 2),
            upper("G", 2),
            note("C", 5, 6, 1),
        ]
        .concat(),
    );
    assert_eq!(
        durations(&piece.exercise),
        [TripletEighth, TripletEighth, TripletEighth, Quarter]
    );
    assert_eq!(piece.exercise.sounded_note_start_units(), [0, 4, 8, 12]);
}

#[test]
fn noisy_measures_normalize() {
    let piece = adapt(
        4,
        4,
        &[
            upper("C", 11),
            upper("D", 4),
            "</measure><measure>".into(),
            upper("E", 4),
        ]
        .concat(),
    );
    let bars = piece.exercise.measures();
    assert_eq!(bars.len(), 2);
    for bar in &bars {
        assert_full(bar);
    }
    assert!(bars[1].iter().any(ScoreNote::is_rest));
    assert!(bars[0].iter().any(|n| n.tied_from_previous));
}

#[test]
fn tie_stops_add_no_onsets() {
    let c = upper("C", 16);
    let body = format!(
        "{c}</measure><measure>{}",
        c.replace("</note>", r#"<tie type="stop"/></note>"#)
    );
    assert_eq!(adapt(4, 4, &body).exercise.match_events().len(), 1);
}

#[test]
fn adapted_piece_round_trips_through_the_importer() {
    let piece = adapt(
        4,
        4,
        &[
            note("C", 5, 6, 1),
            note("D", 5, 2, 1),
            note("E", 5, 8, 1),
            REWIND.into(),
            note("C", 3, 8, 2),
            note("G", 3, 8, 2),
        ]
        .concat(),
    );
    let xml = MusicXmlEncoder::encode(&piece.exercise);
    assert_eq!(
        MusicXmlImporter::parse(xml.as_bytes(), "roundtrip")
            .unwrap()
            .exercise,
        piece.exercise
    );
}
