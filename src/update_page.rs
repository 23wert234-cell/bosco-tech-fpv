//! What the player sees of an update: the mark at the menu's UPDATE row and
//! the page behind it. The work is done in update.rs, on a thread of its own.
use crate::update::{self, Age, CHECK_EVERY, Fail, Job, Kind, Manifest, SITE, Way, compare};
use crate::version::{self, CHANGES, DIM, GREEN, TEXT};
use macroquad::prelude::*;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, atomic::Ordering::Relaxed};
use std::time::{Duration, Instant};

/// the page's number among the menu's pages
pub const MENU: usize = crate::boom::MENU + 1;
/// The frames after which a new version counts as running.
const RUNNING: u32 = 90;

const BLUE: Color = Color::new(0.35, 0.85, 1.0, 1.0);
const RED: Color = Color::new(1.0, 0.42, 0.36, 1.0);
const AMBER: Color = Color::new(1.0, 0.80, 0.42, 1.0);

#[derive(Clone, PartialEq, Debug)]
enum View {
    Idle,
    Checking,
    /// nothing newer; `making`: but GitHub is building something
    Latest { making: bool },
    News(Way),
    Working,
    /// `note`: why the restart did not work
    Ready { note: Option<String> },
    /// the new version is being put in place and started
    Restarting,
    /// `look`: it was only the look for a new version that failed
    Failed { text: String, build: bool, look: bool },
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Btn {
    Update,
    Build,
    Later,
    Close,
    Play,
    Cancel,
    Restart,
    Retry,
}

impl Btn {
    fn label(self) -> &'static str {
        match self {
            Btn::Update => "UPDATE",
            Btn::Build => "COMPILE HERE (SLOW)",
            Btn::Later => "LATER",
            Btn::Close => "CLOSE",
            Btn::Play => "KEEP PLAYING",
            Btn::Cancel => "CANCEL",
            Btn::Restart => "RESTART NOW",
            Btn::Retry => "TRY AGAIN",
        }
    }
}

impl View {
    /// The buttons, and which one is picked at first: never one that stops
    /// or starts something big by accident. RESTART NOW may be: it only ends
    /// the menu, and `input` picks LATER when it would end more.
    fn buttons(&self) -> (&'static [Btn], usize) {
        match self {
            View::Idle | View::Checking | View::Latest { making: false } | View::News(Way::No(_)) => (&[Btn::Close], 0),
            View::Latest { making: true } => (&[Btn::Build, Btn::Close], 1),
            View::News(Way::Ready) => (&[Btn::Update, Btn::Later], 0),
            View::News(Way::Build(_)) => (&[Btn::Build, Btn::Later], 1),
            View::Working => (&[Btn::Play, Btn::Cancel], 0),
            View::Ready { .. } => (&[Btn::Restart, Btn::Later], 0),
            View::Restarting => (&[], 0),
            View::Failed { build: false, .. } => (&[Btn::Retry, Btn::Close], 0),
            View::Failed { build: true, .. } => (&[Btn::Retry, Btn::Build, Btn::Close], 0),
        }
    }
}

/// What a thread works on.
#[derive(Clone, Copy, PartialEq)]
enum Task {
    /// without a word if it fails
    Quiet,
    Check,
    Get { again: bool },
    Build,
}

struct Shared {
    view: View,
    manifest: Option<Manifest>,
    /// the one whose result counts
    job: Arc<Job>,
    /// the new version waits for this game to end
    leave: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    None,
    /// only a sound
    Click,
    Close,
}

pub struct Page {
    shared: Arc<Mutex<Shared>>,
    task: Task,
    next_check: Instant,
    /// a failure from now on is one the player has not seen yet
    unseen: bool,
    sel: usize,
    scroll: usize,
    /// the view the picked button belongs to, and since when it is there
    shown: View,
    since: Instant,
    hat: i32,
    /// for the speed
    seen: VecDeque<(Instant, u64)>,
    frames: u32,
}

impl Page {
    pub fn new() -> Page {
        let (checked, manifest, trouble) = if update::hands_off() { (0, None, None) } else { SITE.last() };
        let past = update::now().checked_sub(checked).unwrap_or(CHECK_EVERY);
        let view = trouble.map_or(View::Idle, |text| View::Failed { text, build: false, look: false });
        Page {
            unseen: true,
            shown: view.clone(),
            shared: Arc::new(Mutex::new(Shared { view, manifest, job: Arc::default(), leave: false })),
            task: Task::Check,
            next_check: Instant::now() + Duration::from_secs(CHECK_EVERY.saturating_sub(past)),
            sel: 0,
            scroll: 0,
            since: Instant::now(),
            hat: 0,
            seen: VecDeque::new(),
            frames: 0,
        }
    }

    /// Every frame. After a while the new version has proven itself.
    pub fn frame(&mut self) {
        self.frames = self.frames.saturating_add(1);
        if self.frames == RUNNING && !update::hands_off() {
            if let Some(c) = CHANGES.first() {
                SITE.started(&c.commit);
            }
        }
    }

    /// While the menu is open: asks GitHub now and then.
    pub fn quiet_check(&mut self, on: bool) {
        if !on || Instant::now() < self.next_check || update::hands_off() {
            return;
        }
        self.next_check = Instant::now() + Duration::from_secs(CHECK_EVERY);
        if self.view() == View::Idle {
            self.run(Task::Quiet);
        }
    }

    fn view(&self) -> View {
        self.shared.lock().unwrap().view.clone()
    }

    fn newer(&self) -> bool {
        self.shared.lock().unwrap().manifest.as_ref().is_some_and(|m| compare(&CHANGES, m) == Age::Newer)
    }

    /// The mark at the UPDATE row.
    fn mark(&self) -> Option<(String, Color)> {
        match self.view() {
            View::Working => {
                let job = self.shared.lock().unwrap().job.clone();
                let (done, total) = (job.done.load(Relaxed), job.total.load(Relaxed));
                Some((if total > 0 { format!("{}%", done * 100 / total) } else { "...".into() }, BLUE))
            }
            View::Ready { .. } => Some(("READY".into(), GREEN)),
            View::Failed { .. } if self.unseen => Some(("!".into(), RED)),
            _ if self.newer() => Some(("NEW".into(), GREEN)),
            _ => None,
        }
    }

    pub fn draw_mark(&self, x: f32, y: f32) {
        if let Some((t, col)) = self.mark() {
            let w = measure_text(&t, None, 16, 1.0).width;
            draw_rectangle(x, y - 16.0, w + 14.0, 20.0, Color { a: 0.16, ..col });
            draw_rectangle_lines(x, y - 16.0, w + 14.0, 20.0, 1.0, Color { a: 0.7, ..col });
            draw_text(&t, x + 7.0, y - 1.0, 16.0, col);
        }
    }

    /// The UPDATE row was picked.
    pub fn open(&mut self) {
        match self.view() {
            View::Working | View::Ready { .. } | View::Restarting | View::Checking => {}
            View::Failed { .. } if self.unseen => {}
            _ => self.run(Task::Check),
        }
        self.scroll = 0;
        self.shown = View::Idle;
    }

    fn run(&mut self, task: Task) {
        let job = Arc::new(Job::default());
        let m = {
            let mut s = self.shared.lock().unwrap();
            s.job = job.clone();
            match task {
                Task::Quiet => {}
                Task::Check => s.view = View::Checking,
                _ => s.view = View::Working,
            }
            s.manifest.clone()
        };
        if task != Task::Quiet {
            (self.task, self.unseen) = (task, true);
        }
        self.seen.clear();
        let shared = self.shared.clone();
        std::thread::spawn(move || {
            let (view, manifest) = work(task, m, &job);
            let mut s = shared.lock().unwrap();
            // cancelled, or something else was started meanwhile
            if !Arc::ptr_eq(&s.job, &job) || job.cancelled() {
                return;
            }
            if let Some(m) = manifest {
                s.manifest = Some(m);
            }
            s.view = view;
        });
    }

    fn cancel(&mut self) {
        let mut s = self.shared.lock().unwrap();
        s.job.cancel();
        // the way was open a moment ago
        s.view = if self.task == Task::Build { View::Idle } else { View::News(Way::Ready) };
    }

    /// The game ends.
    pub fn quit(&self) {
        let job = self.shared.lock().unwrap().job.clone();
        job.cancel();
        SITE.tidy();
    }

    /// Not on the game's thread: git and the start of a program take their
    /// time, and the player sees that something happens.
    fn restart(&mut self) {
        self.shared.lock().unwrap().view = View::Restarting;
        self.task = Task::Check;
        let shared = self.shared.clone();
        std::thread::spawn(move || {
            let r = SITE.apply().and_then(|_| SITE.relaunch());
            let mut s = shared.lock().unwrap();
            match r {
                Ok(()) => s.leave = true,
                Err(f) => {
                    eprintln!("update: {f:?}");
                    s.view = match f {
                        Fail::NoRestart => View::Ready { note: Some(f.text()) },
                        _ => View::Failed { text: f.text(), build: false, look: false },
                    };
                }
            }
        });
    }

    /// The game has to end now, the new version waits for that.
    pub fn leaving(&self) -> bool {
        self.shared.lock().unwrap().leave
    }

    /// Keys, mouse and pad while the page is open. `ends`: a restart would
    /// end a flight or leave a server.
    pub fn input(&mut self, pad: u32, ends: bool) -> Act {
        let view = self.view();
        if view != self.shown {
            // what is pressed now was meant for the button before
            (self.sel, self.since) = (view.buttons().1, Instant::now());
            if ends && matches!(view, View::Ready { .. }) {
                self.sel = 1;
            }
            self.shown = view.clone();
        }
        let n = view.buttons().0.len();
        if n == 0 {
            return Act::None;
        }
        // the buttons of a radio are switches, and its axes stand anywhere
        let radio = crate::CAL.lock().unwrap().as_ref().is_some_and(|c| c.kind == 1);
        let pad = if radio { 0 } else { pad };
        let hat = if radio { 0 } else { crate::PAD_RAW.lock().unwrap().map_or(0, |r| (r[6] as i32) / 16384) };
        let flick = if hat != std::mem::replace(&mut self.hat, hat) { hat } else { 0 };
        let key = |k: &[KeyCode]| k.iter().any(|&k| is_key_pressed(k));
        if key(&[KeyCode::A, KeyCode::Left]) || flick < 0 || pad & 1 << 4 != 0 {
            self.sel = (self.sel + n - 1) % n;
        }
        if key(&[KeyCode::D, KeyCode::Right, KeyCode::Tab]) || flick > 0 || pad & 1 << 5 != 0 {
            self.sel = (self.sel + 1) % n;
        }
        let wheel = mouse_wheel().1;
        if key(&[KeyCode::W, KeyCode::Up]) || wheel > 0.01 {
            self.scroll = self.scroll.saturating_sub(1);
        }
        if key(&[KeyCode::S, KeyCode::Down]) || wheel < -0.01 {
            self.scroll += 1;
        }
        if key(&[KeyCode::Escape]) || pad & 2 != 0 {
            return Act::Close;
        }
        let mouse = Vec2::from(mouse_position());
        let (r, s) = version::frame(HEIGHT);
        let over = button_rects(r, s, n).iter().position(|b| b.contains(mouse));
        if let (Some(i), true) = (over, mouse_delta_position() != Vec2::ZERO) {
            self.sel = i;
        }
        let click = is_mouse_button_pressed(MouseButton::Left) && over.is_some();
        if !(click || key(&[KeyCode::Enter, KeyCode::Space]) || pad & 1 != 0) || !self.awake(click) {
            return Act::None;
        }
        if click {
            self.sel = over.unwrap_or(0);
        }
        match view.buttons().0[self.sel.min(n - 1)] {
            Btn::Later | Btn::Close | Btn::Play => return Act::Close,
            Btn::Restart => self.restart(),
            Btn::Update => self.run(Task::Get { again: false }),
            Btn::Build => self.run(Task::Build),
            Btn::Cancel => self.cancel(),
            Btn::Retry => self.run(match self.task {
                Task::Get { .. } => Task::Get { again: true },
                t => t,
            }),
        }
        Act::Click
    }

    /// The buttons take a press. A key goes to the picked one, wherever the
    /// player looks, so RESTART NOW gives them longer to notice.
    fn awake(&self, mouse: bool) -> bool {
        let wait = if !mouse && matches!(self.shown, View::Ready { .. }) { 0.8 } else { 0.35 };
        self.since.elapsed().as_secs_f32() >= wait
    }

    /// Bytes per second over the last few seconds.
    fn speed(&mut self, done: u64) -> f64 {
        let now = Instant::now();
        if self.seen.back().is_none_or(|b| b.1 > done || now - b.0 > Duration::from_millis(200)) {
            if self.seen.back().is_some_and(|b| b.1 > done) {
                self.seen.clear();
            }
            self.seen.push_back((now, done));
        }
        while self.seen.len() > 16 {
            self.seen.pop_front();
        }
        let first = self.seen[0];
        let t = (now - first.0).as_secs_f64();
        if t < 0.4 { 0.0 } else { (done - first.1) as f64 / t }
    }

    pub fn draw(&mut self, ends: Option<&str>) {
        let (view, manifest, job) = {
            let s = self.shared.lock().unwrap();
            (s.view.clone(), s.manifest.clone(), s.job.clone())
        };
        if matches!(view, View::Failed { .. }) {
            self.unseen = false;
        }
        let (r, s) = version::frame(HEIGHT);
        let p = 20.0 * s;
        let px = |v: f32| (v * s).round();
        let write = |t: &str, x: f32, y: f32, fs: f32, col: Color| draw_text(t, x, y, px(fs), col).width;
        version::draw_frame(r);
        let (title, accent) = match &view {
            View::Idle | View::Checking => ("LOOKING FOR UPDATES...", BLUE),
            View::Latest { making: false } => ("YOU HAVE THE NEWEST VERSION", GREEN),
            View::Latest { making: true } => ("A NEW VERSION IS ON ITS WAY", BLUE),
            View::News(_) => ("NEW VERSION AVAILABLE", GREEN),
            View::Working if self.task == Task::Build => ("COMPILING THE UPDATE", BLUE),
            View::Working => ("DOWNLOADING THE UPDATE", BLUE),
            View::Ready { .. } => ("THE UPDATE IS READY", GREEN),
            View::Restarting => ("RESTARTING...", GREEN),
            View::Failed { look: true, .. } => ("LOOKING FOR UPDATES DID NOT WORK", RED),
            View::Failed { .. } => ("THE UPDATE DID NOT WORK", RED),
        };
        write(title, r.x + p, r.y + 34.0 * s, 26.0, accent);

        // from which version to which one
        let y = r.y + 62.0 * s;
        let mut x = r.x + p;
        x += write("NOW  ", x, y, 17.0, DIM);
        x += write(&version::own_label(), x, y, 17.0, TEXT);
        let news = manifest.as_ref().filter(|m| matches!(compare(&CHANGES, m), Age::Newer | Age::Unknown));
        if let Some(m) = news {
            x += write("     NEW  ", x, y, 17.0, DIM);
            write(&version::label(&m.commit, m.date), x, y, 17.0, GREEN);
        }

        // what changed, or what there is to say instead
        let top = 78.0;
        let area = Rect::new(r.x + p, r.y + top * s, r.w - 2.0 * p, r.h - (top + 132.0) * s);
        let say = |t: &str, y: f32, fs: f32, col: Color| {
            for (i, l) in version::wrap(t, area.w, px(fs)).iter().enumerate() {
                write(l, area.x, y + (i as f32 + 0.75) * (fs * 1.3) * s, fs, col);
            }
        };
        match (&view, news) {
            (View::Failed { text, .. }, _) => {
                say(text, area.y + 8.0 * s, 20.0, TEXT);
                say("The version you have keeps working as before.", area.y + area.h - 20.0 * s, 17.0, DIM);
            }
            (View::Latest { making }, _) => say(
                if *making {
                    "GitHub is building it right now, which takes about ten minutes. Look again later, or compile it on this computer."
                } else {
                    "There is nothing to update."
                },
                area.y + 8.0 * s,
                20.0,
                TEXT,
            ),
            (View::Idle | View::Checking, _) | (_, None) => {}
            (_, Some(m)) => {
                write("WHAT CHANGED", area.x, area.y + 13.0 * s, 15.0, DIM);
                let list = Rect::new(area.x, area.y + 20.0 * s, area.w, area.h - 20.0 * s);
                version::draw_changes(&m.news(&CHANGES), list, s, &mut self.scroll);
            }
        }

        // how far it is
        let y = r.y + r.h - 122.0 * s;
        match &view {
            View::News(Way::Ready) => {
                let mb = manifest.as_ref().map_or(0.0, |m| SITE.size(m) as f64 / 1e6);
                let extra = if matches!(SITE.kind, Kind::Git(_)) { " AND THE CHANGED GAME FILES" } else { "" };
                write(&format!("DOWNLOAD  {mb:.1} MB{extra}"), area.x, y + 18.0 * s, 17.0, TEXT);
                write("You can go on flying meanwhile. Nothing restarts by itself.", area.x, y + 42.0 * s, 16.0, DIM);
            }
            View::News(Way::Build(why)) => say(&format!("{why} Compiling it on this computer takes many minutes."), y, 16.0, AMBER),
            View::News(Way::No(why)) => say(why, y, 16.0, AMBER),
            View::Working => {
                let (done, total) = (job.done.load(Relaxed), job.total.load(Relaxed));
                let step = job.step.lock().unwrap().clone();
                let speed = self.speed(done);
                let line = if !step.is_empty() && self.task == Task::Build && total == 0 {
                    let t = self.since.elapsed().as_secs();
                    format!("{step}  ·  {}:{:02}  ·  THIS TAKES MANY MINUTES", t / 60, t % 60)
                } else if !step.is_empty() {
                    step
                } else if done == 0 {
                    "CONNECTING...".into()
                } else {
                    progress(done, total, speed)
                };
                write(&line, area.x, y + 18.0 * s, 18.0, BLUE);
                let bar = Rect::new(area.x, y + 30.0 * s, area.w, 12.0 * s);
                draw_rectangle(bar.x, bar.y, bar.w, bar.h, Color::new(0.12, 0.15, 0.20, 1.0));
                if total > 0 {
                    draw_rectangle(bar.x, bar.y, bar.w * (done as f32 / total as f32).min(1.0), bar.h, BLUE);
                } else {
                    // nobody knows how long: something that only moves
                    let t = (get_time() as f32 * 0.4).fract();
                    draw_rectangle(bar.x + bar.w * 0.8 * (1.0 - (2.0 * t - 1.0).abs()), bar.y, bar.w * 0.2, bar.h, Color { a: 0.6, ..BLUE });
                }
            }
            View::Ready { note: Some(why) } => say(why, y, 16.0, AMBER),
            View::Ready { note: None } => {
                write("RESTART NOW starts the new version. So does the next start of the game.", area.x, y + 18.0 * s, 17.0, TEXT);
                if let Some(e) = ends {
                    write(e, area.x, y + 42.0 * s, 16.0, AMBER);
                }
            }
            View::Restarting => {
                write("The game closes and comes back as the new version in a moment.", area.x, y + 18.0 * s, 17.0, TEXT);
            }
            _ => {}
        }

        let list = view.buttons().0;
        for (i, (b, q)) in list.iter().zip(button_rects(r, s, list.len())).enumerate() {
            // for a moment after they appear they take no press
            let off = view == self.shown && !self.awake(false);
            let on = i == self.sel.min(list.len() - 1);
            let col = if off { Color::new(0.45, 0.48, 0.52, 1.0) } else if on { GREEN } else { TEXT };
            draw_rectangle(q.x, q.y, q.w, q.h, if on { Color { a: 0.14, ..col } } else { Color::new(0.12, 0.16, 0.21, 0.95) });
            draw_rectangle_lines(q.x, q.y, q.w, q.h, if on { 3.0 } else { 1.5 }, Color { a: if on { 0.95 } else { 0.35 }, ..col });
            let fs = px(20.0);
            let w = measure_text(b.label(), None, fs as u16, 1.0).width;
            draw_text(b.label(), q.x + (q.w - w) / 2.0, q.y + q.h / 2.0 + fs * 0.28, fs, col);
        }
        let hint = "A/D PICKS  ·  ENTER  ·  ESC BACK";
        let w = measure_text(hint, None, px(15.0) as u16, 1.0).width;
        write(hint, r.x + r.w - p - w, r.y + 32.0 * s, 15.0, Color { a: 0.75, ..GREEN });
    }
}

/// height of the page at 1280x720, also of WHATS NEW
pub const HEIGHT: f32 = 380.0;

fn button_rects(r: Rect, s: f32, n: usize) -> Vec<Rect> {
    let gap = 14.0 * s;
    let w = ((r.w - 40.0 * s - gap * (n as f32 - 1.0)) / n as f32).min(228.0 * s);
    (0..n).map(|i| Rect::new(r.x + 20.0 * s + i as f32 * (w + gap), r.y + r.h - 56.0 * s, w, 38.0 * s)).collect()
}

/// "31.2 OF 71.4 MB  ·  8.3 MB/s  ·  5 s LEFT"
fn progress(done: u64, total: u64, speed: f64) -> String {
    let mb = |b: u64| b as f64 / 1e6;
    let mut l = format!("{:.1} OF {:.1} MB", mb(done), mb(total));
    if speed > 1e3 {
        let left = (total.saturating_sub(done) as f64 / speed).ceil() as u64;
        l += &format!("  ·  {:.1} MB/s  ·  ", speed / 1e6);
        l += &if left < 90 { format!("{left} s LEFT") } else { format!("{} min LEFT", left.div_ceil(60)) };
    }
    l
}

/// On the thread. The page's next view, and the manifest if it is a new one.
fn work(task: Task, known: Option<Manifest>, job: &Job) -> (View, Option<Manifest>) {
    let git = matches!(SITE.kind, Kind::Git(_));
    let failed = |f: Fail, build: bool| {
        eprintln!("update: {f:?}");
        View::Failed { text: f.text(), build, look: task == Task::Check }
    };
    match task {
        Task::Quiet => (View::Idle, SITE.check(job).ok()),
        Task::Check => match SITE.check(job) {
            Ok(m) => {
                let view = match compare(&CHANGES, &m) {
                    Age::Newer | Age::Unknown => View::News(SITE.way(Some(&m))),
                    Age::Same | Age::Older => View::Latest { making: SITE.in_the_making(&CHANGES, &m) },
                };
                (view, Some(m))
            }
            Err(f) => {
                let build = f == Fail::NotReady && matches!(SITE.way(None), Way::Build(_));
                (failed(f, build), None)
            }
        },
        Task::Get { again } => {
            // a failed download may mean that there is a newer version by now
            let m = match (known, again) {
                (Some(m), false) => Ok(m),
                _ => SITE.check(job),
            };
            match m.and_then(|m| SITE.get(&m, job).map(|_| m)) {
                Ok(m) => (View::Ready { note: None }, Some(m)),
                Err(f) => {
                    let build = git && f == Fail::WontRun;
                    (failed(f, build), None)
                }
            }
        }
        Task::Build => match SITE.build(job) {
            Ok(()) => (View::Ready { note: None }, None),
            Err(f) => (failed(f, false), None),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_reads_well() {
        assert_eq!(progress(31_200_000, 71_400_000, 8_300_000.0), "31.2 OF 71.4 MB  ·  8.3 MB/s  ·  5 s LEFT");
        assert_eq!(progress(0, 71_400_000, 0.0), "0.0 OF 71.4 MB", "no guess before it moves");
        assert_eq!(progress(1_000_000, 71_000_000, 100_000.0), "1.0 OF 71.0 MB  ·  0.1 MB/s  ·  12 min LEFT");
        assert_eq!(progress(71_400_000, 71_400_000, 5e6), "71.4 OF 71.4 MB  ·  5.0 MB/s  ·  0 s LEFT");
    }

    #[test]
    fn no_button_does_something_big_by_accident() {
        let views = [
            View::Idle,
            View::Checking,
            View::Latest { making: false },
            View::Latest { making: true },
            View::News(Way::Ready),
            View::News(Way::Build(String::new())),
            View::News(Way::No(String::new())),
            View::Working,
            View::Ready { note: None },
            View::Failed { text: String::new(), build: false, look: true },
            View::Failed { text: String::new(), build: true, look: false },
        ];
        for v in views {
            let (b, first) = v.buttons();
            assert!(!matches!(b[first], Btn::Cancel | Btn::Build), "{v:?}");
            // three of them still fit into a small window
            let r = Rect::new(8.0, 0.0, 624.0, 300.0);
            let q = button_rects(r, 0.8, b.len());
            assert!(q.iter().all(|q| q.x >= r.x && q.x + q.w <= r.x + r.w), "{v:?}");
        }
    }
}
