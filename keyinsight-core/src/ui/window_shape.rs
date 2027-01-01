//! What the window's size means for the layout. `TrainingRoot` sets it at
//! the start of every layout, so turning a phone or dragging a window edge
//! re-flows the app; the main area, side panel and bottom bar read it.

use std::cell::Cell;
use std::rc::Rc;

use agg_gui::geometry::Size;

/// An upright window narrower than this stacks the panel below the music.
/// Beside the 300-wide panel, the music would get less than about half.
const STACKED_BELOW: f64 = 640.0;

/// In a window shorter than this (a phone on its side) the desktop order of
/// the panel's sections would leave its buttons below the edge.
const CONTROLS_FIRST_BELOW: f64 = 480.0;

/// Below this the bottom bar's controls don't all fit on its one line at
/// full size (player group, Keys, Resume Training, Progress and About come
/// to 709), so they take their short forms.
const COMPACT_BAR_BELOW: f64 = 720.0;

/// A pair of cells holding a condition and its opposite, each to drive a
/// `Conditional`.
#[derive(Clone)]
pub struct Either {
    pub yes: Rc<Cell<bool>>,
    pub no: Rc<Cell<bool>>,
}

impl Either {
    fn new() -> Self {
        Self {
            yes: Rc::new(Cell::new(false)),
            no: Rc::new(Cell::new(true)),
        }
    }

    fn set(&self, yes: bool) {
        self.yes.set(yes);
        self.no.set(!yes);
    }
}

#[derive(Clone)]
pub struct WindowShape {
    /// The side panel is below the music rather than beside it. A phone on
    /// its side stays side by side even when narrow: it has no height to
    /// share out.
    pub stacked: Either,
    /// The side panel shows its controls before its instructions: it is
    /// stacked, or the window is short, so not all of it fits at once.
    pub controls_first: Either,
    /// The bottom bar uses its short buttons.
    pub compact_bar: Either,
}

impl WindowShape {
    /// A desktop window, until the first layout.
    pub fn new() -> Self {
        Self {
            stacked: Either::new(),
            controls_first: Either::new(),
            compact_bar: Either::new(),
        }
    }

    pub fn set_window(&self, window: Size) {
        let stacked = window.width < STACKED_BELOW && window.height > window.width;
        self.stacked.set(stacked);
        self.controls_first
            .set(stacked || window.height < CONTROLS_FIRST_BELOW);
        self.compact_bar.set(window.width < COMPACT_BAR_BELOW);
    }
}
