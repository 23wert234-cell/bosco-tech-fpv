//! A web page is always the newest version: nothing to update, no UPDATE row.
pub const MENU: usize = crate::boom::MENU + 1;
pub const HEIGHT: f32 = 380.0;

#[derive(Clone, Copy, PartialEq)]
pub enum Act {
    None,
}

pub struct Page;

impl Page {
    pub fn new() -> Page {
        Page
    }
    pub fn frame(&mut self) {}
    pub fn quiet_check(&mut self, _on: bool) {}
    pub fn draw_mark(&self, _x: f32, _y: f32) {}
    pub fn open(&mut self) {}
    pub fn quit(&self) {}
    pub fn input(&mut self, _pad: u32, _busy: Option<&str>) -> Act {
        Act::None
    }
    pub fn draw(&mut self, _busy: Option<&str>) {}
}
