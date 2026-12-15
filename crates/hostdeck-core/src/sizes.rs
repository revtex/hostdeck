//! How big windows start: the main window by the screen, and dialogs by the main window, so a
//! large screen gets a large window and dialogs to match. Sizes are in GTK's logical pixels.

/// The main window's smallest starting size, which dialogs' own sizes were made for.
pub const BASE_WINDOW: (i32, i32) = (1200, 760);
/// How far dialogs grow with the window, at most.
const MOST_GROWTH: f64 = 1.6;

/// The main window's starting size on a `screen` of this size: most of it, never smaller than
/// [`BASE_WINDOW`] nor bigger than the screen.
pub fn main_window((width, height): (i32, i32)) -> (i32, i32) {
    let share =
        |size: i32, part: f64, least: i32, most: i32| ((f64::from(size) * part) as i32).max(least).min(most);
    let (least_width, least_height) = BASE_WINDOW;
    (share(width, 0.8, least_width, width.max(1)), share(height, 0.85, least_height, height.max(1)))
}

/// How much bigger than [`BASE_WINDOW`] a `window` of this size is, from 1 to 1.6: what
/// dialogs, the widths inside them and the sidebar grow by. A window not shown yet counts as 1.
pub fn growth((width, height): (i32, i32)) -> f64 {
    if width <= 0 || height <= 0 {
        return 1.0;
    }
    let part = |now: i32, base: i32| f64::from(now) / f64::from(base);
    part(width, BASE_WINDOW.0).min(part(height, BASE_WINDOW.1)).clamp(1.0, MOST_GROWTH)
}

/// `size` grown by `factor`, in whole pixels.
pub fn grown(size: i32, factor: f64) -> i32 {
    (f64::from(size) * factor).round() as i32
}

/// A dialog's size in a `window` of this size, for a dialog made `base` big for
/// [`BASE_WINDOW`]: it grows as the window does (up to 1.6 times) and stays within 90% of it.
/// A window not shown yet (no size) counts as [`BASE_WINDOW`].
pub fn dialog((width, height): (i32, i32), window: (i32, i32)) -> (i32, i32) {
    let window = if window.0 > 0 && window.1 > 0 { window } else { BASE_WINDOW };
    let factor = growth(window);
    let fit =
        |size: i32, room: i32| ((f64::from(size) * factor) as i32).min((f64::from(room) * 0.9) as i32).max(1);
    (fit(width, window.0), fit(height, window.1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_takes_most_of_the_screen() {
        assert_eq!(main_window((2560, 1440)), (2048, 1224));
        assert_eq!(main_window((1920, 1080)), (1536, 918));
        assert_eq!(main_window((1366, 768)), (1200, 760));
        assert_eq!(main_window((1024, 600)), (1024, 600));
    }

    #[test]
    fn dialogs_grow_with_the_window() {
        assert_eq!(dialog((560, 460), BASE_WINDOW), (560, 460));
        assert_eq!(dialog((560, 460), (1536, 918)), (676, 555));
        assert_eq!(dialog((560, 460), (4000, 3000)), (896, 736));
        assert_eq!(dialog((960, 640), (900, 600)), (810, 540));
        assert_eq!(dialog((560, 460), (0, 0)), (560, 460));
        assert_eq!(growth((1536, 918)), 918.0 / 760.0);
        assert_eq!(growth((0, 0)), 1.0);
        assert_eq!(grown(600, growth((4000, 3000))), 960);
    }
}
