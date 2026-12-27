//! Buttons, sliders and text fields of the editor: drawn and asked in one go.
use macroquad::prelude::*;

pub const GREEN: Color = Color::new(0.45, 1.0, 0.6, 1.0);
pub const TEXT: Color = Color::new(0.86, 0.90, 0.94, 1.0);
pub const DIM: Color = Color::new(0.62, 0.68, 0.74, 1.0);
pub const AMBER: Color = Color::new(1.0, 0.80, 0.42, 1.0);
pub const RED: Color = Color::new(1.0, 0.42, 0.36, 1.0);
const PANEL: Color = Color::new(0.05, 0.065, 0.085, 0.93);

#[derive(Default)]
pub struct Ui {
    /// size of everything: 1 on a screen 720 high, larger ones are up to
    /// UI SIZE
    pub k: f32,
    mouse: Vec2,
    pressed: bool,
    down: bool,
    /// panels of this frame, and of the last one: the pointer over them does
    /// nothing to the map
    panels: Vec<Rect>,
    last: Vec<Rect>,
    /// the slider the pointer holds
    held: Option<u32>,
    /// the text field being typed in
    typing: Option<(u32, String)>,
    /// something was clicked
    pub clicked: bool,
    /// the pointer is over something to click
    pub hot: bool,
    /// what the thing under the pointer does
    pub tip: &'static str,
}

impl Ui {
    pub fn begin(&mut self) {
        self.k = (screen_height() / 720.0).min(screen_width() / 1180.0).clamp(0.7, 1.5);
        self.mouse = Vec2::from(mouse_position());
        self.pressed = is_mouse_button_pressed(MouseButton::Left);
        self.down = is_mouse_button_down(MouseButton::Left);
        self.last = std::mem::take(&mut self.panels);
        self.tip = "";
        self.hot = false;
        if !self.down {
            self.held = None;
        }
    }

    /// Is the pointer busy with a panel?
    pub fn over(&self) -> bool {
        let m = Vec2::from(mouse_position());
        self.held.is_some() || self.last.iter().chain(&self.panels).any(|r| r.contains(m))
    }

    pub fn typing(&self) -> bool {
        self.typing.is_some()
    }

    pub fn panel(&mut self, r: Rect) {
        self.panels.push(r);
        draw_rectangle(r.x, r.y, r.w, r.h, PANEL);
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, Color::new(1.0, 1.0, 1.0, 0.10));
    }

    pub fn text(&self, t: &str, x: f32, y: f32, size: f32, c: Color) {
        draw_text(t, x.round(), y.round(), size * self.k, c);
    }

    pub fn width(&self, t: &str, size: f32) -> f32 {
        measure_text(t, None, (size * self.k) as u16, 1.0).width
    }

    pub fn hit(&self, r: Rect) -> bool {
        r.contains(self.mouse) && self.held.is_none()
    }

    pub fn button(&mut self, r: Rect, t: &str, on: bool, tip: &'static str) -> bool {
        self.button_if(r, t, on, tip, true)
    }

    pub fn button_if(&mut self, r: Rect, t: &str, on: bool, tip: &'static str, can: bool) -> bool {
        let over = self.hit(r) && can;
        self.hot |= over;
        let bg = if on { Color::new(0.45, 1.0, 0.6, 0.24) } else if over { Color::new(1.0, 1.0, 1.0, 0.16) } else { Color::new(1.0, 1.0, 1.0, 0.07) };
        draw_rectangle(r.x, r.y, r.w, r.h, bg);
        draw_rectangle_lines(r.x, r.y, r.w, r.h, if on { 2.0 } else { 1.0 }, if on { GREEN } else { Color::new(1.0, 1.0, 1.0, 0.22) });
        let mut size = 15.0;
        while size > 9.0 && self.width(t, size) > r.w - 6.0 {
            size -= 0.5;
        }
        let w = self.width(t, size);
        let c = if !can { Color { a: 0.35, ..DIM } } else if on || over { WHITE } else { TEXT };
        self.text(t, r.x + (r.w - w) * 0.5, r.y + r.h * 0.5 + size * self.k * 0.32, size, c);
        if self.hit(r) && !tip.is_empty() {
            self.tip = tip;
        }
        let hit = over && self.pressed;
        self.clicked |= hit;
        hit
    }

    /// A name, a value and a bar to draw along; the wheel moves by one step.
    /// `Some` while it is changed.
    #[allow(clippy::too_many_arguments)]
    pub fn slider(&mut self, id: u32, r: Rect, name: &str, shown: &str, v: f32, lo: f32, hi: f32, step: f32) -> Option<f32> {
        let k = self.k;
        self.text(name, r.x, r.y + 13.0 * k, 14.0, DIM);
        let w = self.width(shown, 14.0);
        self.text(shown, r.x + r.w - w, r.y + 13.0 * k, 14.0, TEXT);
        let bar = Rect::new(r.x, r.y + 18.0 * k, r.w, 10.0 * k);
        let t = ((v - lo) / (hi - lo).max(1e-6)).clamp(0.0, 1.0);
        let on = self.held == Some(id);
        let over = self.hit(Rect::new(r.x - 4.0, r.y + 13.0 * k, r.w + 8.0, 20.0 * k));
        self.hot |= on || over;
        draw_rectangle(bar.x, bar.y + 3.0 * k, bar.w, 4.0 * k, Color::new(1.0, 1.0, 1.0, 0.14));
        draw_rectangle(bar.x, bar.y + 3.0 * k, bar.w * t, 4.0 * k, Color { a: 0.75, ..GREEN });
        draw_circle(bar.x + bar.w * t, bar.y + 5.0 * k, if on || over { 7.0 } else { 5.5 } * k, if on || over { WHITE } else { GREEN });
        if over && self.pressed {
            self.held = Some(id);
            self.clicked = true;
        }
        let to = if self.held == Some(id) {
            lo + (hi - lo) * ((self.mouse.x - bar.x) / bar.w).clamp(0.0, 1.0)
        } else if over && mouse_wheel().1.abs() > 0.01 {
            v + step * mouse_wheel().1.signum()
        } else {
            return None;
        };
        let to = ((to - lo) / step).round() * step + lo;
        let to = to.clamp(lo, hi);
        ((to - v).abs() > step * 0.01).then_some(to)
    }

    /// `< value >`; -1 or 1 when it is turned.
    pub fn turn(&mut self, r: Rect, name: &str, shown: &str, tip: &'static str) -> i32 {
        let k = self.k;
        self.text(name, r.x, r.y + 13.0 * k, 14.0, DIM);
        let (y, h, a) = (r.y + 17.0 * k, 22.0 * k, 26.0 * k);
        let mut d = 0;
        if self.button(Rect::new(r.x, y, a, h), "<", false, tip) {
            d = -1;
        }
        if self.button(Rect::new(r.x + a + 2.0, y, r.w - 2.0 * a - 4.0, h), shown, false, tip) || self.button(Rect::new(r.x + r.w - a, y, a, h), ">", false, tip) {
            d = 1;
        }
        d
    }

    /// `Some` when a new text was entered.
    pub fn field(&mut self, id: u32, r: Rect, name: &str, now: &str, max: usize) -> Option<String> {
        let k = self.k;
        self.text(name, r.x, r.y + 13.0 * k, 14.0, DIM);
        let b = Rect::new(r.x, r.y + 17.0 * k, r.w, 24.0 * k);
        let mine = self.typing.as_ref().is_some_and(|t| t.0 == id);
        let over = self.hit(b);
        self.hot |= over;
        let mut done = None;
        if mine {
            let (_, t) = self.typing.as_mut().unwrap();
            let end = crate::net::edit_text(t, max);
            if end == Some(false) {
                self.typing = None;
            } else if end == Some(true) || self.pressed && !over {
                done = self.typing.take().map(|t| t.1);
            }
        } else if over && self.pressed {
            while get_char_pressed().is_some() {}
            self.typing = Some((id, now.to_string()));
            self.clicked = true;
        }
        let mine = self.typing.as_ref().filter(|t| t.0 == id);
        draw_rectangle(b.x, b.y, b.w, b.h, Color::new(0.0, 0.0, 0.0, 0.4));
        draw_rectangle_lines(b.x, b.y, b.w, b.h, if mine.is_some() { 2.0 } else { 1.0 }, if mine.is_some() || over { GREEN } else { Color::new(1.0, 1.0, 1.0, 0.22) });
        let mut t: String = mine.map_or(now.to_string(), |t| format!("{}_", t.1));
        // its end is what one types
        while self.width(&t, 15.0) > b.w - 10.0 * k && !t.is_empty() {
            t.remove(0);
        }
        self.text(&t, b.x + 5.0 * k, b.y + 17.0 * k, 15.0, WHITE);
        if over {
            self.tip = "CLICK AND TYPE, ENTER WHEN DONE";
        }
        done
    }
}
