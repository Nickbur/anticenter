//! Mouse gestures (AC43): the right button held down draws a line on the page,
//! and the turns of that line name an action.

/// How far the pointer goes before it counts as a stroke: a hand that trembles
/// on a plain right press draws nothing, and the press stays a plain one.
pub const STEP: f32 = 20.;

/// Where a stroke goes, on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stroke {
    Left,
    Right,
    Up,
    Down,
}

/// What a drawing does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    Back,
    Forward,
    NewTab,
    CloseTab,
    Reload,
}

impl Gesture {
    /// What the label by the pointer says while the button is still held.
    pub fn name(self) -> &'static str {
        match self {
            Gesture::Back => "Back",
            Gesture::Forward => "Forward",
            Gesture::NewTab => "New tab",
            Gesture::CloseTab => "Close tab",
            Gesture::Reload => "Reload",
        }
    }

    /// What the strokes of a drawing mean; most drawings mean nothing.
    pub fn of(strokes: &[Stroke]) -> Option<Gesture> {
        match strokes {
            [Stroke::Left] => Some(Gesture::Back),
            [Stroke::Right] => Some(Gesture::Forward),
            [Stroke::Down] => Some(Gesture::NewTab),
            [Stroke::Down, Stroke::Right] => Some(Gesture::CloseTab),
            [Stroke::Up, Stroke::Down] => Some(Gesture::Reload),
            _ => None,
        }
    }
}

/// A drawing as the pointer makes it, in the pixels of the window.
#[derive(Clone, Debug, PartialEq)]
pub struct Trail {
    points: Vec<(f32, f32)>,
    strokes: Vec<Stroke>,
    /// Where the step being drawn began.
    turn: (f32, f32),
}

impl Trail {
    pub fn new(at: (f32, f32)) -> Trail {
        Trail {
            points: vec![at],
            strokes: Vec::new(),
            turn: at,
        }
    }

    /// The pointer moved to `at`. Every `STEP` of the way is one step in the
    /// direction it went most; steps the same way as the last make one stroke.
    pub fn push(&mut self, at: (f32, f32)) {
        self.points.push(at);
        let (across, down) = (at.0 - self.turn.0, at.1 - self.turn.1);
        if across.abs().max(down.abs()) < STEP {
            return;
        }
        let stroke = match (across.abs() > down.abs(), across < 0., down < 0.) {
            (true, true, _) => Stroke::Left,
            (true, false, _) => Stroke::Right,
            (false, _, true) => Stroke::Up,
            (false, _, false) => Stroke::Down,
        };
        if self.strokes.last() != Some(&stroke) {
            self.strokes.push(stroke);
        }
        self.turn = at;
    }

    pub fn points(&self) -> &[(f32, f32)] {
        &self.points
    }

    #[cfg(test)]
    pub fn strokes(&self) -> &[Stroke] {
        &self.strokes
    }

    /// The pointer went far enough to draw: the press was no plain click.
    pub fn drew(&self) -> bool {
        !self.strokes.is_empty()
    }

    pub fn gesture(&self) -> Option<Gesture> {
        Gesture::of(&self.strokes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A drawing through `points`, each move split into 5 px moves as a mouse
    /// sends them.
    fn drawn(points: &[(f32, f32)]) -> Trail {
        let mut trail = Trail::new(points[0]);
        for pair in points.windows(2) {
            let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
            let moves = ((x1 - x0).abs().max((y1 - y0).abs()) / 5.).ceil().max(1.);
            for step in 1..=moves as u32 {
                let share = step as f32 / moves;
                trail.push((x0 + (x1 - x0) * share, y0 + (y1 - y0) * share));
            }
        }
        trail
    }

    #[test]
    fn each_drawing_names_its_action() {
        let start = (400., 300.);
        for (points, gesture) in [
            (vec![start, (300., 300.)], Gesture::Back),
            (vec![start, (500., 300.)], Gesture::Forward),
            (vec![start, (400., 400.)], Gesture::NewTab),
            (vec![start, (400., 400.), (500., 400.)], Gesture::CloseTab),
            (vec![start, (400., 200.), (400., 300.)], Gesture::Reload),
        ] {
            assert_eq!(drawn(&points).gesture(), Some(gesture), "{points:?}");
        }
    }

    #[test]
    fn the_names_are_the_words_of_the_label() {
        let names = [
            Gesture::Back,
            Gesture::Forward,
            Gesture::NewTab,
            Gesture::CloseTab,
            Gesture::Reload,
        ]
        .map(Gesture::name);
        assert_eq!(names, ["Back", "Forward", "New tab", "Close tab", "Reload"]);
    }

    #[test]
    fn a_hand_that_trembles_draws_nothing_and_the_press_stays_a_click() {
        let trail = drawn(&[(400., 300.), (412., 305.), (395., 290.), (418., 300.)]);
        assert!(!trail.drew());
        assert_eq!(trail.strokes(), []);
        assert_eq!(trail.gesture(), None);
        assert_eq!(trail.points().len(), 1 + 3 + 4 + 5);
    }

    #[test]
    fn a_long_stroke_is_one_stroke_and_a_wobble_across_it_is_not_a_turn() {
        let trail = drawn(&[
            (400., 100.),
            (408., 160.),
            (396., 220.),
            (405., 290.),
            (400., 400.),
        ]);
        assert_eq!(trail.strokes(), [Stroke::Down]);
        assert_eq!(trail.gesture(), Some(Gesture::NewTab));
    }

    #[test]
    fn a_drawing_with_no_meaning_does_nothing() {
        for points in [
            vec![(400., 300.), (400., 200.)],
            vec![(400., 300.), (300., 300.), (400., 300.)],
            vec![(400., 300.), (400., 400.), (300., 400.)],
            vec![(400., 300.), (400., 400.), (500., 400.), (500., 300.)],
        ] {
            let trail = drawn(&points);
            assert!(trail.drew(), "{points:?}");
            assert_eq!(trail.gesture(), None, "{points:?}");
        }
    }

    #[test]
    fn a_step_counts_from_where_the_last_one_ended() {
        let mut trail = Trail::new((0., 0.));
        trail.push((0., 19.));
        assert!(!trail.drew());
        trail.push((0., 20.));
        assert_eq!(trail.strokes(), [Stroke::Down]);
        // 19 px to the right of the last step: not yet a turn.
        trail.push((19., 20.));
        assert_eq!(trail.strokes(), [Stroke::Down]);
        trail.push((20., 20.));
        assert_eq!(trail.strokes(), [Stroke::Down, Stroke::Right]);
        assert_eq!(trail.gesture(), Some(Gesture::CloseTab));
    }

    #[test]
    fn a_step_as_far_across_as_along_counts_as_up_or_down() {
        let mut trail = Trail::new((0., 0.));
        trail.push((-30., -30.));
        assert_eq!(trail.strokes(), [Stroke::Up]);
    }
}
