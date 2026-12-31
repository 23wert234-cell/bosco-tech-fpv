//! The swap interval while the game runs, and how often the screen refreshes.
//! Each platform hands in how it is done there, once its context exists.
use std::sync::Mutex;

type Set = Box<dyn Fn(i32) -> bool>;
type Hz = Box<dyn Fn() -> Option<f32>>;
type Screen = Box<dyn Fn() -> Option<Monitor>>;

/// The screen most of the window is on, as the system describes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Monitor {
    /// of its connector, like eDP-1
    pub name: String,
    /// pixels, as windows count them
    pub size: (u32, u32),
    /// 0 if it isn't known; not always true
    pub mm: (u32, u32),
}

struct How(Set, Hz);
// `Set` is only called with the context current, by whichever thread owns it;
// `Hz` only by the main thread.
unsafe impl Send for How {}

static HOW: Mutex<Option<How>> = Mutex::new(None);
/// apart from the rest, so asking for the rate never waits for the driver
static SET: Mutex<Option<How>> = Mutex::new(None);

#[allow(dead_code)]
pub(crate) fn offer(set: Set, hz: Hz) {
    *SET.lock().unwrap() = Some(How(set, Box::new(|| None)));
    *HOW.lock().unwrap() = Some(How(Box::new(|_| false), hz));
}

static SCREEN: Mutex<Option<Asked>> = Mutex::new(None);
struct Asked(Screen);
// only called by the main thread
unsafe impl Send for Asked {}

#[allow(dead_code)]
pub(crate) fn offer_screen(f: Screen) {
    *SCREEN.lock().unwrap() = Some(Asked(f));
}

/// Only for the thread of the game, and not for every frame.
pub fn monitor() -> Option<Monitor> {
    SCREEN.lock().unwrap().as_ref().and_then(|s| (s.0)())
}

/// 1 waits for the screen with every frame, 0 does not. To be called where
/// OpenGL is: in `run_gl`. False if this platform can't change it any more.
pub fn set_swap_interval(n: i32) -> bool {
    SET.lock().unwrap().as_ref().is_some_and(|h| (h.0)(n))
}

static REST: Mutex<Option<std::time::Instant>> = Mutex::new(None);

/// Wait until then once the frame that is being made is on the screen: before
/// the next one reads its input, so that this makes nothing older. Only counts
/// for one frame.
pub fn rest_until(t: std::time::Instant) {
    *REST.lock().unwrap() = Some(t);
}

/// For the platforms: a frame was handed to the screen.
pub fn shown() {
    let until = REST.lock().unwrap().take();
    if let Some(left) = until.and_then(|t| t.checked_duration_since(std::time::Instant::now())) {
        std::thread::sleep(left);
    }
}

/// Refreshes per second of the screen most of the window is on. Only for the
/// thread of the game.
pub fn screen_hz() -> Option<f32> {
    HOW.lock().unwrap().as_ref().and_then(|h| (h.1)()).filter(|hz| (10.0..2000.0).contains(hz))
}
