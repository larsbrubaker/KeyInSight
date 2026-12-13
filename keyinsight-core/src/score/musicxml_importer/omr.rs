//! Adapt Audiveris output to one playable voice per staff. As in the
//! Swift adapter, grid selection is local to a beat, so quarter triplets
//! spanning beats can be approximated.
use super::{
    first_text, int_value, parse_document, Element, ImportError, ImportedPiece, MusicXmlImporter,
};
use crate::score::{Exercise, NoteDuration, ScoreNote, Staff};
use std::collections::{BTreeMap, BTreeSet};

const Q: i32 = NoteDuration::UNITS_PER_QUARTER;
type Voice = BTreeMap<i32, Onset>;

#[derive(Default)]
struct Onset {
    pitches: BTreeSet<u8>,
    length: i32,
}

impl MusicXmlImporter {
    /// Unlike ordinary import, optical recognition tolerates multiple voices,
    /// missing rests and overfull measures. Only the first part is played.
    pub fn adapt_omr(data: &[u8], fallback: &str) -> Result<ImportedPiece, ImportError> {
        let root = parse_document(data)
            .filter(|e| e.name == "score-partwise")
            .ok_or(ImportError::NotMusicXml)?;
        let part = root
            .first("part")
            .ok_or_else(|| ImportError::Unsupported("no piano part".into()))?;
        let title = first_text(&root, &["work", "work-title"])
            .or_else(|| first_text(&root, &["movement-title"]))
            .unwrap_or_else(|| fallback.to_string());
        let mut divisions = 1;
        let mut beats = None;
        let mut fifths = 0;
        let mut bars = Vec::new();
        for measure in part.elements("measure") {
            let mut voices = [Voice::new(), Voice::new()];
            let mut cursor = 0.0_f64;
            let mut anchor = None;
            for e in &measure.children {
                let length = f64::from(int_value(e, "duration").unwrap_or(0)) * f64::from(Q)
                    / f64::from(divisions);
                match e.name.as_str() {
                    "attributes" => {
                        if let Some(d) = int_value(e, "divisions").filter(|d| *d > 0) {
                            divisions = d;
                        }
                        if let Some(f) = e
                            .first("key")
                            .and_then(|k| int_value(k, "fifths"))
                            .filter(|f| (-7..=7).contains(f))
                        {
                            fifths = f;
                        }
                        if let Some(time) = e.first("time") {
                            if int_value(time, "beat-type") != Some(4) {
                                return Err(ImportError::Unsupported(
                                    "time signatures not over 4".into(),
                                ));
                            }
                            beats.get_or_insert(int_value(time, "beats").unwrap_or(4));
                        }
                    }
                    "backup" => cursor -= length,
                    "forward" => cursor += length,
                    "note" if e.first("grace").is_none() => {
                        let chord = e.first("chord").is_some();
                        let Some(pitch) = midi_pitch(e) else {
                            if !chord {
                                cursor += length;
                            }
                            continue;
                        };
                        let start = anchor.filter(|_| chord).unwrap_or_else(|| {
                            let start = cursor.round().max(0.0) as i32;
                            anchor = Some(start);
                            cursor += length;
                            start
                        });
                        if e.elements("tie")
                            .any(|t| t.attribute("type") == Some("stop"))
                        {
                            continue;
                        }
                        let staff = usize::from(int_value(e, "staff").unwrap_or(1) >= 2);
                        let onset = voices[staff].entry(start).or_default();
                        onset.length = onset.length.max(length.round() as i32);
                        onset.pitches.insert(pitch);
                    }
                    _ => {}
                }
            }
            bars.push(voices);
        }
        if bars.is_empty() {
            return Err(ImportError::NotMusicXml);
        }
        let beats = beats.unwrap_or(4);
        if !(1..=64).contains(&beats) {
            return Err(ImportError::Unsupported("invalid measure length".into()));
        }
        let mut exercise = Exercise::new(Vec::new(), beats);
        exercise.fifths = fifths;
        for [upper, lower] in bars {
            normalize(upper, beats, Staff::Treble, &mut exercise.notes);
            normalize(lower, beats, Staff::Bass, &mut exercise.bass_notes);
        }
        if exercise
            .notes
            .iter()
            .chain(&exercise.bass_notes)
            .all(|n| n.midi.is_none())
        {
            return Err(ImportError::Unsupported("scores with no notes".into()));
        }
        Ok(ImportedPiece { title, exercise })
    }
}

fn midi_pitch(note: &Element) -> Option<u8> {
    let pitch = note.first("pitch")?;
    let letter = pitch.first("step")?.text.trim();
    let step = ["C", "D", "E", "F", "G", "A", "B"]
        .iter()
        .position(|&s| s == letter)?;
    let midi = (i64::from(int_value(pitch, "octave")?) + 1) * 12
        + [0, 2, 4, 5, 7, 9, 11][step]
        + i64::from(int_value(pitch, "alter").unwrap_or(0));
    (0..=127).contains(&midi).then_some(midi as u8)
}

/// Pick the grid with the least total displacement, favoring straight
/// sixteenths on a tie. Merge simultaneous attacks into sorted chords.
fn quantize(raw: Voice, beats: i32) -> (Voice, Vec<i32>) {
    let mut result = Voice::new();
    let mut cuts = Vec::new();
    for beat in 0..beats {
        let base = beat * Q;
        let onsets = raw.range(base..base + Q);
        let straight = &[0, 3, 6, 9][..];
        let triplet = &[0, 4, 8][..];
        let error = |grid: &[i32]| -> i32 {
            onsets
                .clone()
                .map(|(&start, _)| grid.iter().map(|x| (start - base - x).abs()).min().unwrap())
                .sum()
        };
        let grid = if error(triplet) < error(straight) {
            triplet
        } else {
            straight
        };
        cuts.extend(grid.iter().map(|x| base + x));
        for (&start, onset) in onsets {
            let slot = grid
                .iter()
                .map(|x| base + x)
                .min_by_key(|x| (start - x).abs())
                .unwrap();
            let target = result.entry(slot).or_default();
            target.pitches.extend(&onset.pitches);
            target.length = target.length.max(onset.length);
        }
    }
    cuts.push(beats * Q);
    (result, cuts)
}

fn normalize(raw: Voice, beats: i32, staff: Staff, notes: &mut Vec<ScoreNote>) {
    let (onsets, cuts) = quantize(raw, beats);
    let mut slots = onsets.into_iter().peekable();
    let mut cursor = 0;
    let rest = BTreeSet::new();
    while let Some((slot, onset)) = slots.next() {
        emit(cursor, slot, &rest, staff, notes);
        let next = slots.peek().map_or(beats * Q, |(start, _)| *start);
        let written_end = slot.saturating_add(onset.length.max(1));
        let end = cuts
            .iter()
            .copied()
            .filter(|&x| x > slot && x <= next)
            .min_by_key(|x| (x - written_end).abs())
            .unwrap_or(next);
        emit(slot, end, &onset.pitches, staff, notes);
        cursor = end;
    }
    emit(cursor, beats * Q, &rest, staff, notes);
}

/// Split spans into the largest legal values, tying all chord pitches
/// across cuts. Switch grids at beat boundaries only.
fn emit(start: i32, end: i32, pitches: &BTreeSet<u8>, staff: Staff, notes: &mut Vec<ScoreNote>) {
    let mut pos = start;
    while pos < end {
        let remaining = end - pos;
        let tail = end / Q * Q;
        let (triplet, cap) = if pos % 3 != 0 || (remaining % 3 != 0 && tail <= pos) {
            (true, remaining.min(Q - pos % Q))
        } else if remaining % 3 != 0 {
            (false, tail - pos)
        } else {
            (false, remaining)
        };
        let duration = NoteDuration::ALL
            .into_iter()
            .rev()
            .find(|d| d.is_triplet() == triplet && d.units() <= cap)
            .expect("quantized cuts always span legal durations");
        if pitches.is_empty() {
            notes.push(ScoreNote::rest(duration).with_staff(staff));
        }
        for (i, &midi) in pitches.iter().enumerate() {
            notes.push(ScoreNote {
                midi: Some(midi),
                duration,
                staff,
                chord_with_previous: i > 0,
                tied_from_previous: pos != start,
            });
        }
        pos += duration.units();
    }
}
