//! Screenshots and video recording.
//!
//! Pixels are copied on the render thread through a ring of pixel buffers, so
//! neither the game nor the GPU waits for them. Worker threads compress each
//! frame to JPEG and one of them writes the frames in order into an AVI file
//! that stays playable even if the game dies. With ffmpeg installed the
//! finished recording is turned into an MP4.
#![allow(unsafe_op_in_unsafe_fn)]
use macroquad::miniquad::gl;
use macroquad::prelude::*;
use std::collections::BTreeMap;
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{sync_channel, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

pub const FPS: u32 = 60;
/// recordings of bigger windows are scaled down to this height
const MAX_H: u32 = 1080;
const JPEG_QUALITY: u8 = 88;
/// a new file starts before players choke on the size
const MAX_FILE: u64 = 1_900_000_000;

/// `data/<dir>/<UTC time>.<ext>`, numbered when that name is taken.
pub fn new_path(dir: &str, ext: &str) -> std::io::Result<PathBuf> {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let stem = super::photo_name(secs).rsplit('/').next().unwrap_or("capture").trim_end_matches(".png").to_string();
    let mut last = std::io::Error::other("no place to save");
    for base in super::data_paths(&format!("data/{dir}")) {
        if let Err(e) = std::fs::create_dir_all(&base) {
            last = e;
            continue;
        }
        for n in 1..1000 {
            let p = base.join(if n == 1 { format!("{stem}.{ext}") } else { format!("{stem}_{n}.{ext}") });
            if !p.exists() && !p.with_extension("mp4").exists() {
                return Ok(p);
            }
        }
    }
    Err(last)
}

/// Run `f` on the render thread after everything drawn so far.
fn after_draws(f: impl FnOnce() + Send + 'static) {
    let mut g = unsafe { get_internal_gl() };
    g.flush();
    g.quad_context.run_gl(Box::new(move |_| f()));
}

/// Window size in framebuffer pixels.
fn window_px() -> (i32, i32) {
    let k = screen_dpi_scale();
    ((screen_width() * k).round().max(1.0) as i32, (screen_height() * k).round().max(1.0) as i32)
}

/// Read the window and hand the picture (rows bottom up) to `then`.
pub fn read_window(then: impl FnOnce(Image) + Send + 'static) {
    let (w, h) = window_px();
    after_draws(move || {
        let mut bytes = vec![0u8; w as usize * h as usize * 4];
        unsafe {
            gl::glBindFramebuffer(gl::GL_FRAMEBUFFER, 0);
            gl::glReadPixels(0, 0, w, h, gl::GL_RGBA, gl::GL_UNSIGNED_BYTE, bytes.as_mut_ptr() as *mut _);
        }
        // the window's alpha is meaningless and would make holes in the PNG
        bytes.chunks_exact_mut(4).for_each(|p| p[3] = 255);
        then(Image { bytes, width: w as u16, height: h as u16 });
    });
}

/// Notes for the player, shown on screen for a few seconds.
pub type Notes = Arc<Mutex<Vec<String>>>;

fn note(notes: &Notes, text: String) {
    eprintln!("capture: {text}");
    if let Ok(mut n) = notes.lock() {
        n.push(text);
    }
}

/// Save what is on screen now as a PNG in `data/<dir>/`.
pub fn screenshot(dir: &'static str, notes: &Notes) {
    let notes = notes.clone();
    read_window(move |img| {
        std::thread::spawn(move || {
            let saved = new_path(dir, "png").and_then(|p| {
                let path = p.to_string_lossy().to_string();
                std::panic::catch_unwind(|| img.export_png(&path)).map_err(|_| std::io::Error::other("cannot write the file"))?;
                Ok(path)
            });
            match saved {
                Ok(p) => note(&notes, format!("SAVED {p}")),
                Err(e) => note(&notes, format!("SCREENSHOT FAILED: {e}")),
            }
        });
    });
}

// ---- AVI ----

/// Motion-JPEG AVI. The header is brought up to date once a second, so a
/// file cut off by a crash still plays.
struct Avi {
    f: std::io::BufWriter<std::fs::File>,
    size: (u32, u32),
    index: Vec<(u32, u32)>,
    /// bytes in the movi list, counting its own tag
    movi: u32,
    biggest: u32,
}

const AVI_HEAD: u64 = 224;

impl Avi {
    fn create(path: &Path, size: (u32, u32)) -> std::io::Result<Avi> {
        let mut a = Avi { f: std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(path)?), size, index: Vec::new(), movi: 4, biggest: 0 };
        a.header(false)?;
        Ok(a)
    }

    fn header(&mut self, indexed: bool) -> std::io::Result<()> {
        let mut h: Vec<u8> = Vec::with_capacity(AVI_HEAD as usize);
        let n = self.index.len() as u32;
        let (w, hgt) = self.size;
        let idx = if indexed { 8 + n * 16 } else { 0 };
        let tag = |h: &mut Vec<u8>, t: &[u8; 4]| h.extend_from_slice(t);
        let num = |h: &mut Vec<u8>, v: &[u32]| v.iter().for_each(|v| h.extend_from_slice(&v.to_le_bytes()));
        tag(&mut h, b"RIFF");
        num(&mut h, &[AVI_HEAD as u32 - 8 - 4 + self.movi + idx]);
        tag(&mut h, b"AVI ");
        tag(&mut h, b"LIST");
        num(&mut h, &[192]);
        tag(&mut h, b"hdrl");
        tag(&mut h, b"avih");
        // flags: has an index
        num(&mut h, &[56, 1_000_000 / FPS, 0, 0, if indexed { 0x10 } else { 0 }, n, 0, 1, self.biggest, w, hgt, 0, 0, 0, 0]);
        tag(&mut h, b"LIST");
        num(&mut h, &[116]);
        tag(&mut h, b"strl");
        tag(&mut h, b"strh");
        num(&mut h, &[56]);
        tag(&mut h, b"vids");
        tag(&mut h, b"MJPG");
        num(&mut h, &[0, 0, 0, 1, FPS, 0, n, self.biggest, u32::MAX, 0, 0, w | hgt << 16]);
        tag(&mut h, b"strf");
        num(&mut h, &[40, 40, w, hgt, 1 | 24 << 16]);
        tag(&mut h, b"MJPG");
        num(&mut h, &[w * hgt * 3, 0, 0, 0, 0]);
        tag(&mut h, b"LIST");
        num(&mut h, &[self.movi]);
        tag(&mut h, b"movi");
        debug_assert_eq!(h.len() as u64, AVI_HEAD);
        self.f.seek(SeekFrom::Start(0))?;
        self.f.write_all(&h)?;
        self.f.seek(SeekFrom::End(0))?;
        Ok(())
    }

    /// One picture; an empty one repeats the picture before it.
    fn frame(&mut self, jpeg: &[u8]) -> std::io::Result<()> {
        let len = jpeg.len() as u32;
        self.index.push((self.movi, len));
        self.f.write_all(b"00dc")?;
        self.f.write_all(&len.to_le_bytes())?;
        self.f.write_all(jpeg)?;
        if len % 2 == 1 {
            self.f.write_all(&[0])?;
        }
        self.movi += 8 + len + len % 2;
        self.biggest = self.biggest.max(len);
        if self.index.len() % FPS as usize == 0 {
            self.header(false)?;
        }
        Ok(())
    }

    fn finish(mut self) -> std::io::Result<()> {
        self.f.seek(SeekFrom::End(0))?;
        self.f.write_all(b"idx1")?;
        self.f.write_all(&(self.index.len() as u32 * 16).to_le_bytes())?;
        let index = std::mem::take(&mut self.index);
        for (at, len) in &index {
            self.f.write_all(b"00dc")?;
            for v in [if *len > 0 { 0x10u32 } else { 0 }, *at, *len] {
                self.f.write_all(&v.to_le_bytes())?;
            }
        }
        self.index = index;
        self.header(true)?;
        self.f.flush()
    }
}

// ---- recorder ----

struct Raw {
    /// place in the video, counted from its start
    slot: u64,
    seq: u64,
    rgba: Vec<u8>,
}

/// What the workers share: frames waiting for their turn, and the file.
struct Sink {
    next: u64,
    waiting: BTreeMap<u64, (u64, Vec<u8>)>,
    written: u64,
    avi: Option<Avi>,
    files: Vec<PathBuf>,
    size: (u32, u32),
    failed: Option<String>,
}

impl Sink {
    fn put(&mut self, seq: u64, slot: u64, jpeg: Vec<u8>) {
        self.waiting.insert(seq, (slot, jpeg));
        while let Some((slot, jpeg)) = self.waiting.remove(&self.next) {
            self.next += 1;
            if self.failed.is_none() {
                if let Err(e) = self.write(slot, &jpeg) {
                    self.failed = Some(e.to_string());
                    self.avi = None;
                }
            }
        }
    }

    fn write(&mut self, slot: u64, jpeg: &[u8]) -> std::io::Result<()> {
        if self.avi.as_ref().is_some_and(|a| a.movi as u64 > MAX_FILE) {
            self.avi.take().unwrap().finish()?;
            self.written = slot;
        }
        if self.avi.is_none() {
            let path = new_path("videos", "avi")?;
            self.avi = Some(Avi::create(&path, self.size)?);
            self.files.push(path);
        }
        let avi = self.avi.as_mut().unwrap();
        // time the game or the encoder skipped: the last picture stays up
        while self.written < slot {
            avi.frame(&[])?;
            self.written += 1;
        }
        self.written += 1;
        avi.frame(jpeg)
    }
}

/// Render-thread half: scales the window into its own framebuffer and reads
/// that back two captures later, when the GPU is long done with it.
struct Grab {
    size: (u32, u32),
    fbo: u32,
    tex: u32,
    pbo: [u32; 3],
    /// what each buffer holds: its place in the video
    held: [Option<u64>; 3],
    n: usize,
    seq: u64,
    tx: SyncSender<Raw>,
    spare: Arc<Mutex<Vec<Vec<u8>>>>,
}

const PIXEL_PACK_BUFFER: u32 = 0x88EB;
const STREAM_READ: u32 = 0x88E1;
const MAP_READ_BIT: u32 = 1;

impl Grab {
    fn bytes(&self) -> usize {
        self.size.0 as usize * self.size.1 as usize * 4
    }

    unsafe fn setup(&mut self) {
        let (w, h) = (self.size.0 as i32, self.size.1 as i32);
        let mut bound = 0;
        gl::glGetIntegerv(0x8069, &mut bound);
        gl::glGenTextures(1, &mut self.tex);
        gl::glBindTexture(gl::GL_TEXTURE_2D, self.tex);
        gl::glTexImage2D(gl::GL_TEXTURE_2D, 0, gl::GL_RGBA as i32, w, h, 0, gl::GL_RGBA, gl::GL_UNSIGNED_BYTE, std::ptr::null());
        gl::glTexParameteri(gl::GL_TEXTURE_2D, gl::GL_TEXTURE_MIN_FILTER, gl::GL_LINEAR as i32);
        gl::glBindTexture(gl::GL_TEXTURE_2D, bound as u32);
        gl::glGenFramebuffers(1, &mut self.fbo);
        gl::glBindFramebuffer(gl::GL_FRAMEBUFFER, self.fbo);
        gl::glFramebufferTexture2D(gl::GL_FRAMEBUFFER, gl::GL_COLOR_ATTACHMENT0, gl::GL_TEXTURE_2D, self.tex, 0);
        gl::glGenBuffers(3, self.pbo.as_mut_ptr());
        for b in self.pbo {
            gl::glBindBuffer(PIXEL_PACK_BUFFER, b);
            gl::glBufferData(PIXEL_PACK_BUFFER, self.bytes() as _, std::ptr::null(), STREAM_READ);
        }
        gl::glBindBuffer(PIXEL_PACK_BUFFER, 0);
    }

    unsafe fn capture(&mut self, window: (i32, i32), slot: u64) {
        if self.fbo == 0 {
            self.setup();
        }
        let (w, h) = (self.size.0 as i32, self.size.1 as i32);
        // keep the picture's proportions if the window changed shape
        let k = (w as f32 / window.0 as f32).min(h as f32 / window.1 as f32);
        let (fw, fh) = ((window.0 as f32 * k).round() as i32, (window.1 as f32 * k).round() as i32);
        let (x, y) = ((w - fw) / 2, (h - fh) / 2);
        gl::glDisable(gl::GL_SCISSOR_TEST);
        gl::glBindFramebuffer(gl::GL_DRAW_FRAMEBUFFER, self.fbo);
        if x > 0 || y > 0 {
            gl::glClearColor(0.0, 0.0, 0.0, 1.0);
            gl::glClear(gl::GL_COLOR_BUFFER_BIT);
        }
        gl::glBindFramebuffer(gl::GL_READ_FRAMEBUFFER, 0);
        // upside down on purpose: video rows run top to bottom
        gl::glBlitFramebuffer(0, 0, window.0, window.1, x, h - y, x + fw, h - y - fh, gl::GL_COLOR_BUFFER_BIT, gl::GL_LINEAR);
        gl::glBindFramebuffer(gl::GL_READ_FRAMEBUFFER, self.fbo);
        let i = self.n % 3;
        self.n += 1;
        self.collect(i);
        gl::glBindBuffer(PIXEL_PACK_BUFFER, self.pbo[i]);
        gl::glReadPixels(0, 0, w, h, gl::GL_RGBA, gl::GL_UNSIGNED_BYTE, std::ptr::null_mut());
        self.held[i] = Some(slot);
        gl::glBindBuffer(PIXEL_PACK_BUFFER, 0);
        gl::glBindFramebuffer(gl::GL_FRAMEBUFFER, 0);
        gl::glEnable(gl::GL_SCISSOR_TEST);
    }

    /// send off what buffer `i` holds; dropped when the workers are behind
    unsafe fn collect(&mut self, i: usize) {
        let Some(slot) = self.held[i].take() else { return };
        let n = self.bytes();
        gl::glBindBuffer(PIXEL_PACK_BUFFER, self.pbo[i]);
        let p = gl::glMapBufferRange(PIXEL_PACK_BUFFER, 0, n as _, MAP_READ_BIT);
        if p.is_null() {
            return;
        }
        let mut rgba = self.spare.lock().ok().and_then(|mut s| s.pop()).unwrap_or_default();
        rgba.clear();
        rgba.extend_from_slice(std::slice::from_raw_parts(p as *const u8, n));
        gl::glUnmapBuffer(PIXEL_PACK_BUFFER);
        match self.tx.try_send(Raw { slot, seq: self.seq, rgba }) {
            Ok(()) => self.seq += 1,
            Err(TrySendError::Full(r) | TrySendError::Disconnected(r)) => {
                if let Ok(mut s) = self.spare.lock() {
                    s.push(r.rgba);
                }
            }
        }
    }

    /// the last frames still in flight, then free everything
    unsafe fn finish(mut self) {
        for k in 0..3 {
            let i = (self.n + k) % 3;
            self.collect(i);
        }
        gl::glBindBuffer(PIXEL_PACK_BUFFER, 0);
        if self.fbo != 0 {
            gl::glDeleteBuffers(3, self.pbo.as_ptr());
            gl::glDeleteFramebuffers(1, &self.fbo);
            gl::glDeleteTextures(1, &self.tex);
        }
    }
}

struct Active {
    start: std::time::Instant,
    last: Option<u64>,
    /// None once finished; only locked on the render thread
    grab: Arc<Mutex<Option<Grab>>>,
    sink: Arc<Mutex<Sink>>,
    workers: Vec<JoinHandle<()>>,
}

#[derive(Default)]
pub struct Recorder {
    active: Option<Active>,
    /// finished recordings still being written or converted
    closing: Vec<JoinHandle<()>>,
    pub notes: Notes,
}

/// even size no taller than `MAX_H`, same proportions
fn video_size(w: u32, h: u32) -> (u32, u32) {
    let k = (MAX_H as f32 / h as f32).min(1.0);
    let even = |v: u32| ((v as f32 * k).round() as u32).max(2) & !1;
    (even(w), even(h))
}

impl Recorder {
    /// seconds recorded so far
    pub fn time(&self) -> Option<f32> {
        self.active.as_ref().map(|a| a.start.elapsed().as_secs_f32())
    }

    pub fn toggle(&mut self) {
        if self.active.is_some() {
            self.stop(true);
        } else {
            self.start();
        }
    }

    fn start(&mut self) {
        let win = window_px();
        let size = video_size(win.0 as u32, win.1 as u32);
        let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
        let workers = (cores / 2).clamp(1, 6);
        let (tx, rx) = sync_channel::<Raw>(workers + 4);
        let rx = Arc::new(Mutex::new(rx));
        let spare: Arc<Mutex<Vec<Vec<u8>>>> = Default::default();
        let sink = Arc::new(Mutex::new(Sink { next: 0, waiting: BTreeMap::new(), written: 0, avi: None, files: Vec::new(), size, failed: None }));
        let workers = (0..workers)
            .map(|_| {
                let (rx, sink, spare) = (rx.clone(), sink.clone(), spare.clone());
                std::thread::spawn(move || {
                    loop {
                        let got = rx.lock().unwrap().recv();
                        let Ok(raw) = got else { break };
                        let mut jpeg = Vec::with_capacity(raw.rgba.len() / 12);
                        let mut enc = jpeg_encoder::Encoder::new(&mut jpeg, JPEG_QUALITY);
                        enc.set_sampling_factor(jpeg_encoder::SamplingFactor::F_2_2);
                        if enc.encode(&raw.rgba, size.0 as u16, size.1 as u16, jpeg_encoder::ColorType::Rgba).is_err() {
                            // an empty picture repeats the one before
                            jpeg = Vec::new();
                        }
                        spare.lock().unwrap().push(raw.rgba);
                        sink.lock().unwrap().put(raw.seq, raw.slot, jpeg);
                    }
                })
            })
            .collect();
        let grab = Grab { size, fbo: 0, tex: 0, pbo: [0; 3], held: [None; 3], n: 0, seq: 0, tx, spare };
        self.active = Some(Active { start: std::time::Instant::now(), last: None, grab: Arc::new(Mutex::new(Some(grab))), sink, workers });
        eprintln!("capture: recording {}x{} at {FPS} fps", size.0, size.1);
    }

    /// Call once per frame when everything that belongs in the video is drawn.
    pub fn frame(&mut self) {
        let Some(a) = &mut self.active else { return };
        if let Some(e) = a.sink.lock().ok().and_then(|s| s.failed.clone()) {
            note(&self.notes, format!("RECORDING FAILED: {e}"));
            self.stop(false);
            return;
        }
        let slot = (a.start.elapsed().as_secs_f64() * FPS as f64) as u64;
        if a.last == Some(slot) {
            return;
        }
        a.last = Some(slot);
        let (grab, win) = (a.grab.clone(), window_px());
        after_draws(move || {
            if let Some(g) = grab.lock().unwrap().as_mut() {
                unsafe { g.capture(win, slot) };
            }
        });
    }

    fn stop(&mut self, convert: bool) {
        let Some(a) = self.active.take() else { return };
        let grab = a.grab.clone();
        // dropping the sender inside lets the workers run dry and end
        after_draws(move || {
            if let Some(g) = grab.lock().unwrap().take() {
                unsafe { g.finish() };
            }
        });
        let notes = self.notes.clone();
        self.closing.retain(|j| !j.is_finished());
        self.closing.push(std::thread::spawn(move || {
            for w in a.workers {
                let _ = w.join();
            }
            let (avi, files, failed) = {
                let mut s = a.sink.lock().unwrap();
                (s.avi.take(), std::mem::take(&mut s.files), s.failed.take())
            };
            if let Some(e) = avi.and_then(|v| v.finish().err()).map(|e| e.to_string()).or(failed) {
                note(&notes, format!("RECORDING FAILED: {e}"));
                return;
            }
            for f in files {
                let f = if convert { to_mp4(&f).unwrap_or(f) } else { f };
                note(&notes, format!("SAVED {}", f.display()));
            }
        }));
    }

    /// Before the game exits: finish the file, skip the conversion.
    pub fn close(&mut self) {
        self.stop(false);
        for j in self.closing.drain(..) {
            let _ = j.join();
        }
    }
}

/// Smaller and playable everywhere, if ffmpeg is there to do it. The AVI is
/// removed only after the MP4 is complete.
fn to_mp4(avi: &Path) -> Option<PathBuf> {
    let (out, part) = (avi.with_extension("mp4"), avi.with_extension("part"));
    let ok = std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-nostdin", "-y", "-i"])
        .arg(avi)
        .args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "20", "-pix_fmt", "yuv420p", "-movflags", "+faststart", "-f", "mp4"])
        .arg(&part)
        // an AppImage's bundled libraries are not for system programs
        .env_remove("LD_LIBRARY_PATH")
        .stdin(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
        && std::fs::rename(&part, &out).is_ok();
    if ok {
        let _ = std::fs::remove_file(avi);
        Some(out)
    } else {
        let _ = std::fs::remove_file(&part);
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_sizes_are_even_and_capped() {
        assert_eq!(video_size(1280, 720), (1280, 720));
        assert_eq!(video_size(3840, 2160), (1920, 1080));
        assert_eq!(video_size(1367, 769), (1366, 768));
    }

    #[test]
    fn avi_is_well_formed_with_frames_in_order_and_gaps_filled() {
        let dir = std::env::temp_dir().join(format!("bosco-avi-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.avi");
        let mut s = Sink { next: 0, waiting: BTreeMap::new(), written: 0, avi: Some(Avi::create(&path, (64, 48)).unwrap()), files: vec![], size: (64, 48), failed: None };
        // frames finish out of order, and slots 2 and 3 were skipped
        s.put(1, 1, vec![2; 5]);
        s.put(2, 4, vec![3; 6]);
        s.put(0, 0, vec![1; 4]);
        assert!(s.waiting.is_empty() && s.failed.is_none());
        s.avi.take().unwrap().finish().unwrap();
        let b = std::fs::read(&path).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let u = |at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize;
        assert_eq!((&b[0..4], u(4), &b[8..12]), (&b"RIFF"[..], b.len() - 8, &b"AVI "[..]));
        // walk the chunks: they must fill the file exactly
        assert_eq!(&b[12..16], b"LIST");
        let movi = 20 + u(16);
        assert_eq!((&b[movi..movi + 4], &b[movi + 8..movi + 12]), (&b"LIST"[..], &b"movi"[..]));
        let end = movi + 8 + u(movi + 4);
        let (mut at, mut lens) = (movi + 12, Vec::new());
        while at < end {
            assert_eq!(&b[at..at + 4], b"00dc");
            lens.push(u(at + 4));
            at += 8 + u(at + 4).next_multiple_of(2);
        }
        assert_eq!((at, lens), (end, vec![4, 5, 0, 0, 6]));
        assert_eq!((&b[end..end + 4], end + 8 + u(end + 4)), (&b"idx1"[..], b.len()));
        // frame count in both headers
        assert_eq!((u(48), &b[108..112]), (5, &b"vids"[..]));
        assert_eq!(u(140), 5);
        // the index points at the chunks
        let first = u(end + 8 + 8);
        assert_eq!(&b[movi + 8 + first..movi + 12 + first], b"00dc");
    }
}
