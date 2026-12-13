//! Bundled starter library: short public-domain melodies conforming to the
//! import subset, shipped as MusicXML resources compiled into the binary
//! (both targets need them without filesystem access).
//!
//! Ports `Score/RepertoireLibrary.swift`. Swift enumerated
//! `Bundle.module` resources at runtime; here the pieces are a static
//! manifest (already in the sorted order the Swift code produced).

use crate::score::{DifficultyDescriptors, Exercise, MusicXmlImporter};

#[derive(Debug, Clone, PartialEq)]
pub struct RepertoirePiece {
    pub slug: String,
    pub title: String,
    pub exercise: Exercise,
}

impl RepertoirePiece {
    pub fn id(&self) -> &str {
        &self.slug
    }

    /// Interpretable difficulty index from the descriptors — a rough sort
    /// key until the scale is calibrated against syllabus lists.
    pub fn difficulty_index(&self) -> f64 {
        DifficultyDescriptors::compute(&self.exercise).index()
    }
}

// Enumerated at build time so local scores work on both desktop and WASM.
const BUNDLED_PIECES: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/pieces.rs"));

pub struct RepertoireLibrary;

impl RepertoireLibrary {
    /// Parse every bundled piece; pieces that fail the import subset are
    /// skipped (mirrors the Swift `compactMap` + NSLog behavior).
    pub fn bundled() -> Vec<RepertoirePiece> {
        BUNDLED_PIECES
            .iter()
            .filter_map(|(slug, bytes)| match MusicXmlImporter::parse(bytes, slug) {
                Ok(imported) => Some(RepertoirePiece {
                    slug: (*slug).to_string(),
                    title: imported.title,
                    exercise: imported.exercise,
                }),
                Err(err) => {
                    // The Swift app logged and skipped; keep that behavior.
                    eprintln!("KeyInSight: bundled piece {slug} failed to parse: {err}");
                    None
                }
            })
            .collect()
    }
}
