//! Where the time of a frame goes: graphics card, game, handing over to the
//! driver. For `--benchmark`, see `Bench` in light.rs, and for AUTO when it has
//! lowered something, see `Watch` there.
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// One frame, in milliseconds. What a computer does not tell stays empty.
#[derive(Clone, Copy, Default, Debug)]
pub struct Frame {
    /// seconds since measuring began
    pub at: f32,
    pub ms: f32,
    pub calls: u64,
    /// shadow pictures drawn anew
    pub shadows: usize,
    pub card: Option<f32>,
    /// time of the processor in the thread of the game
    pub game: Option<f32>,
    /// the same in the thread that talks to the driver
    pub draw: Option<f32>,
}

/// Processor time of this thread so far, in milliseconds; waiting is not in it.
fn spent() -> Option<f64> {
    // (/proc/thread-self/schedstat is only right to a millisecond)
    clock(3).map(|s| s * 1000.0)
}

/// One of the clocks of the system, in seconds.
#[cfg(all(target_os = "linux", target_pointer_width = "64"))]
fn clock(which: i32) -> Option<f64> {
    unsafe extern "C" {
        fn clock_gettime(which: i32, to: *mut [i64; 2]) -> i32;
    }
    let mut t = [0; 2];
    (unsafe { clock_gettime(which, &mut t) } == 0).then(|| t[0] as f64 + t[1] as f64 / 1e9)
}

#[cfg(not(all(target_os = "linux", target_pointer_width = "64")))]
fn clock(_: i32) -> Option<f64> {
    None
}

/// Questions to the card on their way: the answer comes some frames later,
/// and nobody waits for it.
const RING: usize = 8;

#[derive(Default)]
struct There {
    names: [u32; RING],
    /// frame each question is about
    about: [Option<usize>; RING],
    asked: Option<bool>,
    spent: Option<f64>,
    /// (frame, card, thread)
    said: Vec<(usize, Option<f32>, Option<f32>)>,
}

#[derive(Default)]
pub struct Meter {
    n: usize,
    from: usize,
    at: Option<Instant>,
    spent: Option<f64>,
    /// what was said last of the card and of the drawing
    last: (Option<f32>, Option<f32>),
    there: Arc<Mutex<There>>,
}

impl Meter {
    /// A frame ends here and the next begins: how long it took, and the game's
    /// share.
    pub fn next(&mut self) -> Frame {
        let now = Instant::now();
        let spent = spent();
        let f = Frame {
            ms: self.at.map_or(0.0, |t| (now - t).as_secs_f32() * 1000.0),
            game: spent.zip(self.spent).map(|(a, b)| (a - b) as f32),
            ..Default::default()
        };
        (self.at, self.spent) = (Some(now), spent);
        self.n += 1;
        let (n, there) = (self.n, self.there.clone());
        unsafe { macroquad::prelude::get_internal_gl() }.quad_context.run_gl(Box::new(move |_| there.lock().unwrap().turn(n)));
        f
    }

    /// Like `next`, but only the time of whoever worked longest, as far as it is
    /// known by now. None if the card does not tell: then nobody knows.
    pub fn work(&mut self) -> Option<f32> {
        let game = self.next().game.unwrap_or(0.0);
        for (_, card, draw) in self.there.lock().unwrap().said.drain(..) {
            self.last = (card.or(self.last.0), draw.or(self.last.1));
        }
        Some(self.last.0?.max(self.last.1.unwrap_or(0.0)).max(game))
    }

    /// The next frame is the first that counts.
    pub fn start(&mut self) {
        self.from = self.n;
        self.there.lock().unwrap().said.clear();
    }

    /// Fills in what came from the other thread. The last frames stay empty.
    pub fn fill(&self, frames: &mut [Frame]) {
        for (n, card, draw) in self.there.lock().unwrap().said.drain(..) {
            if let Some(f) = n.checked_sub(self.from).and_then(|k| frames.get_mut(k)) {
                f.card = card.or(f.card);
                f.draw = draw.or(f.draw);
            }
        }
    }
}

impl There {
    /// On the thread that draws: frame `n` begins.
    fn turn(&mut self, n: usize) {
        let now = spent();
        if let Some(ms) = now.zip(self.spent).map(|(a, b)| (a - b) as f32) {
            self.said.push((n - 1, None, Some(ms)));
        }
        self.spent = now;
        #[cfg(not(target_arch = "wasm32"))]
        unsafe {
            use macroquad::miniquad::gl::*;
            if self.asked.is_none() {
                let v = glGetString(0x1F02);
                let v = if v.is_null() { String::new() } else { std::ffi::CStr::from_ptr(v as *const _).to_string_lossy().into_owned() };
                let can = can_ask(&v);
                if can {
                    glGenQueries(RING as i32, self.names.as_mut_ptr());
                }
                self.asked = Some(can);
            } else if self.asked == Some(true) {
                glEndQuery(GL_TIME_ELAPSED);
            }
            if self.asked != Some(true) {
                return;
            }
            let k = n % RING;
            if let Some(about) = self.about[k] {
                let mut ns = 0u64;
                glGetQueryObjectui64v(self.names[k], 0x8866, &mut ns);
                self.said.push((about, Some(ns as f32 / 1e6), None));
            }
            glBeginQuery(GL_TIME_ELAPSED, self.names[k]);
            self.about[k] = Some(n);
        }
    }
}

/// OpenGL from 3.3 on tells how long the card worked.
fn can_ask(version: &str) -> bool {
    let mut n = version.split(|c: char| !c.is_ascii_digit()).map(|s| s.parse::<u32>().ok());
    matches!((n.next().flatten(), n.next().flatten()), (Some(a), Some(b)) if (a, b) >= (3, 3))
}

fn mean(v: impl Iterator<Item = Option<f32>>) -> Option<f32> {
    let (mut sum, mut n) = (0.0, 0);
    for x in v.flatten() {
        (sum, n) = (sum + x, n + 1);
    }
    (n > 0).then(|| sum / n as f32)
}

fn say(ms: Option<f32>) -> String {
    ms.map_or("?".into(), |v| format!("{v:.1}"))
}

/// What a step came to: the speed, who sets it, and the longest frames.
pub fn report(name: &str, frames: &[Frame]) -> String {
    let n = frames.len().max(1);
    let ms = frames.iter().map(|f| f.ms).sum::<f32>().max(1e-3) / n as f32;
    let mut long: Vec<&Frame> = frames.iter().collect();
    long.sort_by(|a, b| b.ms.total_cmp(&a.ms));
    let worst = &long[..(n / 100).max(1).min(long.len())];
    let low = 1000.0 * worst.len() as f32 / worst.iter().map(|f| f.ms).sum::<f32>().max(1e-3);
    let (card, game, draw) = (mean(frames.iter().map(|f| f.card)), mean(frames.iter().map(|f| f.game)), mean(frames.iter().map(|f| f.draw)));
    let share = |v: Option<f32>| v.map_or(0.0, |v| v / ms);
    // (some drivers count the time a card waits for work as its own, so the
    // processor is asked first)
    let pace = if share(game).max(share(draw)) > 0.85 {
        "the processor sets the pace"
    } else if share(card) > 0.88 {
        "the card sets the pace"
    } else if card.is_some() && game.is_some() {
        "both wait for each other at times"
    } else {
        "not known what sets the pace"
    };
    let calls = frames.iter().map(|f| f.calls).sum::<u64>() / n as u64;
    let mut out = format!(
        "LIGHTING {name:7} average {:6.1} FPS   1 % low {low:6.1} FPS   longest {:6.1} ms   {calls:5} draw calls\n    of {ms:.1} ms a frame: card {}, processor {} for the game and {} for drawing; {pace}\n    longest:",
        1000.0 / ms,
        long.first().map_or(0.0, |f| f.ms),
        say(card),
        say(game),
        say(draw)
    );
    for f in long.iter().take(4) {
        out += &format!(" {:.1} ms at {:.2} s (card {}, game {}, drawing {}{});", f.ms, f.at, say(f.card), say(f.game), say(f.draw), if f.shadows > 0 { ", new shadows" } else { "" });
    }
    out.pop();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_report_names_who_is_slow() {
        let f = |ms: f32, card: f32, game: f32| Frame { ms, card: Some(card), game: Some(game), draw: Some(1.0), calls: 600, ..Default::default() };
        let mut frames = vec![f(10.0, 9.5, 4.0); 199];
        frames.push(Frame { at: 3.5, shadows: 1, ..f(40.0, 38.0, 5.0) });
        let r = report("MEDIUM", &frames);
        assert!(r.contains("longest   40.0 ms") && r.contains("the card sets") && r.contains("40.0 ms at 3.50 s (card 38.0, game 5.0, drawing 1.0, new shadows)"), "{r}");
        // two of 200 are the slowest hundredth: 40 and 10 ms
        assert!(r.contains("1 % low   40.0 FPS"), "{r}");
        assert!(report("LOW", &[f(10.0, 4.0, 9.0)]).contains("the processor sets"));
        let r = report("LOW", &[Frame { ms: 10.0, ..Default::default() }]);
        assert!(r.contains("card ?") && r.contains("not known"), "{r}");
        report("LOW", &[]);
    }

    #[test]
    fn old_drivers_are_not_asked() {
        assert!(can_ask("4.6.0 NVIDIA 580.1") && can_ask("3.3 (Core Profile) Mesa 25.3") && can_ask("4.6 (Compatibility Profile) Mesa"));
        assert!(!can_ask("3.1 Mesa") && !can_ask("2.1 INTEL") && !can_ask("OpenGL ES 3.2") && !can_ask(""));
    }
}
