//! `LeadingWrapRow` — a row whose first child takes the spare width, and
//! which breaks onto more lines when its width can't hold it.
//!
//! The bottom bar and the Library's header, toolbar and song rows are each
//! "one stretchy thing, then some controls". On a desktop that is one line;
//! on a phone the controls don't fit beside it, so the leader gets a line of
//! its own and the controls flow below. The choice is made from the width
//! given to each layout, so turning the phone re-flows the row. A control
//! that hides itself takes no room and no gap.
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
    /// The least width the leader accepts beside the controls; `None` keeps
    /// it at its own width, with the spare width after the last control.
    leader_min: Option<f64>,
    gap: f64,
    /// The gap on the lines below the leader's, once the row wraps.
    wrapped_gap: f64,
    last_beside_leader: bool,
    /// The row's height while it is one line; `None` fits the children.
    one_line_height: Option<f64>,
}

impl LeadingWrapRow {
    pub(super) fn new(leader: Box<dyn Widget>, leader_min: f64, gap: f64) -> Self {
        Self {
            leader_min: Some(leader_min),
            ..Self::hugging(leader, gap)
        }
    }

    /// A row whose leader keeps its own width: a label and its control.
    pub(super) fn hugging(leader: Box<dyn Widget>, gap: f64) -> Self {
        Self {
            bounds: Rect::default(),
            children: vec![leader],
            leader_min: None,
            gap,
            wrapped_gap: gap,
            last_beside_leader: false,
            one_line_height: None,
        }
    }

    /// Make the row exactly `height` while it is one line, its children held
    /// to that and hung from the top. Wrapped, they take their own heights
    /// (a finger's, on a phone).
    pub(super) fn with_one_line_height(mut self, height: f64) -> Self {
        self.one_line_height = Some(height);
        self
    }

    /// Set the controls closer together on the lines below the leader's.
    pub(super) fn with_wrapped_gap(mut self, gap: f64) -> Self {
        self.wrapped_gap = gap;
        self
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

    /// Which of the showing children (`shown`, the leader first) go on each
    /// line, top to bottom, given every child's width (the leader's being
    /// its minimum).
    fn lines(&self, shown: &[usize], widths: &[f64], width: f64) -> Vec<Vec<usize>> {
        let one_line = shown.iter().map(|&i| widths[i]).sum::<f64>()
            + self.gap * (shown.len() - 1) as f64;
        if one_line <= width {
            return vec![shown.to_vec()];
        }
        let mut lines = vec![vec![shown[0]]];
        let mut rest = &shown[1..];
        if self.last_beside_leader {
            if let Some((&last, others)) = rest.split_last() {
                lines[0].push(last);
                rest = others;
            }
        }
        let mut used = f64::INFINITY; // nothing joins the leader's line
        for &i in rest {
            if used + self.wrapped_gap + widths[i] <= width {
                used += self.wrapped_gap + widths[i];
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
        let mut widths: Vec<f64> = self
            .children
            .iter_mut()
            .map(|child| child.layout(available).width.round().min(width))
            .collect();
        if let Some(leader_min) = self.leader_min {
            widths[0] = leader_min;
        }
        // Read after measuring: a control hides itself as it is laid out.
        let shown: Vec<usize> = (0..self.children.len())
            .filter(|&i| i == 0 || self.children[i].is_visible())
            .collect();
        let lines = self.lines(&shown, &widths, width);
        let fixed = self.one_line_height.filter(|_| lines.len() == 1);
        let room = fixed.map_or(available.height, |h| h.min(available.height));

        if self.leader_min.is_some() {
            let beside: f64 = lines[0][1..].iter().map(|&i| widths[i] + self.gap).sum();
            widths[0] = (width - beside).max(0.0);
        }
        let heights: Vec<f64> = self
            .children
            .iter_mut()
            .zip(&widths)
            .map(|(child, &w)| child.layout(Size::new(w, room)).height.round())
            .collect();

        let line_heights: Vec<f64> = lines
            .iter()
            .map(|line| line.iter().map(|&i| heights[i]).fold(0.0, f64::max))
            .map(|tallest| fixed.map_or(tallest, |_| room))
            .collect();
        let height = line_heights.iter().sum::<f64>() + LINE_GAP * (lines.len() - 1) as f64;

        // Y-up: the first line is the highest. Children sit on the bottom
        // of their line, as in a `FlexRow`, or hang in a fixed one.
        let mut top = height;
        for (n, (line, line_height)) in lines.iter().zip(&line_heights).enumerate() {
            let gap = if n == 0 { self.gap } else { self.wrapped_gap };
            let line_y = top - line_height;
            let mut x = 0.0;
            for &i in line {
                let child = &mut self.children[i];
                // Arrange the child's own children in the box it gets, not
                // the full height it was measured in.
                child.layout(Size::new(widths[i], heights[i]));
                let y = if fixed.is_some() { top - heights[i] } else { line_y };
                child.set_bounds(Rect::new(x, y, widths[i], heights[i]));
                x += widths[i] + gap;
            }
            top = line_y - LINE_GAP;
        }
        Size::new(width, height)
    }

    fn paint(&mut self, _: &mut dyn DrawCtx) {}
    fn on_event(&mut self, _: &Event) -> EventResult {
        EventResult::Ignored
    }
}
