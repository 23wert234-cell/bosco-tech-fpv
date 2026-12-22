//! Screenshots and video recording in the browser, with the functions of
//! `capture.rs`. The page copies the finished frame to a second canvas, so
//! notes drawn afterwards stay out of it, and encodes that one itself (PNG or
//! MediaRecorder). Finished files go to the player's downloads.
use crate::platform::{std, taken_text};
use macroquad::miniquad::gl;
use macroquad::prelude::*;
use std::sync::{Arc, Mutex};

#[link(wasm_import_module = "env")]
unsafe extern "C" {
    fn plat_shot(name: *const u8, n: usize);
    fn plat_rec_start(name: *const u8, n: usize) -> bool;
    fn plat_rec_frame();
    fn plat_rec_stop();
    fn plat_rec_note() -> i32;
}

fn flush() {
    unsafe { get_internal_gl() }.flush();
}

/// file name without folder or ending
fn stem() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    format!("bosco_{}", super::photo_name(secs).rsplit('/').next().unwrap_or("capture").trim_end_matches(".png"))
}

/// Read the window and hand the picture (rows bottom up) to `then`.
pub fn read_window(then: impl FnOnce(Image) + 'static) {
    let k = screen_dpi_scale();
    let (w, h) = ((screen_width() * k).round().max(1.0) as i32, (screen_height() * k).round().max(1.0) as i32);
    flush();
    let mut bytes = vec![0u8; w as usize * h as usize * 4];
    unsafe {
        gl::glBindFramebuffer(gl::GL_FRAMEBUFFER, 0);
        gl::glReadPixels(0, 0, w, h, gl::GL_RGBA, gl::GL_UNSIGNED_BYTE, bytes.as_mut_ptr() as *mut _);
    }
    then(Image { bytes, width: w as u16, height: h as u16 });
}

/// Notes for the player, shown on screen for a few seconds.
pub type Notes = Arc<Mutex<Vec<String>>>;

/// Download what is on screen now as a PNG.
pub fn screenshot(_dir: &'static str, notes: &Notes) {
    let name = format!("{}.png", stem());
    flush();
    unsafe { plat_shot(name.as_ptr(), name.len()) };
    notes.lock().unwrap().push(format!("SAVED TO DOWNLOADS: {name}"));
}

#[derive(Default)]
pub struct Recorder {
    start: Option<std::time::Instant>,
    pub notes: Notes,
}

impl Recorder {
    /// seconds recorded so far
    pub fn time(&self) -> Option<f32> {
        self.start.map(|s| s.elapsed().as_secs_f32())
    }

    pub fn toggle(&mut self) {
        if self.start.is_some() {
            self.close();
        } else {
            let name = stem();
            if unsafe { plat_rec_start(name.as_ptr(), name.len()) } {
                self.start = Some(std::time::Instant::now());
            } else {
                self.notes.lock().unwrap().push("THIS BROWSER CANNOT RECORD VIDEO".into());
            }
        }
    }

    /// Call once per frame when everything that belongs in the video is drawn.
    pub fn frame(&mut self) {
        if self.start.is_some() {
            flush();
            unsafe { plat_rec_frame() };
        }
        while let Some(t) = taken_text(unsafe { plat_rec_note() }) {
            self.notes.lock().unwrap().push(t);
        }
    }

    pub fn close(&mut self) {
        if self.start.take().is_some() {
            unsafe { plat_rec_stop() };
        }
    }
}
