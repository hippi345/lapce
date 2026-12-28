//! Editor wheel routing (lapce#4047): the gutter passes the wheel to the scroll view with floem's
//! default line size. Without the same routing on the editor content, line deltas are converted
//! using a smaller line size and the text moves less.

use std::{cell::Cell, rc::Rc};

use floem::{
    event::{EventPropagation, ScrollDelta, ScrollPhase, ScrollSource, listener},
    headless::{HeadlessHarness, TestRoot},
    kurbo::{Size, Vec2},
    reactive::{RwSignal, SignalGet, SignalUpdate},
    view::View,
    views::{Decorators, Empty, Scroll, Stack, scroll::PropagatePointerWheel},
    HasViewId, ParentView, ViewId,
};

use lapce_app::test_support::editor_content_routes_wheel_to_text;

/// Lines in one wheel notch on Linux/Wayland (floem `Notch::OF_LINUX`).
const LINUX_WHEEL_LINES_PER_NOTCH: f32 = 3.0;
/// Like the editor content before the fix: uses the editor line height for wheel line deltas.
const EDITOR_LINE_HEIGHT: f64 = 20.0;
const DEFAULT_LINE_HEIGHT: f64 = 40.0;

fn wrong_path_delta(wheel: &floem::event::PointerWheelEvent) -> Vec2 {
    let editor_line = Size::new(EDITOR_LINE_HEIGHT, EDITOR_LINE_HEIGHT);
    let mut delta = wheel.scroll_delta(Some(editor_line), None);
    if delta.x == 0.0 && delta.y != 0.0 {
        delta = Vec2::new(delta.y, delta.x);
    }
    delta
}

fn wheel_scroll_offset(route_wheel_like_editor_content: bool, x: f64, y: f64) -> f64 {
    let root = TestRoot::new();
    let wrong_scroll_delta = RwSignal::new(Vec2::ZERO);
    let scroll_id = Rc::new(Cell::<Option<ViewId>>::new(None));
    let measured = Rc::new(Cell::new(0.0_f64));
    let view = {
        let wrong = wrong_scroll_delta;
        let sid = scroll_id.clone();
        let route = route_wheel_like_editor_content;
        let measured = measured.clone();
        let content = Empty::new()
            .style(|s| s.width(200.0).height(5_000.0).flex_shrink(0.0))
            .on_event(listener::PointerWheel, move |cx, wheel| {
                if route {
                    if let Some(id) = sid.get() {
                        return cx.pass_to(id);
                    }
                    EventPropagation::Continue
                } else {
                    wrong.set(wrong_path_delta(wheel));
                    EventPropagation::Stop
                }
            });
        let scroll = Scroll::new(content)
            .scroll_style(|s| s.propagate_pointer_wheel(false))
            .on_scroll(move |shown| measured.set(shown.y0));
        let scroll = if route {
            scroll
        } else {
            scroll.scroll_delta(move || wrong.get())
        };
        scroll_id.set(Some(scroll.id()));
        let scroll_id = scroll.id();
        let gutter = Empty::new()
            .style(|s| s.size(30.0, 100.0))
            .on_event(listener::PointerWheel, move |cx, _| cx.pass_to(scroll_id));
        Stack::horizontal().children((
            gutter,
            scroll
                .style(|s| s.size(200.0, 100.0).set(PropagatePointerWheel, false)),
        ))
    };
    let mut harness = HeadlessHarness::new_with_size(root, view, 260.0, 100.0);
    harness.settle().unwrap();
    harness.wheel(
        x,
        y,
        ScrollDelta::LineDelta(0.0, -LINUX_WHEEL_LINES_PER_NOTCH),
        ScrollPhase::Moved,
        ScrollSource::Wheel,
    );
  for _ in 0..80 {
        harness.advance_clock(std::time::Duration::from_millis(16));
        harness.settle().unwrap();
    }
    measured.get()
}

/// Sends a three-line wheel turn over the editor and checks the scroll matches the gutter.
pub fn editor_wheel_scroll_offset_matches_gutter() {
    let over_gutter = wheel_scroll_offset(true, 15.0, 50.0);
    let over_text = wheel_scroll_offset(editor_content_routes_wheel_to_text(), 80.0, 50.0);

    let expected = DEFAULT_LINE_HEIGHT * f64::from(LINUX_WHEEL_LINES_PER_NOTCH);
    assert!(
        (over_gutter - expected).abs() < 0.5,
        "gutter should scroll {expected} px, got {over_gutter}"
    );
    assert_eq!(
        over_text, over_gutter,
        "editor content scroll {over_text} should match gutter {over_gutter}"
    );
}