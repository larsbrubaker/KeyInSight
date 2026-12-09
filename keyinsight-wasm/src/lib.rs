//! # WebAssembly Shell for KeyInSight
//!
//! Thinnest possible browser shim: everything platform-generic (canvas
//! sizing, wgpu/WebGL2 surface, the rAF loop, DOM pointer / wheel /
//! keyboard / clipboard listeners) lives in `agg-gui-web-shell`. This
//! crate contributes only what is genuinely specific to KeyInSight in a
//! browser: the [`KeyInSightPlatform`] implementation (localStorage-backed
//! persistence, Web MIDI, WebAudio, getUserMedia, the Screen Wake Lock —
//! see `docs/platform-substitutions.md`) and the per-frame engine tick.

#![cfg(target_arch = "wasm32")]

mod audio;
mod mic;
mod midi;
mod wake_lock;

use std::rc::Rc;

use agg_gui::App;
use agg_gui_web_shell::{Backend, WebShellConfig, WebShellHost};
use keyinsight_core::audio::AudioOut;
use keyinsight_core::persistence::Storage;
use keyinsight_core::{build_keyinsight_app, KeyInSightPlatform, UiFonts};
use wasm_bindgen::prelude::*;

const STORAGE_KEY: &str = "keyinsight-db";

/// localStorage-backed persistence (the browser's Application Support).
struct LocalStorage;

impl Storage for LocalStorage {
    fn load(&self) -> Option<String> {
        web_sys::window()?
            .local_storage()
            .ok()??
            .get_item(STORAGE_KEY)
            .ok()?
    }

    fn save(&self, contents: &str) {
        let storage = web_sys::window().and_then(|w| w.local_storage().ok().flatten());
        if let Some(storage) = storage {
            // Quota errors never take down the training loop.
            let _ = storage.set_item(STORAGE_KEY, contents);
        }
    }
}

/// Browser implementation of the platform capability surface.
struct WasmPlatform {
    wake_lock: wake_lock::ScreenWakeLock,
}

impl WasmPlatform {
    fn new() -> Self {
        Self {
            wake_lock: wake_lock::ScreenWakeLock::new(),
        }
    }
}

impl KeyInSightPlatform for WasmPlatform {
    fn storage(&self) -> Option<Box<dyn Storage>> {
        Some(Box::new(LocalStorage))
    }

    /// Metronome clicks + Hear It playback through WebAudio (silent
    /// fallback when the browser refuses a context).
    fn audio(&self) -> Rc<dyn AudioOut> {
        Rc::new(audio::WebAudioOut::new())
    }

    /// Web MIDI input for the MIDI input source (every input, hot-plug
    /// via `onstatechange`).
    fn midi(&self) -> Option<Rc<dyn keyinsight_core::input::MidiPorts>> {
        Some(Rc::new(midi::WebMidiPorts::new()))
    }

    /// getUserMedia microphone capture for the mic input source.
    fn mic(&self) -> Option<Rc<dyn keyinsight_core::input::MicSource>> {
        Some(Rc::new(mic::WebMicSource::new()))
    }

    /// Screen Wake Lock while an exercise runs (the `DisplaySleepGuard`
    /// power assertion); re-acquired when the tab becomes visible again.
    fn set_display_awake(&self, active: bool) {
        self.wake_lock.set_active(active);
    }
}

/// Advances the engine (input queue, deferred actions, metronome sweep) on
/// every tick of the shell's frame loop.
struct EngineTick(keyinsight_core::KeyInSightHandles);

impl WebShellHost for EngineTick {
    fn on_tick(&mut self, _app: &mut App) {
        self.0.tick();
    }

    /// The metronome sweep and the input queue run on time, not on events,
    /// so the loop keeps ticking every frame.
    fn wants_tick(&mut self, _app: &mut App) -> bool {
        true
    }
}

#[wasm_bindgen(start)]
pub fn start() {
    let config = WebShellConfig::new("keyinsight-canvas")
        .with_backend(Backend::WebGl2)
        .with_device_label("keyinsight-wasm");
    // A failure is already on the console and in the shell's error panel by
    // the time `start` returns it; there is nothing to add.
    let _ = agg_gui_web_shell::start(config, |_init| {
        let (app, handles) = build_keyinsight_app(UiFonts::bundled(), WasmPlatform::new());
        Ok((app, EngineTick(handles)))
    });
}

/// Report the port version to the hosting page (used by the status site).
#[wasm_bindgen]
pub fn port_version() -> String {
    keyinsight_core::PORT_VERSION.to_string()
}
