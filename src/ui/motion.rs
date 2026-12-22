//! Motion (passport "Motion"): it follows the system, and panels come in.
//!
//! With "Reduce motion" on in macOS, or "Animation effects" off in Windows,
//! every animation stands at its end: the loading ring is a still arc and a
//! panel is there at once. The system is asked at the start and again whenever
//! a browser window comes to the front, so a change shows without a restart.

use gpui_kit::{
    Animation, AnimationElement, AnimationExt as _, App, ElementId, Global, IntoElement, Styled,
    ease_out_quint, px,
};
use std::time::Duration;

/// How long a panel takes to come in: short enough to never wait for.
pub(super) const APPEAR: Duration = Duration::from_millis(120);
/// How far a panel comes from, towards what opened it.
const COME: f32 = 4.;

/// Where a panel comes from: the side of what opened it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum From {
    /// From the button over it: popovers, menus, the list of the address.
    Above,
    /// From the status bar under it.
    Below,
    /// From the left edge of the window: the column over the page.
    Left,
    /// In its place: a dialog, which comes from no button.
    Here,
}

/// A panel fades in and moves the last few pixels into its place. Under
/// reduced motion GPUI draws it at its end at once.
pub(super) fn appear<E>(panel: E, id: impl Into<ElementId>, from: From) -> AnimationElement<E>
where
    E: IntoElement + Styled + 'static,
{
    let animation = Animation::new(APPEAR).with_easing(ease_out_quint());
    panel.with_animation(id, animation, move |panel, done| {
        let left = COME * (1. - done);
        let panel = panel.opacity(done);
        match from {
            From::Above => panel.mt(px(-left)),
            // A panel over the status bar hangs by its lower edge, so the
            // space under it is what moves it.
            From::Below => panel.mb(px(-left)),
            From::Left => panel.ml(px(-left)),
            From::Here => panel,
        }
    })
}

/// Present when the program follows the system's choice: the window tests
/// set the motion of their own.
struct FollowSystem;

impl Global for FollowSystem {}

/// Follows the system's choice from now on, at the start of the program.
pub fn follow_system(cx: &mut App) {
    cx.set_global(FollowSystem);
    follow(cx);
}

/// Asks the system again, when the program follows it.
pub(super) fn follow(cx: &mut App) {
    if cx.has_global::<FollowSystem>() {
        cx.set_reduce_motion(system_reduces_motion());
    }
}

#[cfg(target_os = "macos")]
fn system_reduces_motion() -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

#[cfg(windows)]
fn system_reduces_motion() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };
    let mut animated: windows_sys::core::BOOL = 1;
    // SAFETY: the call only writes the one BOOL it is given.
    let told = unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut animated).cast(), 0)
    };
    told != 0 && animated == 0
}

#[cfg(not(any(target_os = "macos", windows)))]
fn system_reduces_motion() -> bool {
    false
}

#[cfg(test)]
mod tests {
    // Not `super::*`: GPUI's own `test` attribute would come with it.
    use super::{FollowSystem, follow, follow_system, system_reduces_motion};
    use gpui_kit::TestAppContext;

    #[test]
    fn the_program_takes_the_systems_choice_and_tests_keep_their_own() {
        let app = TestAppContext::single();
        app.update(|cx| {
            cx.set_reduce_motion(true);
            // Not following the system, the window tests keep what they set.
            follow(cx);
            assert!(cx.reduce_motion());
            follow_system(cx);
            assert!(cx.has_global::<FollowSystem>());
            assert_eq!(cx.reduce_motion(), system_reduces_motion());
        });
    }
}
