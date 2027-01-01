//! Layout tests of the whole app at the desktop's size, where it keeps the
//! Swift window's geometry, and between that and a narrow window. The
//! phone's own sizes and finger-sized controls are in
//! `tests/phone_layout.rs`: they need the process-wide phone profile.

use agg_gui::geometry::Size;
use agg_gui::widget::InspectorNode;
use agg_gui::App;

use crate::score::RepertoireLibrary;
use crate::ui::app::{build_keyinsight_app, KeyInSightHandles, KeyInSightPlatform};
use crate::ui::fonts::UiFonts;
use crate::ui::sheets::layout_test_support::{describe, first_of_type, without_hidden};

struct NoopPlatform;
impl KeyInSightPlatform for NoopPlatform {}

const DESKTOP: Size = Size { width: 1180.0, height: 640.0 };
const NARROW: Size = Size { width: 400.0, height: 800.0 };

struct TestApp {
    app: App,
    handles: KeyInSightHandles,
}

impl TestApp {
    /// In training, the state the app opens in.
    fn training() -> Self {
        let (app, handles) = build_keyinsight_app(UiFonts::bundled(), NoopPlatform);
        Self { app, handles }
    }

    /// Playing a song, which adds Restart and the bar's Resume Training.
    fn playing_a_song() -> Self {
        let this = Self::training();
        let piece = RepertoireLibrary::bundled()
            .into_iter()
            .find(|p| p.slug == "minuet-in-g")
            .expect("bundled minuet-in-g");
        this.handles.engine.borrow_mut().start_piece(piece);
        this
    }

    /// What is showing in a window of `size`, as the shell's frame loop
    /// leaves it.
    fn nodes_at(&mut self, size: Size) -> Vec<InspectorNode> {
        for _ in 0..3 {
            self.app.layout(size);
            self.handles.tick();
        }
        without_hidden(self.app.collect_inspector_nodes())
    }
}

/// The rects of the widgets whose place does not depend on the exercise
/// that was drawn.
fn fixed_geometry(nodes: &[InspectorNode]) -> Vec<String> {
    const TYPES: [&str; 7] = [
        "Button",
        "ComboBox",
        "InfoRows",
        "NotationWidget",
        "PianoStripWidget",
        "SegmentedControl",
        "Separator",
    ];
    let fixed: Vec<_> = nodes
        .iter()
        .filter(|n| TYPES.contains(&n.type_name))
        .collect();
    describe(&fixed).lines().map(str::to_string).collect()
}

/// The desktop window as it was before narrow windows had a layout of their
/// own, which must not move it by a pixel.
const TRAINING: &[&str] = &[
    r#"NotationWidget [0.0,45.0 879.0x595.0] """#,
    r#"PianoStripWidget [0.0,45.0 879.0x0.0] """#,
    r#"Separator [879.0,45.0 1.0x595.0] """#,
    r#"Separator [894.0,546.0 272.0x1.0] """#,
    r#"InfoRows [894.0,512.0 272.0x20.0] """#,
    r#"Button [894.0,368.0 272.0x24.0] "Hear It""#,
    r#"Separator [894.0,257.0 272.0x1.0] """#,
    r#"SegmentedControl [933.0,219.0 232.0x24.0] """#,
    r#"SegmentedControl [944.0,187.0 149.0x24.0] """#,
    r#"SegmentedControl [941.0,155.0 199.0x24.0] """#,
    r#"Button [894.0,91.0 132.0x24.0] "Library""#,
    r#"Button [1034.0,91.0 132.0x24.0] "Drill""#,
    r#"Button [894.0,59.0 132.0x24.0] "Free Play""#,
    r#"Button [1034.0,59.0 132.0x24.0] "Survival""#,
    r#"Separator [0.0,44.0 1180.0x1.0] """#,
    r#"ComboBox [38.0,12.0 150.0x24.0] """#,
    r#"Button [198.0,12.0 21.8x24.0] """#,
    r#"Button [230.0,12.0 25.8x24.0] """#,
    r#"Button [266.0,12.0 21.8x24.0] """#,
    r#"Button [919.0,12.0 64.8x24.0] "Keys""#,
    r#"Button [994.0,12.0 93.0x24.0] "Progress""#,
    r#"Button [1097.0,12.0 69.0x24.0] "About""#,
];
const SONG: &[&str] = &[
    r#"NotationWidget [0.0,45.0 879.0x595.0] """#,
    r#"PianoStripWidget [0.0,45.0 879.0x0.0] """#,
    r#"Separator [879.0,45.0 1.0x595.0] """#,
    r#"Separator [894.0,546.0 272.0x1.0] """#,
    r#"InfoRows [894.0,512.0 272.0x20.0] """#,
    r#"Button [894.0,368.0 272.0x24.0] "Hear It""#,
    r#"Button [894.0,336.0 272.0x24.0] "Restart""#,
    r#"Separator [894.0,225.0 272.0x1.0] """#,
    r#"SegmentedControl [933.0,187.0 232.0x24.0] """#,
    r#"SegmentedControl [944.0,155.0 149.0x24.0] """#,
    r#"Button [894.0,91.0 132.0x24.0] "Library""#,
    r#"Button [1034.0,91.0 132.0x24.0] "Drill""#,
    r#"Button [894.0,59.0 132.0x24.0] "Free Play""#,
    r#"Button [1034.0,59.0 132.0x24.0] "Survival""#,
    r#"Separator [0.0,44.0 1180.0x1.0] """#,
    r#"ComboBox [38.0,12.0 150.0x24.0] """#,
    r#"Button [198.0,12.0 21.8x24.0] """#,
    r#"Button [230.0,12.0 25.8x24.0] """#,
    r#"Button [266.0,12.0 21.8x24.0] """#,
    r#"Button [769.0,12.0 64.8x24.0] "Keys""#,
    r#"Button [844.0,12.0 140.0x24.0] "Resume Training""#,
    r#"Button [994.0,12.0 93.0x24.0] "Progress""#,
    r#"Button [1097.0,12.0 69.0x24.0] "About""#,
];

#[test]
fn desktop_window_keeps_its_geometry() {
    assert_eq!(fixed_geometry(&TestApp::training().nodes_at(DESKTOP)), TRAINING);
    assert_eq!(fixed_geometry(&TestApp::playing_a_song().nodes_at(DESKTOP)), SONG);
}

/// Dragged narrow and wide again, the window is the one that was never
/// narrow, down to the order of the panel's sections.
#[test]
fn desktop_window_dragged_narrow_and_back_is_unchanged() {
    let mut app = TestApp::playing_a_song();
    let narrow = app.nodes_at(NARROW);
    assert_eq!(first_of_type(&narrow, "NotationWidget").screen_bounds.width, NARROW.width);
    assert_eq!(fixed_geometry(&app.nodes_at(DESKTOP)), SONG);
    let again = app.nodes_at(NARROW);
    assert_eq!(fixed_geometry(&again), fixed_geometry(&narrow));
}
