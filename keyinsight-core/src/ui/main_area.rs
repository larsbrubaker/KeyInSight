//! Everything above the bottom bar: the music and the side panel, beside
//! each other in a wide window (the Swift `HStack`) and one above the other
//! in a narrow, upright one.

use agg_gui::draw_ctx::DrawCtx;
use agg_gui::event::{Event, EventResult};
use agg_gui::geometry::{Rect, Size};
use agg_gui::widget::Widget;
use agg_gui::widgets::{Conditional, Separator};

use crate::ui::side_panel::PANEL_WIDTH;
use crate::ui::window_shape::WindowShape;

/// The stacked panel's share of the height. A fixed share, whatever the
/// panel holds: the music is engraved to fit its box, so a panel that grew
/// and shrank with its buttons would re-engrave the page under the player.
const STACKED_PANEL_SHARE: f64 = 0.45;

/// The most height a stacked panel takes: room for all of it. In a taller
/// window the rest is music.
const STACKED_PANEL_MAX: f64 = 480.0;

const MUSIC: usize = 0;
const DIVIDER_BESIDE: usize = 1;
const DIVIDER_BELOW: usize = 2;
const PANEL: usize = 3;

pub(super) struct MainArea {
    bounds: Rect,
    children: Vec<Box<dyn Widget>>,
    shape: WindowShape,
}

impl MainArea {
    pub(super) fn new(
        music: Box<dyn Widget>,
        panel: Box<dyn Widget>,
        shape: &WindowShape,
    ) -> Self {
        let beside = Separator::vertical().with_line_inset(0.0);
        let below = Separator::horizontal().with_line_inset(0.0);
        Self {
            bounds: Rect::default(),
            children: vec![
                music,
                Box::new(Conditional::new(shape.stacked.no.clone(), Box::new(beside))),
                Box::new(Conditional::new(shape.stacked.yes.clone(), Box::new(below))),
                panel,
            ],
            shape: shape.clone(),
        }
    }

    /// Lay child `index` out in `rect`, on whole pixels like agg-gui's flex
    /// containers.
    fn place(&mut self, index: usize, rect: Rect) {
        let rect = Rect::new(
            rect.x.round(),
            rect.y.round(),
            rect.width.round(),
            rect.height.round(),
        );
        let child = &mut self.children[index];
        child.layout(Size::new(rect.width, rect.height));
        child.set_bounds(rect);
    }
}

impl Widget for MainArea {
    fn type_name(&self) -> &'static str {
        "MainArea"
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
        let Size { width, height } = available;
        if self.shape.stacked.yes.get() {
            let panel = (height * STACKED_PANEL_SHARE)
                .min(STACKED_PANEL_MAX)
                .round();
            let divider = self.children[DIVIDER_BELOW].layout(available).height;
            let music = (height - panel - divider).max(0.0);
            self.place(MUSIC, Rect::new(0.0, panel + divider, width, music));
            self.place(DIVIDER_BESIDE, Rect::default());
            self.place(DIVIDER_BELOW, Rect::new(0.0, panel, width, divider));
            self.place(PANEL, Rect::new(0.0, 0.0, width, panel));
        } else {
            let divider = self.children[DIVIDER_BESIDE].layout(available).width;
            let music = (width - PANEL_WIDTH - divider).max(0.0);
            self.place(MUSIC, Rect::new(0.0, 0.0, music, height));
            self.place(DIVIDER_BESIDE, Rect::new(music, 0.0, divider, height));
            self.place(DIVIDER_BELOW, Rect::default());
            let x = music + divider;
            self.place(PANEL, Rect::new(x, 0.0, PANEL_WIDTH, height));
        }
        available
    }

    fn paint(&mut self, _: &mut dyn DrawCtx) {}
    fn on_event(&mut self, _: &Event) -> EventResult {
        EventResult::Ignored
    }
}
