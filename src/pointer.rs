//! The mouse pointer. A browser shows its own, in a shape of ours
//! (`plat_pointer` in web/platform.js): it never lags, and fingers bring none
//! up. Natively it is drawn, as the system's was not to be seen on some
//! desktops. So there is always one of the two, never both.
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(i32)]
pub enum Pointer {
    None,
    Arrow,
    /// over something to click
    Press,
}

/// Once at the start.
pub fn begin() {
    #[cfg(not(target_arch = "wasm32"))]
    macroquad::prelude::show_mouse(false);
}

/// Every frame, after everything else.
#[cfg(target_arch = "wasm32")]
pub fn show(p: Pointer) {
    crate::platform::pointer(p as i32);
}

/// It goes with the window and not with UI SIZE: larger texts need no larger
/// pointer.
#[cfg(not(target_arch = "wasm32"))]
fn size(window: f32) -> f32 {
    crate::scale::from_window((window / 720.0).clamp(1.0, 3.0) * 1.25)
}

/// Every frame, after everything else.
#[cfg(not(target_arch = "wasm32"))]
pub fn show(p: Pointer) {
    use macroquad::prelude::*;
    if p == Pointer::None {
        return;
    }
    let k = size(crate::scale::window_size().y);
    let at = Vec2::from(mouse_position());
    let shape = [(0.0, 0.0), (0.0, 17.0), (4.0, 13.4), (6.8, 19.6), (9.6, 18.4), (6.9, 12.3), (12.2, 12.0)].map(|(x, y)| at + vec2(x, y) * k);
    let dark = Color::new(0.02, 0.03, 0.05, 1.0);
    for (i, a) in shape.iter().enumerate() {
        let b = shape[(i + 1) % shape.len()];
        draw_line(a.x, a.y, b.x, b.y, 3.6 * k, dark);
        draw_circle(a.x, a.y, 1.8 * k, dark);
    }
    let light = if p == Pointer::Press { Color::new(0.45, 1.0, 0.6, 1.0) } else { WHITE };
    for [a, b, c] in [[0, 1, 2], [0, 2, 5], [0, 5, 6], [2, 3, 4], [2, 4, 5]] {
        draw_triangle(shape[a], shape[b], shape[c], light);
    }
}

#[cfg(test)]
mod tests {
    use crate::scale::{set, Scale};

    #[test]
    fn larger_texts_leave_the_pointer_as_it_is() {
        for base in [1.0f32, 1.5] {
            for ui in [0.7f32, 1.0, 1.26, 1.4, 2.0] {
                let on = base * ui;
                set(Scale { base, ui: on, osd: base, auto: on, most: 2.0 * base, osd_most: 2.0 * base }, on);
                let dots = super::size(1080.0) * on;
                assert!((dots - 1.875 * base).abs() < 1e-3, "{base} {ui}: {dots}");
            }
        }
        set(Scale { base: 1.0, ui: 1.0, osd: 1.0, auto: 1.0, most: 1.0, osd_most: 1.0 }, 1.0);
    }
}
