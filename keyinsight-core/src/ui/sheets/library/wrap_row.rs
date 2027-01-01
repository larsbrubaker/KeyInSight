//! `LeadingWrapRow` — a row whose first child takes the spare width, and
//! which breaks onto more lines when its width can't hold it.
//!
//! The Library's header, toolbar and song rows are each "one stretchy
//! thing, then some controls". On the 700-wide panel that is one line; on
//! a phone the controls don't fit beside it, so the leader gets a line of
//! its own and the controls flow below. The choice is made from the width
//! given to each layout, so turning the phone re-flows an open sheet.
//!
//! agg-gui's `FlowLeftRightWithWrapping` also wraps, but it has no gap
//! between items: spacing them with margins would leave the wrapped lines
//! short of an edge.

use agg_gui::draw_ctx::DrawCtx;
use agg_gui::event::{Event, EventResult};
use agg_gui::geometry::{Rect, Size};
use agg_gui::widget::Widget;

/// Space between wrapped lines.
const LINE_GAP: f64 = 8.0;

pub(super) struct LeadingWrapRow {
    bounds: Rect,
    /// The leader, then the controls at their natural widths.
    children: Vec<Box<dyn Widget>>,
    /// The least width the leader accepts beside the controls.
    leader_min: f64,
    gap: f64,
    last_beside_leader: bool,
}

impl LeadingWrapRow {
    pub(super) fn new(leader: Box<dyn Widget>, leader_min: f64, gap: f64) -> Self {
        Self {
            bounds: Rect::default(),
            children: vec![leader],
            leader_min,
            gap,
            last_beside_leader: false,
        }
    }

    /// When the row wraps, keep the last control on the leader's line (a
    /// sheet's Done stays in the top corner).
    pub(super) fn with_last_beside_leader(mut self) -> Self {
        self.last_beside_leader = true;
        self
    }

    pub(super) fn push(&mut self, control: Box<dyn Widget>) {
        self.children.push(control);
    }

    /// Which children go on each line, top to bottom, given every child's
    /// width (the leader's being its minimum).
    fn lines(&self, widths: &[f64], width: f64) -> Vec<Vec<usize>> {
        let n = widths.len();
        let one_line = widths.iter().sum::<f64>() + self.gap * (n - 1) as f64;
        if one_line <= width {
            return vec![(0..n).collect()];
        }
        let mut lines = vec![vec![0]];
        let mut rest = 1..n;
        if self.last_beside_leader && n > 1 {
            lines[0].push(n - 1);
            rest.end = n - 1;
        }
        let mut used = f64::INFINITY; // nothing joins the leader's line
        for i in rest {
            if used + self.gap + widths[i] <= width {
                used += self.gap + widths[i];
                lines.last_mut().expect("the leader's line").push(i);
            } else {
                used = widths[i];
                lines.push(vec![i]);
            }
        }
        lines
    }
}

impl Widget for LeadingWrapRow {
    fn type_name(&self) -> &'static str {
        "LeadingWrapRow"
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
        let width = available.width.max(0.0);
        // Whole pixels, as agg-gui's flex containers place their children.
        let mut widths = vec![self.leader_min];
        for control in &mut self.children[1..] {
            widths.push(control.layout(available).width.round().min(width));
        }
        let lines = self.lines(&widths, width);

        let beside: f64 = lines[0][1..].iter().map(|&i| widths[i] + self.gap).sum();
        widths[0] = (width - beside).max(0.0);
        let heights: Vec<f64> = self
            .children
            .iter_mut()
            .zip(&widths)
            .map(|(child, &w)| child.layout(Size::new(w, available.height)).height.round())
            .collect();

        let line_heights: Vec<f64> = lines
            .iter()
            .map(|line| line.iter().map(|&i| heights[i]).fold(0.0, f64::max))
            .collect();
        let height = line_heights.iter().sum::<f64>() + LINE_GAP * (lines.len() - 1) as f64;

        // Y-up: the first line is the highest. Children sit on the bottom
        // of their line, as in a `FlexRow`.
        let mut top = height;
        for (line, line_height) in lines.iter().zip(&line_heights) {
            let y = top - line_height;
            let mut x = 0.0;
            for &i in line {
                let child = &mut self.children[i];
                // Arrange the child's own children in the box it gets, not
                // the full height it was measured in.
                child.layout(Size::new(widths[i], heights[i]));
                child.set_bounds(Rect::new(x, y, widths[i], heights[i]));
                x += widths[i] + self.gap;
            }
            top = y - LINE_GAP;
        }
        Size::new(width, height)
    }

    fn paint(&mut self, _: &mut dyn DrawCtx) {}
    fn on_event(&mut self, _: &Event) -> EventResult {
        EventResult::Ignored
    }
}
