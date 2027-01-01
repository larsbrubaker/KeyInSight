//! The application root: builds the full training UI (ports
//! `UI/TrainingView.swift` + `KeyInSightApp.swift`) and owns the
//! per-frame engine tick + computer-keyboard routing.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use agg_gui::color::Color;
use agg_gui::draw_ctx::DrawCtx;
use agg_gui::event::{Event, EventResult, Key, Modifiers};
use agg_gui::geometry::{Rect, Size};
use agg_gui::layout_props::{HAnchor, Insets, VAnchor};
use agg_gui::widget::Widget;
use agg_gui::widgets::{Conditional, Container, FlexColumn, Padding, Separator, Stack};
use agg_gui::App;

use crate::audio::{AudioOut, NullAudioOut};
use crate::engine::SessionEngine;
use crate::input::{MicBackend, MidiBackend, SimulatedKeyboardBackend, UnpluggedBackend};
use crate::notation::NotationWidget;
use crate::persistence::{AppDatabase, Storage};
use crate::ui::fonts::{size, UiFonts};
use crate::ui::main_area::MainArea;
use crate::ui::side_panel::{self, SidePanelCells};
use crate::ui::window_shape::WindowShape;
use crate::ui::{bottom_bar, sheets, DynamicLabel, PianoStripWidget};

/// Platform capability surface. The native and WASM shells implement this
/// so the core can obtain platform services without `cfg`-gating
/// (`docs/platform-substitutions.md`).
pub trait KeyInSightPlatform: 'static {
    /// Persistent storage for the app database. `None` runs without
    /// persistence — the training loop still works (Swift behaved the
    /// same when SQLite failed to open).
    fn storage(&self) -> Option<Box<dyn Storage>> {
        None
    }

    /// Audio output (metronome clicks + reference playback). Default is
    /// silent.
    fn audio(&self) -> Rc<dyn AudioOut> {
        Rc::new(NullAudioOut)
    }

    /// MIDI input ports for the MIDI input source. `None` keeps the
    /// simulated-keyboard substitution (MIDI input then behaves like
    /// Keys).
    fn midi(&self) -> Option<Rc<dyn crate::input::MidiPorts>> {
        None
    }

    /// Microphone capture for the mic input source. `None` keeps the
    /// simulated-keyboard substitution (mic input then behaves like Keys).
    fn mic(&self) -> Option<Rc<dyn crate::input::MicSource>> {
        None
    }

    /// Whether this platform can present a MusicXML file picker; the
    /// Library sheet only shows Import when true.
    fn supports_musicxml_import(&self) -> bool {
        false
    }

    /// Present a file picker and hand the chosen file's bytes + display
    /// name (file stem) to `on_file`. May resolve synchronously (native
    /// dialog) or later (browser input); dropping the callback cancels.
    fn open_musicxml(&self, on_file: Box<dyn FnOnce(Vec<u8>, String)>) {
        let _ = on_file;
    }

    fn supports_pdf_import(&self) -> bool {
        false
    }

    /// Return the selected title, or None on cancellation. Deliver slow
    /// conversion results on the UI thread from poll_import.
    fn open_pdf(
        &self,
        _done: Box<dyn FnOnce(Result<crate::score::RepertoirePiece, String>)>,
    ) -> Result<Option<String>, String> {
        Ok(None)
    }

    fn poll_import(&self) {}

    /// Hold off display sleep while an exercise is running. Piano input
    /// (MIDI, mic, self-verify) isn't user activity to the OS (the Swift
    /// `DisplaySleepGuard` power assertion). Default: no-op.
    fn set_display_awake(&self, _active: bool) {}
}

/// The platform as a shared trait object — the sheets keep a handle for
/// capability queries after startup.
pub type SharedPlatform = Rc<dyn KeyInSightPlatform>;

/// Handles the platform shells keep: tick the engine every frame.
pub struct KeyInSightHandles {
    pub engine: Rc<RefCell<SessionEngine>>,
    /// The Library sheet's visibility cell (the `--library` dev launch hook).
    show_library: Rc<std::cell::Cell<bool>>,
    /// Bumped per open so the sheet's rows re-read their play stats.
    library_generation: Rc<std::cell::Cell<u64>>,
    /// The Progress sheet's visibility cell (the `--progress` hook).
    show_progress: Rc<std::cell::Cell<bool>>,
    /// Bumped per open so the sheet re-queries the engine.
    progress_generation: Rc<std::cell::Cell<u64>>,
    /// The About sheet's visibility cell (the `--about` hook).
    show_about: Rc<std::cell::Cell<bool>>,
    /// The Profile sheet's visibility cell (the `--profile` hook).
    show_profile: Rc<std::cell::Cell<bool>>,
    /// The Calibration sheet's visibility cell (the `--calibration` hook).
    show_calibration: Rc<std::cell::Cell<bool>>,
}

impl KeyInSightHandles {
    /// Open the Library sheet (the Swift `--library` launch hook).
    pub fn open_library(&self) {
        self.library_generation
            .set(self.library_generation.get() + 1);
        side_panel::open_cell(&self.show_library);
    }

    /// Open the Progress sheet (the `--progress` launch hook). Bumps the
    /// generation exactly like the Progress button, so the sheet
    /// re-queries the engine on open.
    pub fn open_progress(&self) {
        self.progress_generation
            .set(self.progress_generation.get() + 1);
        side_panel::open_cell(&self.show_progress);
    }

    /// Open the About sheet (the `--about` launch hook).
    pub fn open_about(&self) {
        side_panel::open_cell(&self.show_about);
    }

    /// Open the player Profile sheet (the `--profile` launch hook). The
    /// bottom-bar button is disabled without a current player; the hook
    /// opens it regardless (the sheet renders its no-player state).
    pub fn open_profile(&self) {
        side_panel::open_cell(&self.show_profile);
    }

    /// Open the Calibration sheet (the `--calibration` launch hook).
    pub fn open_calibration(&self) {
        side_panel::open_cell(&self.show_calibration);
    }

    /// Advance the engine (input queue, deferred actions, metronome sweep).
    /// Shells call this once per painted frame.
    pub fn tick(&self) {
        self.engine.borrow_mut().tick();
    }
}

/// The monotonic host clock every NoteEvent carries (`CACurrentMediaTime`
/// in Swift) — the crate-global [`crate::host_now`], shared with the
/// platform audio shells so scheduled clicks land on the same timeline.
fn host_clock() -> Rc<dyn Fn() -> f64> {
    Rc::new(crate::host_now)
}

/// Root widget: hosts the whole tree, ticks the engine every painted
/// frame, refreshes the Conditional visibility cells, and routes computer
/// keyboard input to the simulated backend (the Swift NSEvent monitor).
struct TrainingRoot {
    platform: SharedPlatform,
    engine: Rc<RefCell<SessionEngine>>,
    window: WindowShape,
    children: Vec<Box<dyn Widget>>,
    bounds: Rect,
}

impl Widget for TrainingRoot {
    fn type_name(&self) -> &'static str {
        "TrainingRoot"
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn set_bounds(&mut self, bounds: Rect) {
        self.bounds = bounds;
    }

    fn children(&self) -> &[Box<dyn Widget>] {
        &self.children
    }

    fn children_mut(&mut self) -> &mut Vec<Box<dyn Widget>> {
        &mut self.children
    }

    fn layout(&mut self, available: Size) -> Size {
        {
            self.platform.poll_import();
            let mut engine = self.engine.borrow_mut();
            engine.tick();
            side_panel::refresh_visibility_cells(&engine);
        }
        self.window.set_window(available);
        let child = &mut self.children[0];
        let size = child.layout(available);
        child.set_bounds(Rect::new(0.0, 0.0, size.width, size.height));
        size
    }

    fn paint(&mut self, _ctx: &mut dyn DrawCtx) {}

    fn on_event(&mut self, event: &Event) -> EventResult {
        match event {
            Event::KeyDown {
                key: Key::Char(ch),
                modifiers,
            } if !modifiers.ctrl && !modifiers.alt && !modifiers.meta => {
                if self.engine.borrow_mut().handle_simulated_key(*ch, true, false) {
                    return EventResult::Consumed;
                }
                EventResult::Ignored
            }
            Event::KeyUp {
                key: Key::Char(ch),
                ..
            } => {
                if self.engine.borrow_mut().handle_simulated_key(*ch, false, false) {
                    return EventResult::Consumed;
                }
                EventResult::Ignored
            }
            _ => EventResult::Ignored,
        }
    }

    /// Piano keys arrive here when no text field has focus — the port of
    /// the Swift backend's `isTextInputActive` guard (focused text inputs
    /// consume keys first, so mapped keys type letters there).
    fn on_unconsumed_key(&mut self, key: &Key, modifiers: Modifiers) -> EventResult {
        if let Key::Char(ch) = key {
            if !modifiers.ctrl
                && !modifiers.alt
                && !modifiers.meta
                && self.engine.borrow_mut().handle_simulated_key(*ch, true, false)
            {
                return EventResult::Consumed;
            }
        }
        EventResult::Ignored
    }

    /// Focusable so KeyUp events (note-offs) route here by default; a
    /// future text field stealing focus pauses piano input, matching the
    /// Swift `isTextInputActive` behavior.
    fn is_focusable(&self) -> bool {
        true
    }

    fn focus_id(&self) -> Option<agg_gui::focus::FocusId> {
        Some(TRAINING_ROOT_FOCUS_ID)
    }
}

/// Focus channel id for the training root (piano key routing).
pub const TRAINING_ROOT_FOCUS_ID: agg_gui::focus::FocusId = 0x4B49_5349; // "KISI"

/// Build the shared KeyInSight application. Both shells call this and
/// forward platform input into the returned [`App`].
pub fn build_keyinsight_app<P: KeyInSightPlatform>(
    fonts: UiFonts,
    platform: P,
) -> (App, KeyInSightHandles) {
    build_keyinsight_app_with(fonts, platform, Vec::new())
}

/// [`build_keyinsight_app`] with `overlays` stacked above the app: sheets a
/// shell owns, such as the native shell's crash-report prompt (the crash
/// reporter is native-only, so the core does not depend on it).
pub fn build_keyinsight_app_with<P: KeyInSightPlatform>(
    fonts: UiFonts,
    platform: P,
    overlays: Vec<Box<dyn Widget>>,
) -> (App, KeyInSightHandles) {
    // KeyInSight is a light-themed app on every platform — sheet music is
    // black ink on a light page, and the chrome follows (see CLAUDE.md).
    // The accent is macOS's system blue (`Color.accentColor`), so the
    // prominent buttons, segmented pickers, and focus rings share the one
    // blue the Swift app has.
    agg_gui::set_visuals(agg_gui::Visuals::light().with_accent(crate::ui::palette::ACCENT));

    let platform: SharedPlatform = Rc::new(platform);
    let clock = host_clock();
    let now_ms = ((clock)() * 1000.0) as i64;
    let db = platform.storage().map(|storage| AppDatabase::open(storage, now_ms));
    let audio = platform.audio();

    // Backend factory: the platform's real MIDI ports and microphone
    // when it has them; the simulated keyboard substitutes headless.
    let midi = platform.midi();
    let mic = platform.mic();
    let factory: crate::engine::BackendFactory = Box::new(move |source| match source {
        crate::engine::InputSource::SelfVerify => Box::new(UnpluggedBackend::new()),
        crate::engine::InputSource::Midi => match &midi {
            Some(ports) => Box::new(MidiBackend::new(Rc::clone(ports))),
            None => Box::new(SimulatedKeyboardBackend::new()),
        },
        crate::engine::InputSource::Microphone => match &mic {
            Some(mic) => Box::new(MicBackend::new(Rc::clone(mic))),
            None => Box::new(SimulatedKeyboardBackend::new()),
        },
        _ => Box::new(SimulatedKeyboardBackend::new()),
    });

    let engine = Rc::new(RefCell::new(SessionEngine::new(
        db,
        audio,
        Rc::clone(&clock),
        factory,
        // Session seed: wall-clock-derived so exercises vary run to run,
        // while any single run stays reproducible from its log.
        now_ms as u64,
    )));

    // Display sleep guard: the platform power assertion follows `phase`.
    {
        let platform_for_awake = Rc::clone(&platform);
        engine.borrow_mut().display_awake =
            Some(Box::new(move |active| platform_for_awake.set_display_awake(active)));
    }

    // Vocabulary hover: notation → engine.
    {
        let engine_for_inspect = Rc::clone(&engine);
        let notation = engine.borrow().notation.clone();
        notation.borrow_mut().on_inspect = Some(Box::new(move |kind, id| {
            if let Ok(mut engine) = engine_for_inspect.try_borrow_mut() {
                engine.inspect(kind, id);
            }
        }));
    }
    // Note click: notation → engine (repertoire: practice-from-here).
    {
        let engine_for_click = Rc::clone(&engine);
        let notation = engine.borrow().notation.clone();
        notation.borrow_mut().on_note_click = Some(Box::new(move |id| {
            if let Ok(mut engine) = engine_for_click.try_borrow_mut() {
                engine.note_clicked(id);
            }
        }));
    }

    let cells = SidePanelCells::new();

    // Center: notation (with the floating inspection callout) above the
    // beginner keys strip, divided like the Swift VStack.
    let notation_stack = {
        let controller = engine.borrow().notation.clone();
        Stack::new()
            .add(Box::new(NotationWidget::new(controller, Rc::clone(&clock))))
            // Aligned: the callout floats at its natural size in the top-left
            // corner; pointer events outside it fall through to the score.
            .add_aligned(Box::new(inspection_overlay(&engine, &fonts)))
    };
    // Drill correction can reveal it after a wrong strike.
    let keys_divider = Conditional::new(
        side_panel::engine_state_cell(&engine, |e| {
            (e.show_keys() || e.drill_hint_keys()) && !e.is_free_play()
        }),
        Box::new(Separator::horizontal().with_line_inset(0.0)),
    );
    let center = FlexColumn::new()
        .with_gap(0.0)
        .add_flex(Box::new(notation_stack), 1.0)
        .add(Box::new(keys_divider))
        .add(Box::new(PianoStripWidget::new(
            Rc::clone(&engine),
            fonts.clone(),
        )));

    // Notation | side panel, or one above the other in a narrow window.
    let main_area = MainArea::new(
        Box::new(center),
        side_panel::build_side_panel(&engine, &fonts, &cells),
        &cells.window,
    );

    // Full window: main + bottom bar, with the sheets overlaid.
    let training = FlexColumn::new()
        .with_gap(0.0)
        .add_flex(Box::new(main_area), 1.0)
        .add(Box::new(Separator::horizontal().with_line_inset(0.0)))
        .add(bottom_bar::build_bottom_bar(&engine, &fonts, &cells));

    let stack = Stack::new()
        .add(Box::new(training))
        .add(sheets::build_sheet_overlay(
            &engine, &fonts, &clock, &cells, &platform,
        ));

    let mut root: Box<dyn Widget> = Box::new(TrainingRoot {
        platform,
        engine: Rc::clone(&engine),
        window: cells.window.clone(),
        children: vec![Box::new(stack)],
        bounds: Rect::new(0.0, 0.0, 0.0, 0.0),
    });
    if !overlays.is_empty() {
        let mut over = Stack::new().add(root);
        for overlay in overlays {
            over = over.add(overlay);
        }
        root = Box::new(over);
    }

    engine.borrow_mut().start();
    // Give the root keyboard focus so piano keys sound immediately.
    agg_gui::focus::request_focus(TRAINING_ROOT_FOCUS_ID);

    (
        App::new(root),
        KeyInSightHandles {
            engine,
            show_library: Rc::clone(&cells.show_library),
            library_generation: Rc::clone(&cells.library_generation),
            show_progress: Rc::clone(&cells.show_progress),
            progress_generation: Rc::clone(&cells.progress_generation),
            show_about: Rc::clone(&cells.show_about),
            show_profile: Rc::clone(&cells.show_profile),
            show_calibration: Rc::clone(&cells.show_calibration),
        },
    )
}

/// The vocabulary hover callout floating over the notation's top-left
/// corner — the Swift `.thinMaterial` rounded box in `TrainingView`.
fn inspection_overlay(
    engine: &Rc<RefCell<SessionEngine>>,
    fonts: &UiFonts,
) -> Conditional {
    let visible = side_panel::engine_state_cell(engine, |e| e.inspection().is_some());
    let text_engine = Rc::clone(engine);
    let label = DynamicLabel::new(
        move || {
            text_engine
                .borrow()
                .inspection()
                .unwrap_or("")
                .to_string()
        },
        Arc::clone(&fonts.regular),
    )
    .with_font_size(size::CALLOUT);
    let callout = Container::new()
        .with_background(Color::rgba(1.0, 1.0, 1.0, 0.85))
        .with_border(Color::rgba(0.0, 0.0, 0.0, 0.12), 1.0)
        .with_corner_radius(8.0)
        .with_inner_padding(Insets {
            left: 10.0,
            right: 10.0,
            top: 6.0,
            bottom: 6.0,
        })
        .with_fit_height(true)
        .add(Box::new(label));
    Conditional::new(
        visible,
        Box::new(Padding::new(
            Insets {
                left: 10.0,
                right: 10.0,
                top: 10.0,
                bottom: 10.0,
            },
            Box::new(callout),
        )),
    )
    .with_h_anchor(HAnchor::LEFT)
    .with_v_anchor(VAnchor::TOP)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::fonts::UiFonts;

    struct NoopPlatform;
    impl KeyInSightPlatform for NoopPlatform {}

    /// Every `--<sheet>` launch hook must raise the same visibility cell
    /// (and bump the same generation counter) its toolbar button does.
    #[test]
    fn launch_hooks_open_their_sheets() {
        let (_app, handles) = build_keyinsight_app(UiFonts::bundled(), NoopPlatform);

        assert!(!handles.show_library.get());
        handles.open_library();
        assert!(handles.show_library.get());
        assert_eq!(handles.library_generation.get(), 1);

        assert!(!handles.show_progress.get());
        handles.open_progress();
        assert!(handles.show_progress.get());
        assert_eq!(handles.progress_generation.get(), 1);

        assert!(!handles.show_about.get());
        handles.open_about();
        assert!(handles.show_about.get());

        assert!(!handles.show_profile.get());
        handles.open_profile();
        assert!(handles.show_profile.get());

        assert!(!handles.show_calibration.get());
        handles.open_calibration();
        assert!(handles.show_calibration.get());
    }

    /// The `--piece <slug>` launch hook must survive the first painted
    /// frame: main.rs calls `start_piece` on the returned handles right
    /// after `build_keyinsight_app`, then the shell ticks/lays out.
    #[test]
    fn piece_launch_hook_survives_first_frames() {
        let (mut app, handles) = build_keyinsight_app(UiFonts::bundled(), NoopPlatform);
        let piece = crate::score::RepertoireLibrary::bundled()
            .into_iter()
            .find(|p| p.slug == "minuet-in-g")
            .expect("bundled minuet-in-g");
        handles.engine.borrow_mut().start_piece(piece);
        for _ in 0..3 {
            app.layout(agg_gui::geometry::Size::new(1180.0, 620.0));
            handles.tick();
        }
        assert_eq!(
            handles
                .engine
                .borrow()
                .active_piece()
                .map(|p| p.title.clone()),
            Some("Minuet in G".to_string())
        );
    }
}
