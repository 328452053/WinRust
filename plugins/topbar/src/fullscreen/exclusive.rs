//! Whether a game owns a screen exclusively.

#[link(name = "gdi32")]
unsafe extern "system" {
    /// d3dkmthk.h: TRUE while any device owns a video present source exclusively. No arguments; any process may ask.
    fn D3DKMTCheckExclusiveOwnership() -> u8;
}

/// `quns`: Windows' notification state, if it gave one; `kernel`: the graphics kernel says a screen is owned.
pub(super) fn owns_the_screen(quns: Option<i32>, kernel: bool) -> bool {
    kernel || quns == Some(3) // QUNS_RUNNING_D3D_FULL_SCREEN
}

/// A game owns a screen exclusively: not a borderless window, and not a game under "fullscreen optimizations", which
/// Windows composes like one. A window raised over such a game makes it lose full screen and minimize (#723), so what
/// is only shown, not needed, stays away. Two answers that do not depend on each other, and either is enough: Windows'
/// notification state and the graphics kernel's own.
pub(crate) unsafe fn exclusive_fullscreen() -> bool {
    let mut q = 0;
    let quns = (windows_sys::Win32::UI::Shell::SHQueryUserNotificationState(&mut q) >= 0).then_some(q);
    owns_the_screen(quns, D3DKMTCheckExclusiveOwnership() != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_owns_the_screen_when_either_answer_says_so() {
        assert!(owns_the_screen(Some(3), false)); // Windows: a Direct3D app in exclusive full screen
        assert!(owns_the_screen(Some(5), true) && owns_the_screen(None, true)); // the graphics kernel
        // a fullscreen window, a presentation, nothing at all: none of them owns it
        for quns in [None, Some(1), Some(2), Some(4), Some(5), Some(6), Some(7)] {
            assert!(!owns_the_screen(quns, false), "{quns:?}");
        }
    }
}
