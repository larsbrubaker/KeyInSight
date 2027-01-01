//! How the panel's sections fill the room the panel has: at the desktop
//! window's size exactly as the Swift column did, scrolling when they don't
//! fit, and in a different order in a narrow or short window.

use std::cell::Cell;
use std::rc::Rc;

use agg_gui::draw_ctx::DrawCtx;
use agg_gui::event::{Event, EventResult};
use agg_gui::geometry::{Rect, Size};
use agg_gui::widget::Widget;
use agg_gui::widgets::{Conditional, FlexColumn, ScrollView, Separator, Spacer};

use crate::ui::window_shape::WindowShape;

use super::header::header_title;
use super::Engine;

/// The Swift panel's section spacing and padding.
const SPACING: f64 = 14.0;

/// The sections, top to bottom, as the desktop panel shows them.
pub(super) struct Sections {
    pub header: Box<dyn Widget>,
    pub status: Box<dyn Widget>,
    pub instructions: Box<dyn Widget>,
    pub controls: Box<dyn Widget>,
    pub setup: Box<dyn Widget>,
    pub footer: Box<dyn Widget>,
}

/// Where the spring is in the column, in either order: a flex factor
/// belongs to a slot, so the reordering leaves this one alone.
const SPRING: usize = 5;

/// The desktop column's slots (header, divider, status, instructions,
/// controls, spring, divider, setup, footer) in the order they have where
/// the panel is short ([`WindowShape::controls_first`]): what you do while
/// playing first, what you set up last. The divider under the header is
/// hidden there.
const CONTROLS_FIRST_ORDER: [usize; 9] = [0, 1, 2, 4, 6, SPRING, 8, 7, 3];

/// The scrolling panel.
pub(super) struct PanelScroll {
    bounds: Rect,
    /// One [`ScrollView`] of a [`PanelBody`].
    children: Vec<Box<dyn Widget>>,
    engine: Engine,
    /// The height the body has to fill.
    room: Rc<Cell<f64>>,
    offset: Rc<Cell<f64>>,
    /// The activity the panel last showed.
    title: String,
}

impl PanelScroll {
    pub(super) fn new(engine: &Engine, shape: &WindowShape, sections: Sections) -> Self {
        let room = Rc::new(Cell::new(0.0));
        let offset = Rc::new(Cell::new(0.0));
        let body = PanelBody::new(shape, sections, Rc::clone(&room));
        let scroll = ScrollView::new(Box::new(body)).with_offset_cell(Rc::clone(&offset));
        Self {
            bounds: Rect::default(),
            children: vec![Box::new(scroll)],
            engine: Rc::clone(engine),
            room,
            offset,
            title: String::new(),
        }
    }
}

impl Widget for PanelScroll {
    fn type_name(&self) -> &'static str {
        "PanelScroll"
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
        // A new song or exercise starts at the top: the Library and Drill
        // buttons that lead to it are further down than its Hear It.
        let title = header_title(&self.engine.borrow());
        if title != self.title {
            self.title = title;
            self.offset.set(0.0);
        }
        self.room.set(available.height);
        let scroll = &mut self.children[0];
        scroll.layout(available);
        scroll.set_bounds(Rect::new(0.0, 0.0, available.width, available.height));
        available
    }

    fn paint(&mut self, _: &mut dyn DrawCtx) {}
    fn on_event(&mut self, _: &Event) -> EventResult {
        EventResult::Ignored
    }
}

/// The column of sections inside the scroll view.
struct PanelBody {
    bounds: Rect,
    /// One `FlexColumn` of the nine slots.
    children: Vec<Box<dyn Widget>>,
    shape: WindowShape,
    room: Rc<Cell<f64>>,
    /// Whether the spring pushes setup and footer to the bottom.
    spring: Rc<Cell<bool>>,
    is_controls_first: bool,
}

impl PanelBody {
    fn new(shape: &WindowShape, sections: Sections, room: Rc<Cell<f64>>) -> Self {
        let divider = || Box::new(Separator::horizontal().with_line_inset(0.0));
        let spring = Rc::new(Cell::new(false));
        let column = FlexColumn::new()
            .with_gap(SPACING)
            .with_padding(SPACING)
            .add(sections.header)
            .add(Box::new(Conditional::new(
                Rc::clone(&shape.controls_first.no),
                divider(),
            )))
            .add(sections.status)
            .add(sections.instructions)
            .add(sections.controls)
            .add_flex(
                Box::new(Conditional::new(
                    Rc::clone(&spring),
                    Box::new(Spacer::new()),
                )),
                1.0,
            )
            .add(divider())
            .add(sections.setup)
            .add(sections.footer);
        Self {
            bounds: Rect::default(),
            children: vec![Box::new(column)],
            shape: shape.clone(),
            room,
            spring,
            is_controls_first: false,
        }
    }

    /// Put the column's slots in the order the window's shape asks for.
    fn reorder(&mut self, controls_first: bool) {
        if controls_first == self.is_controls_first {
            return;
        }
        self.is_controls_first = controls_first;
        let slots = self.children[0].children_mut();
        let mut taken: Vec<_> = slots.drain(..).map(Some).collect();
        let mut reordered: Vec<Option<Box<dyn Widget>>> = Vec::new();
        reordered.resize_with(taken.len(), || None);
        for (to, &from) in CONTROLS_FIRST_ORDER.iter().enumerate() {
            let (from, to) = if controls_first { (from, to) } else { (to, from) };
            reordered[to] = taken[from].take();
        }
        slots.extend(reordered.into_iter().flatten());
    }
}

impl Widget for PanelBody {
    fn type_name(&self) -> &'static str {
        "PanelBody"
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
        let controls_first = self.shape.controls_first.yes.get();
        self.reorder(controls_first);
        let room = self.room.get();
        let column = &mut self.children[0];

        // The sections' own height, without the spring, which takes a gap
        // of its own once it is there.
        self.spring.set(false);
        let natural = column.layout(available).height;
        let height = if !controls_first && natural + SPACING <= room {
            self.spring.set(true);
            room
        } else {
            natural
        };
        column.layout(Size::new(available.width, height));
        column.set_bounds(Rect::new(0.0, 0.0, available.width, height));
        Size::new(available.width, height)
    }

    fn paint(&mut self, _: &mut dyn DrawCtx) {}
    fn on_event(&mut self, _: &Event) -> EventResult {
        EventResult::Ignored
    }
}
