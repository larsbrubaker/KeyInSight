//! Rhythm grid regressions from Repertoire, ScoreModel and GrandStaff tests.
use crate::notation::NotationRenderer;
use crate::score::{
    Exercise, MusicXmlEncoder, MusicXmlImporter,
    NoteDuration::{self, *},
    ScoreNote, Staff,
};

fn parse(divisions: i32, values: &[(i32, &str)]) -> Exercise {
    let mut notes = String::new();
    for (dur, mark) in values {
        notes.push_str(&format!("<note><pitch><step>C</step><octave>4</octave></pitch><duration>{dur}</duration>{mark}</note>"));
    }
    let xml=format!("<score-partwise><part><measure><attributes><divisions>{divisions}</divisions><time><beats>2</beats><beat-type>4</beat-type></time></attributes>{notes}</measure></part></score-partwise>");
    MusicXmlImporter::parse(xml.as_bytes(), "test")
        .unwrap()
        .exercise
}

fn durations(exercise: &Exercise) -> Vec<NoteDuration> {
    exercise.notes.iter().map(|n| n.duration).collect()
}

#[test]
fn parses_sixteenths_and_dotted_eighths() {
    let ex = parse(
        4,
        &[
            (3, "<type>eighth</type><dot/>"),
            (1, "<type>16th</type>"),
            (4, ""),
        ],
    );
    assert_eq!(durations(&ex), [DottedEighth, Sixteenth, Quarter]);
}

#[test]
fn parses_triplets() {
    let t=(2,"<type>eighth</type><time-modification><actual-notes>3</actual-notes><normal-notes>2</normal-notes></time-modification>");
    let ex = parse(6, &[t, t, t, (6, "")]);
    assert_eq!(
        durations(&ex),
        [TripletEighth, TripletEighth, TripletEighth, Quarter]
    );
    assert_eq!(ex.sounded_note_start_units(), [0, 4, 8, 12]);
}

fn exercise(ds: &[NoteDuration]) -> Exercise {
    Exercise::new(
        ds.iter()
            .enumerate()
            .map(|(i, &d)| ScoreNote::note(60 + i as u8, d))
            .collect(),
        4,
    )
}

#[test]
fn encodes_triplets_with_time_modification_and_bracket() {
    for value in [TripletSixteenth, TripletEighth, TripletQuarter] {
        let mut ex = exercise(&[value; 3]);
        if value == TripletSixteenth {
            ex.notes.push(ScoreNote::rest(Eighth));
        }
        if value != TripletQuarter {
            ex.notes.push(ScoreNote::note(65, Quarter));
        }
        ex.notes.push(ScoreNote::note(67, Half));
        let xml = MusicXmlEncoder::encode(&ex);
        assert_eq!(xml.matches("<time-modification>").count(), 3);
        assert!(xml.contains("<actual-notes>3</actual-notes>"));
        for role in ["start", "stop"] {
            assert_eq!(
                xml.matches(&format!(r#"<tuplet type="{role}"/>"#)).count(),
                1
            );
        }
        assert_eq!(
            MusicXmlImporter::parse(xml.as_bytes(), "t")
                .unwrap()
                .exercise,
            ex
        );
        let mut renderer = NotationRenderer::new();
        let rendered = renderer.render(&xml).unwrap();
        let groups: Vec<_> = rendered
            .note_groups
            .iter()
            .map(|(q, _)| (q * 12.0).round() as i32)
            .collect();
        assert_eq!(groups, ex.sounded_note_start_units());
        assert!(renderer
            .toolkit()
            .current_layout()
            .unwrap()
            .elements
            .iter()
            .any(|e| e.kind == verovio_rust::ElementKind::Tuplet));
    }
}

#[test]
fn sixteenths_encode_and_engrave() {
    let ex = exercise(&[
        Sixteenth,
        Sixteenth,
        Sixteenth,
        Sixteenth,
        DottedEighth,
        Sixteenth,
        Half,
    ]);
    let xml = MusicXmlEncoder::encode(&ex);
    assert!(xml.contains("<type>16th</type>") && xml.contains("<duration>3</duration>"));
    assert_eq!(
        MusicXmlImporter::parse(xml.as_bytes(), "t")
            .unwrap()
            .exercise,
        ex
    );
    assert_eq!(
        NotationRenderer::new()
            .render(&xml)
            .unwrap()
            .note_groups
            .len(),
        7
    );
}

#[test]
fn long_pieces_render_every_measure() {
    let voice = |base: u8, staff| {
        (0u8..96)
            .flat_map(|i| {
                (0..4).map(move |beat| {
                    ScoreNote::note(base + (i + beat) % 12, Quarter).with_staff(staff)
                })
            })
            .collect()
    };
    let ex = Exercise::new(voice(60, Staff::Treble), 4).with_bass(voice(36, Staff::Bass));
    let mut renderer = NotationRenderer::new();
    renderer.set_system_width(800.0);
    let rendered = renderer.render(&MusicXmlEncoder::encode(&ex)).unwrap();
    let layout = renderer.toolkit().current_layout().unwrap();
    assert_eq!(
        layout
            .systems
            .iter()
            .map(|s| s.measure_count)
            .sum::<usize>(),
        96
    );
    assert_eq!(rendered.note_groups.len(), ex.match_events().len());
    assert_eq!(rendered.note_ids.len(), 96 * 8);
    for id in &rendered.note_ids {
        assert!(layout.bounds_by_id.contains_key(id));
    }
}

#[test]
fn midi_and_preview_keep_the_same_beat_across_subdivisions() {
    use crate::audio::{parse_smf, MidiFileEncoder};
    let ex = exercise(&[
        TripletEighth,
        TripletEighth,
        TripletEighth,
        DottedEighth,
        Sixteenth,
        Half,
    ]);
    let midi = parse_smf(&MidiFileEncoder::encode(&ex, 60.0, 0)).unwrap();
    let starts = MidiFileEncoder::event_start_seconds(&ex, 60.0);
    assert_eq!(MidiFileEncoder::TICKS_PER_QUARTER, 480);
    assert_eq!(MidiFileEncoder::duration(&ex, 60.0), 4.0);
    assert_eq!(starts.len(), 6);
    assert_eq!(midi.len(), 6);
    for (i, expected) in [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0, 1.75, 2.0]
        .into_iter()
        .enumerate()
    {
        assert!((starts[i] - expected).abs() < 1e-9);
        assert!((midi[i].start_seconds - expected).abs() < 1e-9);
    }
}
