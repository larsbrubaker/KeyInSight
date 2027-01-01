//! Layout tests of the whole app on a phone, upright and on its side.
//!
//! Beside the music, the side panel's 300-wide column left an upright phone
//! a 75-wide strip of notes, and the bottom bar's last buttons were off the
//! right edge. These run in their own process because the phone profile,
//! which makes every control a finger's height, is process-wide.

use agg_gui::geometry::{Rect, Size};
use agg_gui::input_profile::{set_input_profile, InputProfile, MOBILE_UX_SCALE};
use agg_gui::widget::InspectorNode;
use agg_gui::App;

use keyinsight_core::engine::InputSource;
use keyinsight_core::score::RepertoireLibrary;
use keyinsight_core::ui::{
    build_keyinsight_app, KeyInSightHandles, KeyInSightPlatform, UiFonts,
};

struct NoopPlatform;
impl KeyInSightPlatform for NoopPlatform {}

const PHONE: Size = Size { width: 375.0, height: 812.0 };
/// The same phone inside a browser's own bars.
const PHONE_IN_BROWSER: Size = Size { width: 375.0, height: 660.0 };
const SMALL_PHONE: Size = Size { width: 320.0, height: 568.0 };
const PHONE_ON_ITS_SIDE: Size = Size { width: 812.0, height: 375.0 };
const SMALL_PHONE_ON_ITS_SIDE: Size = Size { width: 667.0, height: 375.0 };

const UPRIGHT: [Size; 3] = [PHONE, PHONE_IN_BROWSER, SMALL_PHONE];

struct Phone {
    app: App,
    handles: KeyInSightHandles,
}

impl Phone {
    /// In training, the state the app opens in.
    fn training() -> Self {
        // As the web shell sets a phone up.
        set_input_profile(InputProfile::MobileIOS);
        agg_gui::ux_scale::set_ux_scale(MOBILE_UX_SCALE);
        let (app, handles) = build_keyinsight_app(UiFonts::bundled(), NoopPlatform);
        Self { app, handles }
    }

    /// Playing a song, which adds Restart and the bar's Resume Training.
    fn playing_a_song() -> Self {
        let phone = Self::training();
        phone.start_song();
        phone
    }

    fn start_song(&self) {
        let piece = RepertoireLibrary::bundled()
            .into_iter()
            .find(|p| p.slug == "minuet-in-g")
            .expect("bundled minuet-in-g");
        self.handles.engine.borrow_mut().start_piece(piece);
    }

    /// What is showing on a screen of `size` CSS pixels.
    fn turned_to(&mut self, size: Size) -> Screen {
        for _ in 0..3 {
            self.app.layout(size);
            self.handles.tick();
        }
        let logical = |px: f64| px / MOBILE_UX_SCALE;
        Screen {
            nodes: showing(self.app.collect_inspector_nodes()),
            window: Rect::new(0.0, 0.0, logical(size.width), logical(size.height)),
        }
    }
}

/// `nodes` less the hidden widgets and everything inside them.
fn showing(mut nodes: Vec<InspectorNode>) -> Vec<InspectorNode> {
    let mut hidden_depth: Option<usize> = None;
    nodes.retain(|node| {
        if hidden_depth.is_some_and(|depth| node.depth > depth) {
            return false;
        }
        hidden_depth = (!node.visible).then_some(node.depth);
        node.visible
    });
    nodes
}

struct Screen {
    nodes: Vec<InspectorNode>,
    window: Rect,
}

impl Screen {
    fn index_of(&self, type_name: &str) -> usize {
        self.nodes
            .iter()
            .position(|n| n.type_name == type_name)
            .unwrap_or_else(|| panic!("the app shows a {type_name}"))
    }

    fn rect_of(&self, type_name: &str) -> Rect {
        self.nodes[self.index_of(type_name)].screen_bounds
    }

    /// The widgets inside the panel's scroll view.
    fn panel_nodes(&self) -> Vec<&InspectorNode> {
        let index = self.index_of("ScrollView");
        self.nodes[index + 1..]
            .iter()
            .take_while(|n| n.depth > self.nodes[index].depth)
            .collect()
    }

    fn button(&self, label: &str) -> Rect {
        self.nodes
            .iter()
            .find(|n| n.type_name == "Button" && label_of(n) == label)
            .unwrap_or_else(|| panic!("the app shows a {label:?} button"))
            .screen_bounds
    }

    /// The bottom bar's buttons and player picker.
    fn bar_controls(&self) -> Vec<&InspectorNode> {
        let index = self.index_of("ComboBox");
        self.nodes[index..]
            .iter()
            .filter(|n| n.type_name == "Button" || n.type_name == "ComboBox")
            .collect()
    }

    /// The top of the bottom bar: the divider drawn just before it.
    fn bar_top(&self) -> f64 {
        let bar = &self.nodes[..self.index_of("ComboBox")];
        let divider = bar.iter().rfind(|n| n.type_name == "Separator");
        divider.expect("a divider above the bar").screen_bounds.y
    }
}

fn label_of(node: &InspectorNode) -> &str {
    node.properties
        .iter()
        .find(|(key, _)| *key == "label")
        .map_or("", |(_, value)| value.as_str())
}

/// `inner` lies inside `outer`, but for the half pixel snapping can add.
fn inside(outer: Rect, inner: Rect) -> bool {
    inner.width > 0.0
        && inner.height > 0.0
        && inner.x >= outer.x - 1.0
        && inner.y >= outer.y - 1.0
        && inner.x + inner.width <= outer.x + outer.width + 1.0
        && inner.y + inner.height <= outer.y + outer.height + 1.0
}

fn overlap(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

/// The music has the whole width and most of the height.
#[test]
fn upright_the_music_has_the_full_width_and_half_the_height() {
    for size in UPRIGHT {
        for mut phone in [Phone::training(), Phone::playing_a_song()] {
            let screen = phone.turned_to(size);
            let music = screen.rect_of("NotationWidget");
            assert!(
                (music.width - screen.window.width).abs() <= 1.0,
                "{size:?}: the music is {music:?} in {:?}",
                screen.window
            );
            let above_bar = screen.window.height - screen.bar_top();
            assert!(
                music.height >= 0.54 * above_bar,
                "{size:?}: the music is {music:?} of the {above_bar} above the bar"
            );
        }
    }
}

/// The buttons used while playing are in the panel without scrolling to
/// them, in every input mode.
#[test]
fn upright_the_playing_buttons_show_without_scrolling() {
    let mut phone = Phone::playing_a_song();
    let screen = phone.turned_to(PHONE);
    let panel = screen.rect_of("ScrollView");
    for label in ["Hear It", "Restart"] {
        let button = screen.button(label);
        assert!(inside(panel, button), "{label} {button:?} in {panel:?}");
    }

    phone
        .handles
        .engine
        .borrow_mut()
        .set_input_source(InputSource::SelfVerify);
    let screen = phone.turned_to(PHONE);
    let nailed = screen.button("Nailed It");
    assert!(inside(panel, nailed), "Nailed It {nailed:?} in {panel:?}");
}

/// The music's box does not change with what the panel holds, so the page
/// is not engraved again under the player.
#[test]
fn upright_the_music_keeps_its_box_as_the_panel_changes() {
    let mut phone = Phone::training();
    let training = phone.turned_to(PHONE).rect_of("NotationWidget");
    phone.start_song();
    assert_eq!(phone.turned_to(PHONE).rect_of("NotationWidget"), training);
    for source in [InputSource::SelfVerify, InputSource::Microphone] {
        phone.handles.engine.borrow_mut().set_input_source(source);
        assert_eq!(phone.turned_to(PHONE).rect_of("NotationWidget"), training);
    }
}

/// Every button of the bottom bar is on the screen and none covers
/// another, whichever way the phone is held.
#[test]
fn every_bar_button_is_on_the_screen() {
    for size in [
        PHONE,
        PHONE_IN_BROWSER,
        SMALL_PHONE,
        PHONE_ON_ITS_SIDE,
        SMALL_PHONE_ON_ITS_SIDE,
    ] {
        for (mut phone, count) in [(Phone::training(), 7), (Phone::playing_a_song(), 8)] {
            let screen = phone.turned_to(size);
            let bar = Rect::new(0.0, 0.0, screen.window.width, screen.bar_top());
            let controls = screen.bar_controls();
            // The picker; rename, add, settings; Keys, Progress, About, and
            // Resume Training once there is something to resume from.
            assert_eq!(controls.len(), count, "{size:?}");
            for (i, a) in controls.iter().enumerate() {
                let rect = a.screen_bounds;
                assert!(
                    inside(bar, rect),
                    "{size:?}: {:?} {rect:?} is outside the bar {bar:?}",
                    label_of(a)
                );
                for b in &controls[i + 1..] {
                    assert!(!overlap(rect, b.screen_bounds), "{size:?}: bar buttons overlap");
                }
            }
        }
    }
}

/// Upright, the bar is never more than two lines, on the smallest phone
/// with Resume Training showing too.
#[test]
fn upright_the_bar_takes_two_lines() {
    for size in UPRIGHT {
        let screen = Phone::playing_a_song().turned_to(size);
        let mut lines: Vec<i64> = screen
            .bar_controls()
            .iter()
            .map(|n| (n.screen_bounds.y + n.screen_bounds.height / 2.0) as i64)
            .collect();
        lines.sort_unstable();
        // The picker is a little shorter than the buttons on its line.
        lines.dedup_by(|a, b| (*a - *b).abs() < 15);
        assert_eq!(lines.len(), 2, "{size:?}: bar lines at {lines:?}");
    }
}

/// On its side, Hear It is whole at rest: the instructions, which push it
/// off a short panel, come after it.
#[test]
fn on_its_side_hear_it_shows_without_scrolling() {
    for size in [PHONE_ON_ITS_SIDE, SMALL_PHONE_ON_ITS_SIDE] {
        let screen = Phone::playing_a_song().turned_to(size);
        let (panel, button) = (screen.rect_of("ScrollView"), screen.button("Hear It"));
        assert!(inside(panel, button), "{size:?}: Hear It {button:?} in {panel:?}");
    }
}

/// Nothing in the panel runs past the sides of the phone.
#[test]
fn upright_the_panel_fits_the_width() {
    for size in UPRIGHT {
        for mut phone in [Phone::training(), Phone::playing_a_song()] {
            let screen = phone.turned_to(size);
            for node in screen.panel_nodes() {
                let b = node.screen_bounds;
                assert!(
                    b.x >= 0.0 && b.x + b.width <= screen.window.width + 1.0,
                    "{size:?}: {} {:?} {b:?}",
                    node.type_name,
                    label_of(node)
                );
            }
        }
    }
}

/// On its side the phone is too short for the panel: it scrolls from the
/// header past the activity buttons to the end of the instructions.
#[test]
fn on_its_side_the_panel_scrolls_to_everything() {
    for size in [PHONE_ON_ITS_SIDE, SMALL_PHONE_ON_ITS_SIDE] {
        let mut phone = Phone::playing_a_song();
        let screen = phone.turned_to(size);
        let panel = screen.rect_of("ScrollView");
        let music = screen.rect_of("NotationWidget");
        assert!(music.x + music.width <= panel.x, "side by side at {size:?}");

        let header = screen.rect_of("DynamicLabel");
        assert!(inside(panel, header), "the title {header:?} in {panel:?}");
        assert!(!inside(panel, screen.button("Survival")));

        // A wheel over the panel, as a finger's pan also ends up.
        let wheel_x = (panel.x + 20.0) * MOBILE_UX_SCALE;
        let wheel_y = size.height / 3.0;
        let mut unseen = vec!["Library", "Drill", "Free Play", "Survival"];
        for _ in 0..20 {
            phone.app.on_mouse_wheel(wheel_x, wheel_y, -1.0);
            let screen = phone.turned_to(size);
            unseen.retain(|label| !inside(panel, screen.button(label)));
        }
        assert!(unseen.is_empty(), "{size:?}: never on screen: {unseen:?}");
        let screen = phone.turned_to(size);
        let instructions = screen.panel_nodes();
        let instructions = instructions.iter().rfind(|n| n.type_name == "Container");
        let end = instructions.expect("the instructions box").screen_bounds;
        assert!(end.y >= panel.y, "{size:?}: the panel ends at {end:?}");

        // A song chosen from down there opens with its title and Hear It.
        phone.handles.engine.borrow_mut().resume_training();
        let screen = phone.turned_to(size);
        assert!(inside(panel, screen.rect_of("DynamicLabel")));
    }
}

/// Turning the phone re-flows the app, and turning it back restores it.
#[test]
fn turning_the_phone_and_back_restores_the_layout() {
    let rects = |screen: &Screen| -> Vec<(&'static str, Rect)> {
        let nodes = screen.nodes.iter();
        nodes.map(|n| (n.type_name, n.screen_bounds)).collect()
    };
    let mut phone = Phone::playing_a_song();
    let upright = phone.turned_to(PHONE);
    let side = phone.turned_to(PHONE_ON_ITS_SIDE);
    let upright_again = phone.turned_to(PHONE);
    let side_again = phone.turned_to(PHONE_ON_ITS_SIDE);
    assert!(upright.rect_of("ScrollView").y < upright.rect_of("NotationWidget").y);
    assert_eq!(side.rect_of("ScrollView").y, side.rect_of("NotationWidget").y);
    assert_eq!(rects(&upright), rects(&upright_again));
    assert_eq!(rects(&side), rects(&side_again));
}
