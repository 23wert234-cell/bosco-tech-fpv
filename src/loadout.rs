//! LOADOUT: an aircraft of one's own for Dogfight and for Kamikaze, beside
//! the one in the garage, and the guns of a Dogfight: how they look and
//! sound. What they do is in proto.rs, where the server has it too.
use super::*;
use crate::net::{proto::*, Profile};

/// `menu_sub` of the page there was for the two, and of theirs
pub const MENU: usize = 16;
pub const DOGFIGHT: usize = 17;
pub const KAMIKAZE: usize = 18;

const OWN: Color = Color::new(1.0, 0.85, 0.35, 1.0);
const THEIRS: Color = Color::new(1.0, 0.5, 0.3, 1.0);
/// The first one is yellow for one's own shots and orange for the others'.
const TRACERS: [(&str, Color); 8] = [
    ("STANDARD", OWN),
    ("RED", Color::new(1.0, 0.25, 0.2, 1.0)),
    ("GREEN", Color::new(0.4, 1.0, 0.35, 1.0)),
    ("CYAN", Color::new(0.3, 0.95, 1.0, 1.0)),
    ("BLUE", Color::new(0.4, 0.6, 1.0, 1.0)),
    ("VIOLET", Color::new(0.78, 0.45, 1.0, 1.0)),
    ("PINK", Color::new(1.0, 0.45, 0.8, 1.0)),
    ("WHITE", Color::new(1.0, 1.0, 1.0, 1.0)),
];

pub fn tracer_color(i: u8, own: bool) -> Color {
    match i {
        0 if !own => THEIRS,
        _ => TRACERS.get(i as usize).map_or(if own { OWN } else { THEIRS }, |t| t.1),
    }
}

/// How a gun looks and sounds.
#[derive(Clone, Copy)]
pub struct Look {
    /// tracers: times the usual width, and length in metres
    pub wide: f32,
    pub long: f32,
    /// a shot: seconds, tone from and to in Hz, part of noise in it
    pub sound: (f32, (f32, f32), f32),
    good: &'static str,
    bad: &'static str,
}

const LOOKS: [Look; GUNS.len()] = [
    Look { wide: 1.0, long: 14.0, sound: (0.11, (260.0, 90.0), 0.75), good: "GOOD AT EVERYTHING", bad: "BEST AT NOTHING" },
    Look { wide: 0.75, long: 8.0, sound: (0.07, (420.0, 170.0), 0.7), good: "A STREAM OF SHOTS, FORGIVES A BAD AIM", bad: "SHORT REACH, HOT IN UNDER 2 SECONDS" },
    Look { wide: 2.2, long: 20.0, sound: (0.26, (130.0, 42.0), 0.6), good: "THREE HITS ARE ENOUGH", bad: "SLOW: EVERY MISS COSTS HALF A SECOND" },
    Look { wide: 0.8, long: 5.0, sound: (0.2, (190.0, 60.0), 0.92), good: "HARD TO MISS WITH UP CLOSE", bad: "NEARLY USELESS BEYOND 60 m" },
    Look { wide: 1.2, long: 34.0, sound: (0.17, (620.0, 110.0), 0.5), good: "FULL DAMAGE UP TO 300 m, HARDLY SPREADS", bad: "THE SLOWEST KILL IN A CLOSE FIGHT" },
];

pub fn look(gun: u8) -> &'static Look {
    LOOKS.get(gun as usize).unwrap_or(&LOOKS[0])
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Airframe {
    #[serde(default = "default_drone_class")]
    class: usize,
    #[serde(default)]
    build: DroneBuild,
    #[serde(default = "default_cam_tilt")]
    tilt: usize,
}

impl Airframe {
    fn clamped(self) -> Airframe {
        Airframe { class: self.class.min(DRONE_SPECS.len() - 1), build: self.build.clamped(), tilt: self.tilt.min(CAM_TILTS.len() - 1) }
    }
}

/// The aircraft for one mode. It is kept while the garage's is flown.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, Default, PartialEq)]
struct Slot {
    #[serde(default)]
    own: bool,
    #[serde(default)]
    craft: Option<Airframe>,
}

/// Kept in multiplayer.json.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Loadouts {
    #[serde(default)]
    dogfight: Slot,
    #[serde(default)]
    kamikaze: Slot,
    #[serde(default)]
    gun: u8,
    #[serde(default)]
    tracer: u8,
}

/// Whose aircraft: 0 the garage's, 1 Dogfight's, 2 Kamikaze's, 3 a quad
/// that is lent for a mini game without aeroplanes.
type Place = usize;
const LENT: Place = 3;

impl Loadouts {
    pub fn clamped(mut self) -> Loadouts {
        for s in [&mut self.dogfight, &mut self.kamikaze] {
            s.craft = s.craft.map(Airframe::clamped);
        }
        self.gun = if (self.gun as usize) < GUNS.len() { self.gun } else { 0 };
        self.tracer = if (self.tracer as usize) < TRACERS.len() { self.tracer } else { 0 };
        self
    }

    pub fn arms(&self) -> Arms {
        [self.gun, self.tracer]
    }

    fn slot(&mut self, at: Place) -> &mut Slot {
        if at == 2 { &mut self.kamikaze } else { &mut self.dogfight }
    }

    /// The aircraft that is flown, in this mode of a server (or none).
    pub fn flown(&self, mode: Option<u8>) -> Place {
        match mode {
            Some(3) if self.dogfight.own => 1,
            Some(2 | net::proto::FRONT) if self.kamikaze.own => 2,
            _ => 0,
        }
    }

    /// The aircraft a page of the menu is about.
    pub fn shown(&self, sub: usize, mode: Option<u8>) -> Place {
        match sub {
            DOGFIGHT => self.flown(Some(3)),
            KAMIKAZE => self.flown(Some(2)),
            pages::GARAGE | pages::COURSES | pages::GHOSTS => 0,
            _ => self.flown(mode),
        }
    }

    fn craft_name(s: &Slot) -> &'static str {
        s.craft.filter(|_| s.own).map_or("GARAGE DRONE", |c| net::short_class(c.class))
    }

    /// For the row in SOLO > DOGFIGHT.
    pub fn summary(&self) -> String {
        format!("{}, {}", Self::craft_name(&self.dogfight), gun(self.gun).name)
    }

    /// Rows of a page; `craft` are those of the garage for an aircraft.
    pub fn lines(&self, sub: usize, craft: Vec<pages::Line>) -> Vec<pages::Line> {
        let set = |head: &str, name: &str, value: &str, help: &str| pages::Line { head: head.into(), name: name.into(), value: value.into(), kind: pages::Kind::Set, help: help.into() };
        let (s, head, help) = match sub {
            DOGFIGHT => (&self.dogfight, "FOR DOGFIGHTS", "the one from the garage, or an aircraft only for dogfights."),
            _ => (&self.kamikaze, "FOR KAMIKAZE", "the one from the garage, or an aircraft only for this. Every blast is the same."),
        };
        let mut v = vec![set(head, "FLY WITH", if s.own { "OWN DRONE" } else { "USE GARAGE DRONE" }, help)];
        if sub == DOGFIGHT {
            v.push(set("GUN", "GUN", gun(self.gun).name, "each has its strengths. In a fight a new one comes with the next respawn."));
            v.push(set("", "TRACERS", TRACERS[self.tracer as usize].0, "the colour of your shots, as everybody sees them."));
        }
        if s.own {
            v.extend(craft);
        }
        v
    }
}

/// Another value for a row of a page. For a row of the aircraft this is its
/// number among them.
pub fn turn(p: &mut Profile, sub: usize, row: usize, dir: i32, garage: Airframe) -> Option<usize> {
    let l = &mut p.loadouts;
    let step = |i: u8, n: usize| (i as i32 + dir).rem_euclid(n as i32) as u8;
    let first = if sub == DOGFIGHT { 3 } else { 1 };
    match row {
        _ if !page(sub) => return None,
        0 => {
            let s = l.slot(sub - MENU);
            s.own = !s.own;
            // it begins as a copy
            s.craft.get_or_insert(garage);
        }
        1 if sub == DOGFIGHT => l.gun = step(l.gun, GUNS.len()),
        2 if sub == DOGFIGHT => l.tracer = step(l.tracer, TRACERS.len()),
        _ => return Some(row - first),
    }
    p.save();
    None
}

/// Is this one of the two pages with an aircraft?
pub fn page(sub: usize) -> bool {
    matches!(sub, DOGFIGHT | KAMIKAZE)
}

/// Pages with the turntable: the garage and those here.
pub fn turntable(sub: usize) -> bool {
    sub == pages::GARAGE || page(sub)
}

/// class, build and camera tilt as the game has them
pub type Vars<'a> = (&'a mut usize, &'a mut DroneBuild, &'a mut usize);

/// The game has one aircraft in its hands: the garage's, or for a while
/// another one. This knows which it is, and keeps the garage's meanwhile.
pub struct Hangar {
    garage: Airframe,
    at: Place,
}

impl Hangar {
    pub fn new() -> Hangar {
        Hangar { garage: Airframe { class: default_drone_class(), build: DroneBuild::default(), tilt: default_cam_tilt() }, at: 0 }
    }

    /// Puts the aircraft away and takes out another one. True if it was one
    /// of the loadouts and has been changed.
    pub fn show(&mut self, to: Place, l: &mut Loadouts, v: Vars) -> bool {
        let now = Airframe { class: *v.0, build: *v.1, tilt: *v.2 };
        let mut changed = false;
        if self.at == 0 {
            self.garage = now;
        } else if self.at != LENT {
            changed = l.slot(self.at).craft.replace(now) != Some(now);
        }
        if to != self.at {
            let c = if to == 0 { self.garage } else if to == LENT { Airframe { class: default_drone_class(), build: DroneBuild::default(), tilt: default_cam_tilt() } } else { l.slot(to).craft.unwrap_or(self.garage) };
            (*v.0, *v.1, *v.2) = (c.class, c.build, c.tilt);
            self.at = to;
        }
        changed
    }

    /// The same place, or the lent quad where aeroplanes can't play and
    /// `class` or the one in the garage is one. The garage's own page always
    /// shows what is in it.
    pub fn instead(&self, to: Place, sub: usize, no_planes: bool, class: usize) -> Place {
        let own = if self.at == 0 { class } else { self.garage.class };
        if to == 0 && no_planes && sub != pages::GARAGE && is_wing(own) { LENT } else { to }
    }

    /// The garage's aircraft; `now` is the one in hand.
    pub fn garage(&self, class: usize, build: DroneBuild, tilt: usize) -> Airframe {
        if self.at == 0 { Airframe { class, build, tilt } } else { self.garage }
    }

}

impl Airframe {
    pub fn parts(self) -> (usize, DroneBuild, usize) {
        (self.class, self.build, self.tilt)
    }
}

/// What stands beside the rows: the turntable with its buttons.
pub struct Panel {
    pub all: Rect,
}

pub fn panel() -> Panel {
    panel_in(pages::here().split(true).1)
}

fn panel_in(side: Rect) -> Panel {
    Panel { all: Rect { h: side.h.min(side.w * 0.69 + 156.0), ..side } }
}

impl Panel {
    /// Of the aircraft; below it are the numbers.
    pub fn picture(&self) -> Rect {
        let r = self.all;
        Rect::new(r.x + 4.0, r.y + 32.0, r.w - 8.0, ((r.w - 8.0) * 0.69).round())
    }

    /// PROPS, the tag of the weight, HEAR GUN.
    pub fn button(&self, i: usize) -> Rect {
        Rect::new(self.all.right() - 154.0, self.all.y + 6.0 + i as f32 * 28.0, 142.0, 22.0)
    }

    /// [G], a shot of the gun to listen to. With `ask` nothing is drawn: is it
    /// clicked?
    pub fn gun_button(&self, ask: bool) -> bool {
        let r = self.button(2);
        if ask {
            return is_mouse_button_pressed(MouseButton::Left) && r.contains(mouse_position().into());
        }
        draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.12, 0.16, 0.21, 0.95));
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 2.0, Color::new(0.45, 1.0, 0.6, 0.75));
        draw_text("[G] HEAR GUN", r.x + 10.0, r.y + 16.0, 15.0, Color::new(0.85, 0.95, 0.90, 1.0));
        false
    }
}

/// What the gun does, below the numbers of the aircraft.
pub fn draw_info(sub: usize, l: &Loadouts, x: f32, y: f32) {
    if sub != DOGFIGHT {
        return;
    }
    let (g, k) = (gun(l.gun), look(l.gun));
    let grey = Color::new(0.80, 0.85, 0.90, 1.0);
    let w = draw_text(g.name, x, y, 20.0, WHITE).width;
    // a tracer in its colour, growing towards its end like in the air
    let (a, b, t) = (x + w + 14.0, x + w + 24.0 + 3.0 * k.long, 2.5 * k.wide);
    draw_triangle(vec2(a, y - 6.0), vec2(b, y - 6.0 - t), vec2(b, y - 6.0 + t), tracer_color(l.tracer, true));
    let dmg = if g.pellets > 1 { format!("{}x{:.0}", g.pellets, g.damage.0) } else { format!("{:.0}", g.damage.0) };
    draw_text(&format!("DAMAGE {dmg}   {:.1} SHOTS/s   REACH {:.0} m", 1.0 / g.dt, g.range), x, y + 19.0, 15.0, grey);
    draw_text(&format!("+ {}", k.good), x, y + 36.0, 14.0, Color::new(0.45, 1.0, 0.6, 1.0));
    draw_text(&format!("- {}", k.bad), x, y + 52.0, 14.0, Color::new(1.0, 0.62, 0.45, 1.0));
}

/// The same as lines of text, for the page's menu on phones.
pub fn info(sub: usize, l: &Loadouts) -> Vec<String> {
    let (g, k) = (gun(l.gun), look(l.gun));
    match sub {
        KAMIKAZE => vec!["LOOKS AND HANDLING ONLY: EVERY BLAST IS THE SAME".into()],
        DOGFIGHT => {
            let dmg = if g.pellets > 1 { format!("{}x{:.0}", g.pellets, g.damage.0) } else { format!("{:.0}", g.damage.0) };
            vec![
                format!("{}: DAMAGE {dmg}   {:.1} SHOTS/s   REACH {:.0} m", g.name, 1.0 / g.dt, g.range),
                format!("+ {}   - {}", k.good, k.bad),
                "IN A FIGHT IT COMES WITH THE NEXT RESPAWN".into(),
            ]
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pvp::{first_hit, Guns};

    fn profile() -> Profile {
        serde_json::from_str("{}").unwrap()
    }

    /// Seconds to shoot down a 5" quad that hovers there, aimed at its
    /// middle and the trigger held; the mean of many tries.
    fn kill_time(kind: u8, dist: f32) -> f32 {
        let (g, dt, mut seed) = (gun(kind), 1.0 / 120.0, 9u32);
        let mut rnd = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / 8_388_608.0 - 1.0
        };
        let there = [(1, vec3(0.0, 0.0, -dist), 5)];
        let one = |rnd: &mut dyn FnMut() -> f32| {
            let mut guns = Guns::of(kind);
            (0..120).for_each(|_| _ = guns.step(false, dt));
            let mut hp = 100;
            for i in 0..120 * 60 {
                if guns.step(true, dt) {
                    let n = (0..g.pellets).filter(|_| first_hit(Vec3::ZERO, guns.scatter(Vec3::NEG_Z, Vec3::Y, rnd(), rnd()), g.range, there.into_iter()).is_some()).count();
                    hp -= n as i32 * g.damage(dist) as i32;
                    if hp <= 0 {
                        return i as f32 * dt;
                    }
                }
            }
            60.0
        };
        (0..200).map(|_| one(&mut rnd)).sum::<f32>() / 200.0
    }

    /// Damage a second in the long run at the best length of the bursts.
    fn sustained(kind: u8, dist: f32) -> f32 {
        let (g, dt) = (gun(kind), 1.0 / 60.0);
        let run = |on: f32, off: f32| {
            let mut guns = Guns::of(kind);
            let n = (0..60 * 120).filter(|i| guns.step(*i as f32 * dt % (on + off) < on, dt)).count();
            n as f32 * g.damage(dist) as f32 * g.pellets as f32 / 120.0
        };
        let steps = |n: u32| (1..=n).map(|i| i as f32 * 0.2);
        steps(12).flat_map(|on| steps(12).map(move |off| run(on, off))).fold(0.0, f32::max)
    }

    const BEST: [f32; 5] = [60.0, 40.0, 100.0, 15.0, 250.0];

    #[test]
    fn no_gun_is_simply_the_best() {
        let kill: Vec<f32> = (0..5).map(|k| kill_time(k, BEST[k as usize])).collect();
        let long: Vec<f32> = (0..5).map(|k| sustained(k, BEST[k as usize])).collect();
        for k in 0..5u8 {
            let at = [10.0, 40.0, 80.0, 120.0, 200.0, 250.0, 350.0].map(|d| if d > gun(k).range { "-".into() } else { format!("{:.2}", kill_time(k, d)) });
            println!("T {:<11} kill {:.2} s, long run {:.0}/s; at 10 40 80 120 200 250 350 m: {}", gun(k).name, kill[k as usize], long[k as usize], at.join(" "));
        }
        for k in 0..5 {
            assert!((0.75..=1.35).contains(&kill[k]), "{}: {:.2} s", GUNS[k].name, kill[k]);
            assert!((0.8..=1.25).contains(&(long[k] / long[0])), "{}: {:.0} a second, not {:.0}", GUNS[k].name, long[k], long[0]);
        }
        // and each has a distance where another one is clearly better
        let worse = |a: u8, b: u8, d: f32| assert!(gun(a).range < d || kill_time(a, d) > 1.25 * kill_time(b, d), "{} at {d}: {} {}", gun(a).name, kill_time(a, d), kill_time(b, d));
        worse(0, 4, 250.0);
        worse(1, 0, 120.0);
        worse(2, 4, 220.0);
        worse(3, 0, 50.0);
        worse(4, 0, 30.0);
        worse(4, 1, 30.0);
    }

    /// Whatever somebody does with the trigger, and at any frame rate: what
    /// this game lets through, the server takes.
    #[test]
    fn the_server_refuses_no_honest_shot() {
        for kind in 0..5u8 {
            let ((rate, burst), (long, cold)) = (gun(kind).rate_limit(), gun(kind).heat_limit());
            for fps in [30, 60, 144] {
                for (on, off) in [(60.0, 0.0), (0.05, 0.05), (0.2, 0.3), (0.5, 0.4), (1.0, 0.7), (1.5, 1.0), (2.0, 2.5), (4.0, 3.0)] {
                    let dt = 1.0 / fps as f32;
                    let mut guns = Guns::of(kind);
                    let (mut a, mut b) = (burst, cold);
                    for i in 0..fps * 60 {
                        (a, b) = ((a + rate * dt).min(burst), (b + long * dt).min(cold));
                        // shot down every 7 s, and a second later back with cold guns
                        let t = i as f32 * dt % 8.0;
                        if t > 7.0 {
                            guns = Guns::of(kind);
                        } else if guns.step(t % (on + off) < on, dt) {
                            assert!(a >= 1.0 && b >= 1.0, "{} {fps} fps, {on} on {off} off: rate {a:.1} heat {b:.1}", gun(kind).name);
                            (a, b) = (a - 1.0, b - 1.0);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn old_files_load_and_nothing_changes() {
        let p: Profile = serde_json::from_str(r#"{"name":"ACE","host":"x:1","bots":2}"#).unwrap();
        assert_eq!((&p.loadouts, p.loadouts.arms()), (&Loadouts::default(), [0, 0]));
        for mode in [None, Some(0), Some(1), Some(2), Some(3)] {
            assert_eq!(p.loadouts.flown(mode), 0);
        }
        // and one that makes no sense
        let l: Loadouts = serde_json::from_str(r#"{"dogfight":{"own":true,"craft":{"class":99,"tilt":50,"build":{"led_col":70}}},"gun":9,"tracer":200}"#).unwrap();
        let l = l.clamped();
        let c = l.dogfight.craft.unwrap();
        assert_eq!((c.class, c.tilt, c.build), (DRONE_SPECS.len() - 1, CAM_TILTS.len() - 1, DroneBuild { led_col: 70, ..Default::default() }.clamped()));
        assert_eq!((l.arms(), l.kamikaze), ([0, 0], Slot::default()));
        // what is written is read again
        let l = Loadouts { gun: 3, tracer: 2, ..l };
        assert_eq!(serde_json::from_str::<Loadouts>(&serde_json::to_string(&l).unwrap()).unwrap(), l);
    }

    #[test]
    fn each_mode_has_its_aircraft_and_the_garage_keeps_its_own() {
        let mut l = Loadouts::default();
        let mut h = Hangar::new();
        let (mut class, mut build, mut tilt) = (6, DroneBuild { led_col: 3, ..Default::default() }, 1);
        let garage = (6, build, 1);
        macro_rules! show {
            ($to:expr) => {
                h.show($to, &mut l, (&mut class, &mut build, &mut tilt))
            };
        }
        // on the page of Dogfight: a copy at first, then another one
        assert!(!show!(l.shown(DOGFIGHT, None)));
        assert_eq!(l.shown(DOGFIGHT, None), 0);
        l.dogfight = Slot { own: true, craft: Some(h.garage(class, build, tilt)) };
        assert!(!show!(l.shown(DOGFIGHT, None)));
        assert_eq!((class, build, tilt), garage);
        (class, tilt, build.accent_col) = (9, 3, 2);
        assert_eq!(h.garage(class, build, tilt).parts(), garage, "options.json gets the garage's");
        assert!(show!(0), "to be saved");
        assert_eq!((class, build, tilt), garage);
        assert!(!show!(l.flown(Some(2))) && class == 6, "nothing for Kamikaze yet");
        // joining and leaving
        assert!(!show!(l.flown(Some(3))));
        assert_eq!((class, tilt, build.accent_col), (9, 3, 2));
        // the garage page shows the garage's in between
        assert!(!show!(l.shown(pages::GARAGE, Some(3))));
        assert_eq!((class, build, tilt), garage);
        class = 5;
        show!(l.flown(Some(3)));
        assert_eq!(class, 9);
        show!(l.flown(None));
        assert_eq!((class, build, tilt), (5, garage.1, garage.2));
        // switched off it is flown no more, but kept
        l.dogfight.own = false;
        assert_eq!((l.flown(Some(3)), l.dogfight.craft.unwrap().class), (0, 9));
    }

    #[test]
    fn rows_and_what_they_change() {
        let mut p = profile();
        let garage = || -> Vec<pages::Line> { (0..11).map(|i| pages::Line::go(i.to_string())).collect() };
        let g = Hangar::new().garage;
        assert_eq!((p.loadouts.lines(DOGFIGHT, garage()).len(), p.loadouts.lines(KAMIKAZE, garage()).len()), (3, 1));
        let l = &mut p.loadouts;
        (l.dogfight, l.kamikaze) = (Slot { own: true, craft: Some(g) }, Slot { own: true, craft: Some(g) });
        for (sub, first) in [(DOGFIGHT, 3), (KAMIKAZE, 1)] {
            let rows = p.loadouts.lines(sub, garage());
            assert_eq!((rows.len(), &rows[first..]), (first + 11, &garage()[..]));
            assert!(rows[..first].iter().all(|r| r.help.ends_with('.')));
            assert_eq!(turn(&mut p, sub, first + 4, 1, g), Some(4));
        }
        assert_eq!(turn(&mut p, MENU, 0, 1, g), None);
        assert_eq!(tracer_color(0, true), OWN);
        assert_eq!((tracer_color(0, false), tracer_color(250, false)), (THEIRS, THEIRS));
        assert_eq!(tracer_color(2, true), tracer_color(2, false));
    }

    #[test]
    fn the_panel_fits_beside_the_rows() {
        for (sw, sh) in [(1180.0, 720.0), (1920.0, 1080.0), (1180.0, 885.0)] {
            let l = pages::lay(sw, sh);
            let p = panel_in(l.split(true).1);
            assert!(p.all.right() <= sw && p.all.bottom() <= l.body.bottom(), "{:?} in {:?}", p.all, l.body);
            // below the picture: three lines of numbers and the four of a gun
            assert!(p.all.bottom() - p.picture().bottom() >= 24.0 + 3.0 * 18.0 + 6.0 - 18.0 + 52.0 + 6.0, "{:?}", p.picture());
            assert!((0..3).all(|i| p.button(i).right() < p.all.right()) && p.button(0).x > p.all.x + 14.0 + pages::width("3D DRONE PREVIEW", 18.0));
            assert!(p.button(0).bottom() < p.button(1).y && p.button(1).bottom() < p.button(2).y);
        }
    }
}
