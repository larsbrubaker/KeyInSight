//! Layout regression tests for the Library sheet.
//!
//! The sheet's chrome is built out of flex containers whose natural
//! heights decide how much room is left for the song list. When one of
//! the fixed rows reports "fill everything" instead of its own height,
//! the list and the footer are pushed off the bottom of the 700×560
//! panel and the sheet renders as a header plus a full-height search
//! box — the `--library` screenshot bug. These tests lay the real sheet
//! out and assert on the resulting screen rectangles.

use std::cell::RefCell;
use std::rc::Rc;

use agg_gui::geometry::{Rect, Size};
use agg_gui::widget::{InspectorNode, Widget};

use super::{build_library_sheet, SHEET_SIZE};
use crate::ui::app::{KeyInSightPlatform, SharedPlatform};
use crate::ui::fonts::UiFonts;
use crate::ui::sheets::layout_test_support::{
    all_of_type, contains, describe, first_of_type, laid_out_nodes, laid_out_nodes_at,
    nodes_outside_panel, panel_rect, property, WINDOW,
};
use crate::ui::side_panel::{open_cell, test_engine, SidePanelCells};

/// Exercise the desktop header with both import buttons.
struct TestPlatform;
impl KeyInSightPlatform for TestPlatform {
    fn supports_pdf_import(&self) -> bool {
        true
    }
    fn supports_musicxml_import(&self) -> bool {
        true
    }
}

/// A phone held upright, and the same phone turned.
const PHONE: Size = Size {
    width: 375.0,
    height: 812.0,
};
const PHONE_LANDSCAPE: Size = Size {
    width: 812.0,
    height: 375.0,
};

/// Build the sheet and open it exactly as `KeyInSightHandles::open_library`
/// does (bump the generation, then set the visibility cell).
fn opened_sheet() -> Box<dyn Widget> {
    let engine = Rc::new(RefCell::new(test_engine()));
    let fonts = UiFonts::bundled();
    let cells = SidePanelCells::new();
    let platform: SharedPlatform = Rc::new(TestPlatform);
    let sheet = build_library_sheet(&engine, &fonts, &cells, &platform);

    cells.library_generation.set(cells.library_generation.get() + 1);
    open_cell(&cells.show_library);
    sheet
}

/// The opened sheet laid out at the shared [`WINDOW`] size.
fn opened_sheet_nodes() -> Vec<InspectorNode> {
    laid_out_nodes(&mut opened_sheet())
}

/// Everything inside the song list's ScrollView.
fn list_nodes(nodes: &[InspectorNode]) -> Vec<&InspectorNode> {
    let index = nodes
        .iter()
        .position(|node| node.type_name == "ScrollView")
        .expect("the sheet contains a ScrollView");
    nodes[index + 1..]
        .iter()
        .take_while(|node| node.depth > nodes[index].depth)
        .collect()
}

/// The list's labels and buttons that run past the panel's left or right
/// edge. Rows scroll vertically, so only the horizontal extent counts.
fn list_nodes_past_the_sides(nodes: &[InspectorNode]) -> Vec<&InspectorNode> {
    let panel = panel_rect(nodes);
    list_nodes(nodes)
        .into_iter()
        .filter(|node| {
            let b = node.screen_bounds;
            b.x < panel.x || b.x + b.width > panel.x + panel.width
        })
        .collect()
}

/// The panel is the Swift `idealWidth: 700, idealHeight: 560` frame,
/// centered in the window.
#[test]
fn panel_is_the_swift_ideal_frame() {
    let nodes = opened_sheet_nodes();
    let panel = panel_rect(&nodes);
    assert_eq!(panel.width, SHEET_SIZE.width);
    assert_eq!(panel.height, SHEET_SIZE.height);
    assert!(
        contains(Rect::new(0.0, 0.0, WINDOW.width, WINDOW.height), panel),
        "panel {panel:?} must sit inside the window"
    );
}

/// The hands filter is a real control on the toolbar row, not a
/// zero-sized or off-panel widget.
#[test]
fn hands_filter_lays_out_inside_the_panel() {
    let nodes = opened_sheet_nodes();
    let panel = panel_rect(&nodes);
    let segmented = first_of_type(&nodes, "SegmentedControl").screen_bounds;
    assert!(
        segmented.width > 0.0 && segmented.height > 0.0,
        "the All/One hand/Two hands filter must have a non-zero size, got {segmented:?}"
    );
    assert!(
        contains(panel, segmented),
        "the hands filter {segmented:?} must sit inside the panel {panel:?}"
    );
}

/// The toolbar row keeps its natural height so the list below it gets
/// the rest of the panel — the regression that made the search box fill
/// the sheet.
#[test]
fn song_list_gets_the_space_below_the_toolbar() {
    let nodes = opened_sheet_nodes();
    let panel = panel_rect(&nodes);
    let scroll = first_of_type(&nodes, "ScrollView").screen_bounds;
    assert!(
        scroll.height > SHEET_SIZE.height / 2.0,
        "the song list must own most of the panel height, got {scroll:?}"
    );
    assert!(
        contains(panel, scroll),
        "the song list {scroll:?} must sit inside the panel {panel:?}"
    );
}

/// At least one bundled song row is laid out where the user can see it.
#[test]
fn at_least_one_song_row_is_visible_in_the_panel() {
    let nodes = opened_sheet_nodes();
    let panel = panel_rect(&nodes);
    let scroll_index = nodes
        .iter()
        .position(|node| node.type_name == "ScrollView")
        .expect("the sheet contains a ScrollView");
    let scroll_depth = nodes[scroll_index].depth;
    // Depth-first order: the ScrollView's descendants follow it until the
    // depth drops back to its own.
    let rows = nodes[scroll_index + 1..]
        .iter()
        .take_while(|node| node.depth > scroll_depth)
        .filter(|node| {
            node.depth == scroll_depth + 2
                && node.screen_bounds.width > 0.0
                && node.screen_bounds.height > 0.0
                && contains(panel, node.screen_bounds)
        })
        .count();
    assert!(
        rows > 0,
        "at least one song row must be laid out inside the panel {panel:?}"
    );
}

/// Nothing outside the list's clipped content may leave the panel.
#[test]
fn nothing_is_laid_out_off_the_panel() {
    let nodes = opened_sheet_nodes();
    let outside = nodes_outside_panel(&nodes);
    assert!(
        outside.is_empty(),
        "widgets laid out off the panel:\n{}",
        describe(&outside)
    );
}

/// On a phone the search box gets a row of its own, wide enough to type in.
#[test]
fn phone_search_field_has_a_useful_width() {
    let nodes = laid_out_nodes_at(&mut opened_sheet(), PHONE);
    let panel = panel_rect(&nodes);
    let field = first_of_type(&nodes, "TextField").screen_bounds;
    assert!(
        field.width >= 200.0 && contains(panel, field),
        "the search field {field:?} must be usable inside the panel {panel:?}"
    );
}

/// The header buttons, hands filter and Sort picker all stay on the panel
/// at phone width, and none of them covers another.
#[test]
fn phone_header_and_toolbar_stay_inside_the_panel() {
    let nodes = laid_out_nodes_at(&mut opened_sheet(), PHONE);
    let outside = nodes_outside_panel(&nodes);
    assert!(
        outside.is_empty(),
        "widgets laid out off the phone panel:\n{}",
        describe(&outside)
    );

    let scroll = first_of_type(&nodes, "ScrollView").screen_bounds;
    let mut controls = vec![
        first_of_type(&nodes, "TextField"),
        first_of_type(&nodes, "SegmentedControl"),
        first_of_type(&nodes, "ComboBox"),
    ];
    for label in ["Import PDF…", "Import MusicXML…", "Done"] {
        controls.extend(
            all_of_type(&nodes, "Button")
                .into_iter()
                .filter(|node| property(node, "label") == Some(label)),
        );
    }
    assert_eq!(controls.len(), 6, "{}", describe(&controls));
    for (i, a) in controls.iter().enumerate() {
        let a_rect = a.screen_bounds;
        assert!(
            a_rect.width > 0.0 && a_rect.y >= scroll.y + scroll.height,
            "{} must sit above the song list {scroll:?}",
            describe(&[a])
        );
        for b in &controls[i + 1..] {
            assert!(
                !overlap(a_rect, b.screen_bounds),
                "controls overlap:\n{}",
                describe(&[a, b])
            );
        }
    }
}

/// Every song row's text and Play / One hand / Two hands buttons are on
/// the phone panel, and the buttons don't cover the text.
#[test]
fn phone_song_rows_stay_inside_the_panel() {
    let nodes = laid_out_nodes_at(&mut opened_sheet(), PHONE);
    let outside = list_nodes_past_the_sides(&nodes);
    assert!(
        outside.is_empty(),
        "song rows run off the phone panel:\n{}",
        describe(&outside[..outside.len().min(12)])
    );

    let list = list_nodes(&nodes);
    let buttons: Vec<_> = list.iter().filter(|n| n.type_name == "Button").collect();
    let rows = list.iter().filter(|n| n.depth == list[0].depth + 1).count();
    assert!(rows > 0 && buttons.len() >= rows);
    for button in &buttons {
        for label in list.iter().filter(|n| n.type_name == "Label") {
            let (b, l) = (button.screen_bounds, label.screen_bounds);
            assert!(
                contains(b, l) || !overlap(b, l),
                "a button covers text:\n{}",
                describe(&[button, label])
            );
        }
    }
}

/// Turned on its side the phone fits the 700-wide panel.
#[test]
fn phone_landscape_has_nothing_off_the_panel() {
    let nodes = laid_out_nodes_at(&mut opened_sheet(), PHONE_LANDSCAPE);
    let mut outside = nodes_outside_panel(&nodes);
    outside.extend(list_nodes_past_the_sides(&nodes));
    assert!(
        outside.is_empty(),
        "widgets laid out off the landscape panel:\n{}",
        describe(&outside)
    );
}

/// The layout follows the window: an open sheet laid out upright and then
/// at the full size again is the sheet that was never narrow.
#[test]
fn turning_the_phone_relays_an_open_sheet() {
    let mut sheet = opened_sheet();
    let wide = describe(&laid_out_nodes(&mut sheet).iter().collect::<Vec<_>>());
    let narrow = describe(&laid_out_nodes_at(&mut sheet, PHONE).iter().collect::<Vec<_>>());
    let again = describe(&laid_out_nodes(&mut sheet).iter().collect::<Vec<_>>());
    let fresh = laid_out_nodes_at(&mut opened_sheet(), PHONE);
    assert_eq!(narrow, describe(&fresh.iter().collect::<Vec<_>>()));
    assert_eq!(wide, again);
}

fn overlap(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}
