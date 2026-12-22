//! Mouse gestures on the page (AC43): the right button held down draws a thin
//! line in `accent`, a label by the pointer names what the drawing does, and
//! letting go does it.

use super::Browser;
use super::relief::{Lift, Relief};
use super::theme::{CORNER, hsla, palette};
use crate::model::gesture::{Gesture, Trail};
use gpui_kit::*;

/// How thick the line is: thin enough to leave the page readable under it.
const LINE: f32 = 2.;
/// How thick the band under the line is.
const UNDER: f32 = 5.;

/// The drawing the picture of the gestures shows: down and then to the right,
/// over the middle of the page of a standard window.
const PICTURE: [(f32, f32); 8] = [
    (640., 250.),
    (642., 320.),
    (639., 390.),
    (641., 450.),
    (648., 466.),
    (662., 471.),
    (740., 470.),
    (860., 468.),
];

fn stroke(points: &[Point<Pixels>], width: f32) -> Path {
    let mut path = PathBuilder::stroke(px(width)).with_style(PathStyle::Stroke(StrokeOptions {
        line_width: width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..StrokeOptions::default()
    }));
    path.move_to(points[0]);
    for point in &points[1..] {
        path.line_to(*point);
    }
    path.build().expect("the pointer gives finite points")
}

fn spot(at: Point<Pixels>) -> (f32, f32) {
    (f32::from(at.x), f32::from(at.y))
}

impl Browser {
    /// The right button went down on the page.
    pub(super) fn begin_gesture(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        if self.data(cx).settings.gestures {
            self.gesture = Some(Trail::new(spot(at)));
        }
    }

    pub(super) fn draw_gesture(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(trail) = &mut self.gesture else {
            return;
        };
        if event.pressed_button == Some(MouseButton::Right) {
            trail.push(spot(event.position));
        } else {
            // The button was let go outside the window: the drawing is lost.
            self.gesture = None;
        }
        cx.notify();
    }

    /// The button was let go: a drawing that means something is done, any
    /// other is dropped, and a press that drew nothing stays a plain click.
    pub(super) fn end_gesture(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(trail) = self.gesture.take() else {
            return;
        };
        cx.notify();
        match trail.gesture() {
            Some(Gesture::Back) => self.go_back(window, cx),
            Some(Gesture::Forward) => self.go_forward(window, cx),
            Some(Gesture::NewTab) => self.open_tab(window, cx),
            Some(Gesture::CloseTab) => self.close_active_tab(window, cx),
            Some(Gesture::Reload) => self.reload(cx),
            None => {}
        }
    }

    /// A drawing as it stands, for a picture of the gestures.
    pub(super) fn show_gesture(&mut self, cx: &mut Context<Self>) {
        let mut trail = Trail::new(PICTURE[0]);
        for point in &PICTURE[1..] {
            trail.push(*point);
        }
        self.gesture = Some(trail);
        cx.notify();
    }

    /// The line and the label over everything but dialogs; the pointer goes
    /// through them to the page.
    pub(super) fn gesture_trail(&self, cx: &App) -> Option<Div> {
        let trail = self.gesture.as_ref().filter(|trail| trail.drew())?;
        let p = palette(cx);
        let points: Vec<Point<Pixels>> = trail
            .points()
            .iter()
            .map(|&(x, y)| point(px(x), px(y)))
            .collect();
        let end = *points.last()?;
        let (colour, under) = (hsla(p.accent), hsla(p.ground));
        let line = canvas(
            |_, _, _| (),
            move |_, (), window, _| {
                // The page under the line is the site's, in any colour: a
                // band in the colour of the window keeps the line in sight
                // on a light page and on a dark one.
                for (width, colour) in [(UNDER, under), (LINE, colour)] {
                    window.paint_path(stroke(&points, width), colour);
                }
            },
        )
        .absolute()
        .size_full();
        let label = trail.gesture().map(|gesture| {
            div()
                .debug_selector(|| "gesture-label".into())
                .absolute()
                .left(end.x + px(14.))
                .top(end.y + px(10.))
                .px(px(8.))
                .py(px(3.))
                .rounded(CORNER)
                .floating(p.surface, p, Lift::Popover)
                .text_size(px(12.))
                .text_color(hsla(p.text))
                .child(gesture.name())
        });
        Some(
            div()
                .debug_selector(|| "gesture-trail".into())
                .absolute()
                .inset_0()
                .child(line)
                .children(label),
        )
    }
}
