//! Which graphics card draws the game, and its name.
//!
//! A laptop with a built-in chip and an NVIDIA card gives every game the
//! built-in one unless the game asks for the other. That is asked here,
//! before the first OpenGL library is loaded, and only on such a computer.
//! Whether it works is tried first in a process of its own, so a driver that
//! can't do it never costs the player the game.
use std::sync::OnceLock;

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
static CARD: OnceLock<String> = OnceLock::new();
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
static FULL: OnceLock<String> = OnceLock::new();

/// The card (or software) that draws, for menus and reports: "NVIDIA GeForce
/// GTX 1050". Empty before the window is up, and in a browser.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub fn card() -> &'static str {
    CARD.get().map_or("", |s| s)
}

/// The same with everything the driver says, for benchmark.txt.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub fn card_in_full() -> &'static str {
    FULL.get().map_or("", |s| s)
}

/// First thing with a window: the choice was good. Asks for the name.
pub fn up() {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use macroquad::miniquad::gl;
        let gl = unsafe { macroquad::prelude::get_internal_gl() };
        gl.quad_context.run_gl(Box::new(|_| {
            let s = unsafe { gl::glGetString(gl::GL_RENDERER) };
            if !s.is_null() {
                let s = unsafe { std::ffi::CStr::from_ptr(s as *const _) }.to_string_lossy();
                let _ = CARD.set(short(&s));
                let _ = FULL.set(crate::version::clean(&s, 400));
            }
        }));
        gl.quad_context.finish_gl();
        eprintln!("graphics card: {}", card());
    }
    #[cfg(target_os = "linux")]
    choice::worked();
}

/// GL_RENDERER without what says nothing to a player.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn short(s: &str) -> String {
    let s = s.split("/PCIe").next().unwrap_or(s).trim();
    crate::version::clean(s.strip_prefix("Mesa ").unwrap_or(s), 48)
}

#[cfg(not(target_os = "linux"))]
mod choice {
    /// No choice to make: no row in the options.
    pub fn row() -> Option<String> {
        None
    }
    pub fn cycle() {}
    pub fn note() -> String {
        String::new()
    }
}

pub use choice::{cycle, note, row};
#[cfg(target_os = "linux")]
pub use choice::{PROBE, VARS, choose, ours, probe};

#[cfg(target_os = "linux")]
mod choice {
    use std::io::{Read, Write};
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    use std::time::{Duration, Instant};

    /// First argument of the process that tries the NVIDIA card.
    pub const PROBE: &str = "--probe-gpu";
    /// These choose a card. The first two are how the NVIDIA one is asked for.
    pub const VARS: [&str; 3] = ["__NV_PRIME_RENDER_OFFLOAD", "__GLX_VENDOR_LIBRARY_NAME", "DRI_PRIME"];
    const FILE: &str = "graphics_card.json";
    const PROBE_TIME: Duration = Duration::from_secs(8);

    /// `VARS` were set by `choose`, not by the player.
    static OURS: AtomicBool = AtomicBool::new(false);
    /// the choice this game was started with
    static STARTED: Mutex<Option<Saved>> = Mutex::new(None);

    pub fn ours() -> bool {
        OURS.load(Relaxed)
    }

    #[derive(Clone, Default, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
    #[serde(default)]
    pub(super) struct Saved {
        /// POWER SAVING
        saving: bool,
        /// Driver version with which a window was about to open. Still there
        /// at the next start: it never did.
        trying: String,
        /// driver version that could not do it
        failed: String,
    }

    fn load() -> Saved {
        crate::data_paths(FILE).iter().find_map(|p| serde_json::from_slice(&std::fs::read(p).ok()?).ok()).unwrap_or_default()
    }

    /// False if the note can't be kept.
    fn save(s: &Saved) -> bool {
        let js = serde_json::to_vec(s).unwrap_or_default();
        crate::data_paths(FILE).iter().any(|p| std::fs::write(p, &js).is_ok())
    }

    #[derive(Clone, PartialEq, Debug)]
    pub(super) struct Card {
        pub nvidia: bool,
        /// NVIDIA's own driver, not nouveau or a virtual machine's
        pub driver: bool,
        /// Intel or AMD graphics that is part of the processor
        pub built_in: bool,
        /// a screen is connected to it
        pub screen: bool,
    }

    /// What the choice depends on.
    #[derive(Clone, PartialEq, Debug)]
    pub(super) struct Machine {
        /// version of the loaded NVIDIA kernel driver
        pub driver: Option<String>,
        /// its GLX library in the same version is installed
        pub library: bool,
        pub cards: Vec<Card>,
        /// one of `VARS` is set
        pub told: bool,
    }

    impl Machine {
        pub(super) fn read(root: &Path, libs: &[PathBuf], told: bool) -> Machine {
            let text = |p: PathBuf| std::fs::read_to_string(p).map(|s| s.trim().to_string()).unwrap_or_default();
            let driver = Some(text(root.join("sys/module/nvidia/version"))).filter(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit() || b == b'.'));
            let library = driver.as_ref().is_some_and(|v| libs.iter().any(|d| d.join(format!("libGLX_nvidia.so.{v}")).exists()));
            // laptop, notebook, sub notebook, tablet, convertible, detachable...
            let laptop = matches!(text(root.join("sys/class/dmi/id/chassis_type")).as_str(), "8" | "9" | "10" | "14" | "30" | "31" | "32");
            let mut cards = Vec::new();
            for dev in std::fs::read_dir(root.join("sys/bus/pci/devices")).into_iter().flatten().flatten() {
                let (slot, dev) = (dev.file_name(), dev.path());
                // display controllers
                if !text(dev.join("class")).starts_with("0x03") {
                    continue;
                }
                let vendor = text(dev.join("vendor"));
                let name = std::fs::read_link(dev.join("driver")).ok().and_then(|d| Some(d.file_name()?.to_string_lossy().into_owned())).unwrap_or_default();
                // drm/card1/card1-eDP-1/status
                let subs = |p: PathBuf| std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path());
                let screen = subs(dev.join("drm")).flat_map(subs).any(|c| text(c.join("status")) == "connected");
                cards.push(Card {
                    nvidia: vendor == "0x10de",
                    driver: name == "nvidia",
                    built_in: match vendor.as_str() {
                        // where Intel's processors have theirs; a card has another place
                        "0x8086" => laptop || slot == "0000:00:02.0",
                        "0x1002" => laptop && name == "amdgpu",
                        _ => false,
                    },
                    screen,
                });
            }
            Machine { driver, library, cards, told }
        }

        /// The driver version if the NVIDIA card is there but has to be asked
        /// for. In all other cases nothing is changed; why is for the log.
        pub(super) fn nvidia_idle(&self) -> Result<&str, &'static str> {
            let Some(v) = &self.driver else { return Err("no NVIDIA driver") };
            if self.told {
                Err("chosen by the environment")
            } else if !self.cards.iter().any(|c| c.nvidia && c.driver) {
                Err("no NVIDIA card")
            } else if !self.cards.iter().any(|c| c.built_in && c.screen) {
                // then it draws the desktop, and games anyway
                Err("no built-in graphics with a screen")
            } else if !self.library {
                Err("the NVIDIA driver and its OpenGL library do not match")
            } else {
                Ok(v)
            }
        }
    }

    /// Where distributions put the library.
    fn libraries() -> Vec<PathBuf> {
        let extra = std::env::var_os("LD_LIBRARY_PATH").unwrap_or_default();
        let usual = ["/usr/lib/x86_64-linux-gnu", "/usr/lib/aarch64-linux-gnu", "/usr/lib64", "/usr/lib", "/usr/lib/nvidia", "/usr/lib/x86_64-linux-gnu/nvidia/current", "/run/opengl-driver/lib"];
        usual.iter().map(PathBuf::from).chain(std::env::split_paths(&extra).filter(|p| p.is_absolute())).collect()
    }

    /// How trying the card went.
    #[derive(Clone, PartialEq, Debug)]
    pub(super) enum Tried {
        /// with the name of the card
        Works(String),
        Fails,
        /// there is not even a display; no fault of the card
        NoDisplay,
    }

    /// Whether to ask for the NVIDIA card, and the note to keep. `try_it` is
    /// only called when all else speaks for it.
    pub(super) fn decide(m: &Machine, mut s: Saved, try_it: impl FnOnce() -> Tried) -> (Result<String, &'static str>, Saved) {
        if !s.trying.is_empty() {
            s.failed = std::mem::take(&mut s.trying);
        }
        let v = match m.nvidia_idle() {
            Ok(v) => v.to_string(),
            Err(why) => return (Err(why), s),
        };
        if s.saving {
            return (Err("POWER SAVING"), s);
        }
        // a new driver gets a new chance
        if s.failed == v {
            return (Err("the NVIDIA card did not start here before"), s);
        }
        match try_it() {
            Tried::Works(name) => {
                (s.trying, s.failed) = (v, String::new());
                (Ok(name), s)
            }
            Tried::Fails => {
                s.failed = v;
                (Err("the NVIDIA card does not start"), s)
            }
            Tried::NoDisplay => (Err("no display"), s),
        }
    }

    fn ask_for_nvidia(c: &mut Command) {
        c.env(VARS[0], "1").env(VARS[1], "nvidia");
    }

    /// Before the window opens, while there is only this thread.
    pub fn choose() {
        let told = VARS.iter().any(|v| std::env::var_os(v).is_some());
        let before = load();
        let (r, mut after) = decide(&Machine::read(Path::new("/"), &libraries(), told), before.clone(), || match std::env::current_exe() {
            Ok(exe) => {
                let mut c = Command::new(exe);
                ask_for_nvidia(c.arg(PROBE));
                run_probe(&mut c, PROBE_TIME)
            }
            Err(_) => Tried::NoDisplay,
        });
        // without the note a crash would come back at every start
        let kept = after == before || save(&after);
        match r {
            Ok(name) if kept => {
                eprintln!("graphics card: asking for {}", super::short(&name));
                // no other thread is running yet
                unsafe {
                    std::env::set_var(VARS[0], "1");
                    std::env::set_var(VARS[1], "nvidia");
                }
                OURS.store(true, Relaxed);
            }
            Ok(_) => eprintln!("graphics card: as the system chooses, {FILE} can't be written"),
            Err(why) => eprintln!("graphics card: as the system chooses ({why})"),
        }
        after.trying.clear();
        *STARTED.lock().unwrap() = Some(after);
    }

    /// Runs the probe and reads its answer.
    pub(super) fn run_probe(c: &mut Command, time: Duration) -> Tried {
        let Ok(mut child) = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return Tried::NoDisplay };
        let until = Instant::now() + time;
        let ok = loop {
            match child.try_wait() {
                Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(5)),
                Ok(Some(st)) => break st.success(),
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break false;
                }
            }
        };
        let mut out = String::new();
        let _ = child.stdout.take().map(|o| o.take(4096).read_to_string(&mut out));
        let mut l = out.lines();
        match (l.next(), l.next(), l.next()) {
            (Some("display"), Some(vendor), Some(name)) if ok && vendor.contains("NVIDIA") => Tried::Works(name.into()),
            (Some("display"), ..) => Tried::Fails,
            _ => Tried::NoDisplay,
        }
    }

    /// In the process that tries: the same way to a window as the game's, but
    /// it stays invisible.
    pub fn probe() -> ! {
        let say = |s: &str| {
            let _ = writeln!(std::io::stdout(), "{s}").and_then(|_| std::io::stdout().flush());
        };
        let r = macroquad::miniquad::native::linux_x11::probe(&crate::window_conf().miniquad_conf, || say("display"));
        if let Some((vendor, name)) = &r {
            say(vendor);
            say(name);
        }
        std::process::exit(if r.is_some() { 0 } else { 1 });
    }

    /// The window is up.
    pub fn worked() {
        if ours() {
            let s = load();
            save(&Saved { trying: String::new(), ..s });
        }
    }

    pub fn row() -> Option<String> {
        Some(if load().saving { "POWER SAVING" } else { "AUTO" }.into())
    }

    /// The other choice, from the next start on. It also forgets a failure.
    pub fn cycle() {
        save(&Saved { saving: !load().saving, ..Default::default() });
    }

    /// What stands below the options.
    pub fn note() -> String {
        let started = STARTED.lock().unwrap().clone().unwrap_or_default();
        let now = load();
        let end = if now.saving != started.saving || (!started.failed.is_empty() && now.failed.is_empty()) {
            "CHANGES WITH THE NEXT START OF THE GAME"
        } else if !now.failed.is_empty() {
            "THE NVIDIA CARD DID NOT START, SWITCH TWICE TO TRY AGAIN"
        } else if now.saving {
            "POWER SAVING IS THE BUILT-IN GRAPHICS OF A LAPTOP"
        } else {
            "AUTO IS THE NVIDIA CARD OF A LAPTOP"
        };
        format!("IN USE: {}  ·  {end}", super::card())
    }
}

#[cfg(all(test, target_os = "linux"))]
#[path = "gpu_tests.rs"]
mod tests;
