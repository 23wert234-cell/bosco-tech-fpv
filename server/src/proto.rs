//! Wire format shared by the server and the game (src/net.rs includes this
//! file), described in docs/PROTOCOL.md. Little endian, first byte = type.
//! Decoding never panics: anything malformed is None.
#![allow(dead_code)]

pub const VERSION: u16 = 2;
/// first bytes of a native TCP connection
pub const TCP_MAGIC: [u8; 4] = *b"BTN2";
/// longest message to the server / to a client
pub const MAX_C2S: usize = 256;
pub const MAX_S2C: usize = 8192;
pub const MAX_NAME: usize = 16;
pub const MAX_CHAT: usize = 80;
/// How a blast is drawn: type and size, as the pilot chose them. The server
/// only passes them on; a game shows what it doesn't know as this one.
pub type Look = [u8; 2];
pub const LOOK_PLAIN: Look = [0, 1];
/// BLAST of an old client that doesn't tell: each game decides by distance
pub const MASK_UNKNOWN: u32 = 1 << 31;
/// ... in the 16 bits that older games read and write
const MASK_UNKNOWN_16: u16 = 1 << 15;
/// vehicles and target bots in Kamikaze, one bit each in a blast's mask
pub const TARGETS: u16 = 30;

/// `State::flags`
pub const F_ARMED: u8 = 1;
pub const F_CRASHED: u8 = 2;
pub const F_FINISHED: u8 = 4;
pub const F_ON_PAD: u8 = 8;
pub const F_DAMAGED: u8 = 16;
/// can't be caught by a blast (just respawned, or next to the start pad)
pub const F_SAFE: u8 = 32;
pub const F_MENU: u8 = 64;

/// DOGFIGHT: metres a shot of the first gun reaches
pub const GUN_RANGE: f32 = GUNS[0].range;
/// flags in `Vitals`
pub const V_SAFE: u8 = 1;
pub const V_DOWN: u8 = 2;

/// The guns of a Dogfight. The game shoots with these numbers, the server
/// judges by them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gun {
    pub name: &'static str,
    /// health a hit takes near by, and at the end of the range
    pub damage: (f32, f32),
    /// full damage up to here, m
    pub full: f32,
    pub range: f32,
    /// seconds between two shots
    pub dt: f32,
    /// heat of a shot; at 1 the guns lock
    pub heat: f32,
    /// radians off the aim: cold, and what heat adds
    pub spread: (f32, f32),
    /// what leaves the barrel at once, each with this damage
    pub pellets: u8,
}

pub const GUNS: [Gun; 5] = [
    Gun { name: "BALANCED", damage: (10.0, 5.0), full: 100.0, range: 250.0, dt: 0.1, heat: 0.045, spread: (0.002, 0.012), pellets: 1 },
    Gun { name: "RAPID", damage: (7.0, 2.0), full: 60.0, range: 160.0, dt: 0.06, heat: 0.034, spread: (0.006, 0.018), pellets: 1 },
    Gun { name: "HEAVY", damage: (34.0, 15.0), full: 120.0, range: 200.0, dt: 0.45, heat: 0.18, spread: (0.002, 0.012), pellets: 1 },
    Gun { name: "SCATTER", damage: (5.0, 1.0), full: 25.0, range: 90.0, dt: 0.5, heat: 0.2, spread: (0.028, 0.01), pellets: 8 },
    Gun { name: "LONG RANGE", damage: (20.0, 14.0), full: 300.0, range: 400.0, dt: 0.3, heat: 0.085, spread: (0.0006, 0.006), pellets: 1 },
];

/// Heat the guns lose in a second, after a pause of `COOL_WAIT`.
pub const COOL: f32 = 0.3;
pub const COOL_WAIT: f32 = 0.25;

/// What nobody knows is the first one.
pub fn gun(i: u8) -> &'static Gun {
    GUNS.get(i as usize).unwrap_or(&GUNS[0])
}

impl Gun {
    /// Health one hit (of one pellet) takes.
    pub fn damage(&self, dist: f32) -> u8 {
        let u = ((dist - self.full) / (self.range - self.full)).clamp(0.0, 1.0);
        (self.damage.0 + (self.damage.1 - self.damage.0) * u).round() as u8
    }

    /// Shots a second and at once that the server takes: a little more than
    /// the gun can do, for a line that delivers them unevenly.
    pub fn rate_limit(&self) -> (f32, f32) {
        (1.05 / self.dt, 1.0 + 0.4 / self.dt)
    }

    /// The same for the heat: what it allows in the long run.
    pub fn heat_limit(&self) -> (f32, f32) {
        (1.25 / (self.dt.min(COOL_WAIT) + self.heat / COOL), 1.26 / self.heat)
    }
}

/// what a client can do, told in HELLO: fly the server's bots in Dogfight
pub const CAN_HOST: u8 = 1;
/// ... and draw the vehicles of Kamikaze where the server says they flee to
pub const SEES_FLIGHTS: u8 = 2;
/// levels of a bot, and for the settings a mixture of them
pub const LEVELS: [&str; 5] = ["EASY", "MEDIUM", "HARD", "ACE", "MIXED"];
pub const MIXED: u8 = 4;

/// reject codes
pub const R_VERSION: u8 = 1;
pub const R_FULL: u8 = 2;
pub const R_BAD: u8 = 3;
pub const R_FLOOD: u8 = 4;
pub const R_REPLACED: u8 = 5;

/// race phases
pub const P_WAIT: u8 = 0;
pub const P_COUNTDOWN: u8 = 1;
pub const P_RUNNING: u8 = 2;
pub const P_RESULTS: u8 = 3;

/// The room of the MINI GAMES: one of them at a time, for as long as its
/// pilots like it. What they are is in room/mini/.
pub const MINI: u8 = 4;
/// Two sides and a line between them, see room/front/.
pub const FRONT: u8 = 5;
/// modes there are, 0..
pub const MODES: u8 = 6;
/// `S2C::Event`: a ribbon was cut (`who` cut `whom`), a goal (`who` shot it,
/// `whom` passed), a goat is home (`n`: whose)
pub const E_CUT: u8 = 0;
pub const E_GOAL: u8 = 1;
pub const E_GOAT: u8 = 2;
/// ... and in a FRONT: thing `whom` of kind `n` was destroyed by `who`, got
/// where it was going (`who`: its side), or was marked
pub const E_BROKEN: u8 = 3;
pub const E_ARRIVED: u8 = 4;
pub const E_MARKED: u8 = 5;

/// `S2C::Blasted`: it counted; or it only made a hole: the round was over, the
/// pilot can't have been there, or the server thought it was somewhere else
pub const B_COUNTED: u8 = 0;
pub const B_ROUND_OVER: u8 = 1;
pub const B_NOT_COUNTED: u8 = 2;
pub const B_NOT_THERE: u8 = 3;
/// FRONT: a net or a cage held it, and is open now
pub const B_HELD: u8 = 4;

/// class, the nine DroneBuild indices in struct order, camera tilt index
pub type Craft = [u8; 11];
/// index in GUNS, colour of the tracers (only a matter of looks)
pub type Arms = [u8; 2];

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct State {
    /// server clock, ms
    pub t: u32,
    /// the map this pose is on
    pub epoch: u8,
    pub flags: u8,
    /// goes up on every teleport (respawn, restart): don't blend across it
    pub jump: u8,
    /// gates passed
    pub gate: u8,
    pub pos: [f32; 3],
    /// unit quaternion x y z w
    pub rot: [f32; 4],
    pub vel: [f32; 3],
    /// 0..1 of full speed
    pub rpm: f32,
    /// roll, pitch, yaw stick, -1..1 (control surfaces)
    pub ctl: [f32; 3],
}
pub const STATE_LEN: usize = 38;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Standing {
    pub id: u16,
    /// gates passed; Kamikaze: points; Dogfight: kills
    pub n: u16,
    /// 1 finished
    pub flags: u8,
    /// ms since the start at the last gate; Dogfight: times shot down or crashed
    pub time: u32,
}

/// One shot of the guns, and whom it hit on the shooter's screen (0 nobody).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub t: u32,
    pub from: [f32; 3],
    /// where it ended; on a hit the point next to the victim
    pub to: [f32; 3],
    pub victim: u16,
    /// server clock of the victim's pose that was on the screen
    pub seen: u32,
    /// how many pellets hit, 1 from games that don't know it
    pub pellets: u8,
}

/// An aircraft against the ball, as its game saw it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    /// counts up; the server tells which ones are in its picture of the ball
    pub n: u8,
    pub t: u32,
    /// of the aircraft
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    /// where the ball was
    pub ball: [f32; 3],
}

/// The ball at a moment, and what has happened to it by then.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct BallMsg {
    pub t: u32,
    /// goes up when it is put back in the middle
    pub serve: u8,
    /// 1: just after a goal
    pub pause: u8,
    pub goals: [u32; 2],
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub spin: [f32; 3],
    /// last touch of each pilot who hit it lately
    pub acks: Vec<(u16, u8)>,
}

/// A pilot in a mini game.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tally {
    pub id: u16,
    /// team, or number of the pen
    pub side: u8,
    pub score: u32,
    pub best: u32,
    /// Ribbon: its length in dm; filming: points of this take
    pub value: u16,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GoatMsg {
    /// cm from the middle
    pub x: i16,
    pub z: i16,
    /// 256 to the full turn
    pub yaw: u8,
    /// 0 grazing, 1 running, 2 home
    pub state: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub enum C2S {
    Nop,
    /// `caps`: CAN_HOST; `arms`: the guns it wants. 0 from games that don't know it
    Hello { version: u16, mode: u8, key: u64, name: String, craft: Craft, caps: u8, arms: Arms },
    State(State),
    Profile { name: String, craft: Craft, arms: Arms },
    Vote(u8),
    /// gates passed, gates of the course, server clock at the crossing, penalty ms
    Gate { round: u8, n: u8, total: u8, t: u32, penalty: u32 },
    Blast { pos: [f32; 3], mask: u32, look: Look },
    Chat(String),
    Ping { t: u32, rtt: u16 },
    Fire(Shot),
    Touch(Touch),
    /// flew through a ribbon: when, whose, the clock of the pose it hung
    /// behind, and where
    Cut { t: u32, victim: u16, seen: u32, at: [f32; 3] },
    /// FRONT: at the starting place, and wants this drone
    Launch(u8),
    /// STATE, FIRE, TOUCH or CUT of a bot this client flies for the server
    Bot(u16, Box<C2S>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum S2C {
    Welcome { version: u16, id: u16, mode: u8, now: u32 },
    Reject { code: u8, why: String },
    /// `arms`: the guns it has now; None from servers that only know the first
    Player { id: u16, name: String, craft: Craft, arms: Option<Arms> },
    Left(u16),
    States { now: u32, list: Vec<(u16, State)> },
    Map { epoch: u8, since: u32, current: String, candidates: [String; 3], votes: [u8; 3], online: u8, needed: u8 },
    Race { round: u8, phase: u8, at: u32 },
    Standings { round: u8, list: Vec<Standing> },
    /// `old`: from before this client joined
    Blast { id: u16, old: bool, pos: [f32; 3], mask: u32, look: Look },
    Hit { victim: u16, by: u16 },
    Chat { id: u16, text: String },
    Pong { t: u32, now: u32 },
    Pings(Vec<(u16, u16)>),
    /// who, from, to
    Shots(Vec<(u16, [f32; 3], [f32; 3])>),
    /// `hp` is what is left, `from` where the shot came from
    Hurt { victim: u16, by: u16, hp: u8, from: [f32; 3] },
    /// `by` 0: nobody's kill; `shot`: not a crash
    Kill { victim: u16, by: u16, shot: bool },
    /// id, health, flags of everybody
    Vitals(Vec<(u16, u8, u8)>),
    Rules { kills: u16, time: u32 },
    /// which players are bots, with their levels, and who flies them (0 nobody)
    Bots { host: u16, list: Vec<(u16, u8)> },
    /// the mini game that is on, and the votes for each
    Game { game: u8, votes: Vec<u8> },
    /// best first
    Scores(Vec<Tally>),
    Ball(BallMsg),
    Goats { t: u32, list: Vec<GoatMsg> },
    Event { what: u8, who: u16, whom: u16, at: [f32; 3], n: u16 },
    /// Kamikaze: the targets that are gone just now, and since how many ms
    Targets(Vec<(u8, u16)>),
    /// what the own blast did, see `B_COUNTED`
    Blasted { mask: u32, pilots: u8, why: u8 },
    /// the targets that are off their rounds: metres ahead (dm), how fast that
    /// grows (cm/s), aside (dm), turned round (255: all the way)
    Flights { t: u32, list: Vec<(u8, (i16, i16, i8, u8))> },
    Layout(Layout),
    /// FRONT, to one side: number, bits (`T_ALIVE`), dm along its way, dm/s, and
    /// whom a gun aims at
    Things { t: u32, list: Vec<(u8, u8, u16, i8, u16)> },
    /// the line in dm from the middle, > 0 is good for BLUE; drones in supply,
    /// metres each has pushed, and who won: 1 BLUE, 2 ORANGE, 3 nobody
    Front { line: i16, supply: [u8; 2], pushed: [u16; 2], won: u8 },
    /// `id` has this drone now, or (only to itself) why not yet
    Go { id: u16, kind: u8, why: u8 },
    /// link and jamming in %, m of fibre left, corners it hangs on, health
    Link { link: u8, jam: u8, fibre: u16, corners: u8, hp: u8 },
    /// the end of a drone: by whom (0: nobody) and how
    Down { id: u16, by: u16, why: u8 },
}

/// dm from the middle of the field
pub type Spot2 = [i16; 2];

/// The field of a FRONT.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Layout {
    pub epoch: u8,
    pub mid: [f32; 2],
    /// looks from BLUE's end to ORANGE's
    pub yaw: f32,
    /// kind, side, place, yaw * 10000
    pub things: Vec<(u8, u8, Spot2, u16)>,
    /// points, and where nets hang over it, dm along it
    pub ways: Vec<(Vec<Spot2>, Vec<u16>)>,
    pub starts: [Vec<Spot2>; 2],
}

/// Visible text only: no control or invisible formatting characters, single
/// spaces, at most `max` characters.
pub fn clean_text(s: &str, max: usize) -> String {
    let mut out = String::new();
    let mut n = 0;
    for c in s.chars() {
        let c = if c.is_whitespace() { ' ' } else { c };
        // Latin letters and punctuation: what the game's font can show
        let ok = matches!(c, ' '..='~' | '\u{a1}'..='\u{ac}' | '\u{ae}'..='\u{17f}');
        if !ok || (c == ' ' && (out.is_empty() || out.ends_with(' '))) {
            continue;
        }
        if n == max {
            break;
        }
        out.push(c);
        n += 1;
    }
    out.truncate(out.trim_end().len());
    out
}

struct W(Vec<u8>);
impl W {
    fn u8(&mut self, v: u8) -> &mut Self {
        self.0.push(v);
        self
    }
    fn u16(&mut self, v: u16) -> &mut Self {
        self.0.extend(v.to_le_bytes());
        self
    }
    fn u32(&mut self, v: u32) -> &mut Self {
        self.0.extend(v.to_le_bytes());
        self
    }
    fn raw(&mut self, v: &[u8]) -> &mut Self {
        self.0.extend(v);
        self
    }
    /// Bits 0 to 14 (or "unknown") as older games know them, then all of them.
    fn mask(&mut self, m: u32) -> &mut Self {
        self.u16(if m == MASK_UNKNOWN { MASK_UNKNOWN_16 } else { m as u16 & !MASK_UNKNOWN_16 }).u32(m)
    }
    fn vec3(&mut self, v: &[f32; 3]) -> &mut Self {
        for x in v {
            self.0.extend(x.to_le_bytes());
        }
        self
    }
    /// byte length + UTF-8
    fn text(&mut self, s: &str) -> &mut Self {
        let mut n = s.len().min(255);
        while !s.is_char_boundary(n) {
            n -= 1;
        }
        self.u8(n as u8).raw(&s.as_bytes()[..n])
    }
    fn spots(&mut self, l: &[Spot2]) -> &mut Self {
        self.u8(l.len().min(255) as u8);
        for p in l.iter().take(255) {
            self.u16(p[0] as u16).u16(p[1] as u16);
        }
        self
    }
    fn state(&mut self, s: &State) -> &mut Self {
        self.u32(s.t).u8(s.epoch).u8(s.flags).u8(s.jump).u8(s.gate).vec3(&s.pos);
        for q in s.rot {
            self.u16((q.clamp(-1.0, 1.0) * 32767.0).round() as i16 as u16);
        }
        for v in s.vel {
            self.u16((v * 100.0).round().clamp(-32767.0, 32767.0) as i16 as u16);
        }
        self.u8((s.rpm.clamp(0.0, 1.0) * 255.0).round() as u8);
        for c in s.ctl {
            self.u8((c.clamp(-1.0, 1.0) * 127.0).round() as i8 as u8);
        }
        self
    }
}

struct R<'a>(&'a [u8]);
impl<'a> R<'a> {
    fn raw(&mut self, n: usize) -> Option<&'a [u8]> {
        if n > self.0.len() {
            return None;
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Some(a)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.raw(1)?[0])
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.raw(2)?.try_into().ok()?))
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.raw(4)?.try_into().ok()?))
    }
    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.raw(8)?.try_into().ok()?))
    }
    fn craft(&mut self) -> Option<Craft> {
        self.raw(11)?.try_into().ok()
    }
    /// older games and servers end before it
    fn arms(&mut self) -> Option<Arms> {
        self.raw(2)?.try_into().ok()
    }
    /// games from before the explosion types end before it
    fn look(&mut self) -> Look {
        self.raw(2).and_then(|b| b.try_into().ok()).unwrap_or(LOOK_PLAIN)
    }
    fn mask(&mut self) -> Option<u32> {
        let old = self.u16()?;
        // older games end here
        Some(self.u32().unwrap_or(if old == MASK_UNKNOWN_16 { MASK_UNKNOWN } else { old as u32 }))
    }
    /// finite and within 50 km
    fn vec3(&mut self) -> Option<[f32; 3]> {
        let mut v = [0.0; 3];
        for x in &mut v {
            *x = f32::from_bits(self.u32()?);
            if !(x.abs() < 50_000.0) {
                return None;
            }
        }
        Some(v)
    }
    fn text(&mut self) -> Option<String> {
        let n = self.u8()? as usize;
        Some(std::str::from_utf8(self.raw(n)?).ok()?.to_string())
    }
    fn spots(&mut self) -> Option<Vec<Spot2>> {
        let n = self.u8()?;
        (0..n).map(|_| Some([self.u16()? as i16, self.u16()? as i16])).collect()
    }
    fn state(&mut self) -> Option<State> {
        let mut s = State { t: self.u32()?, epoch: self.u8()?, flags: self.u8()?, jump: self.u8()?, gate: self.u8()?, ..Default::default() };
        s.pos = self.vec3()?;
        for q in &mut s.rot {
            *q = self.u16()? as i16 as f32 / 32767.0;
        }
        let n = s.rot.iter().map(|q| q * q).sum::<f32>().sqrt();
        if n < 0.5 {
            return None;
        }
        s.rot = s.rot.map(|q| q / n);
        for v in &mut s.vel {
            *v = self.u16()? as i16 as f32 / 100.0;
        }
        s.rpm = self.u8()? as f32 / 255.0;
        for c in &mut s.ctl {
            *c = (self.u8()? as i8 as f32 / 127.0).max(-1.0);
        }
        Some(s)
    }
}

impl C2S {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = W(Vec::with_capacity(48));
        match self {
            C2S::Nop => w.u8(0),
            C2S::Hello { version, mode, key, name, craft, caps, arms } => {
                w.u8(1).u16(*version).u8(*mode).raw(&key.to_le_bytes()).text(name).raw(craft).u8(*caps).raw(arms)
            }
            C2S::State(s) => w.u8(2).state(s),
            C2S::Profile { name, craft, arms } => w.u8(3).text(name).raw(craft).raw(arms),
            C2S::Vote(c) => w.u8(4).u8(*c),
            C2S::Gate { round, n, total, t, penalty } => w.u8(5).u8(*round).u8(*n).u8(*total).u32(*t).u32(*penalty),
            C2S::Blast { pos, mask, look } => w.u8(6).vec3(pos).mask(*mask).raw(look),
            C2S::Chat(t) => w.u8(7).text(t),
            C2S::Ping { t, rtt } => w.u8(8).u32(*t).u16(*rtt),
            C2S::Fire(s) => w.u8(9).u32(s.t).vec3(&s.from).vec3(&s.to).u16(s.victim).u32(s.seen).u8(s.pellets),
            C2S::Touch(t) => w.u8(11).u8(t.n).u32(t.t).vec3(&t.pos).vec3(&t.vel).vec3(&t.ball),
            C2S::Cut { t, victim, seen, at } => w.u8(12).u32(*t).u16(*victim).u32(*seen).vec3(at),
            C2S::Launch(kind) => w.u8(13).u8(*kind),
            C2S::Bot(id, m) => w.u8(10).u16(*id).raw(&m.encode()),
        };
        w.0
    }

    /// Bytes after the known fields are ignored, so a later version can add some.
    pub fn decode(b: &[u8]) -> Option<C2S> {
        let mut r = R(b);
        Some(match r.u8()? {
            0 => C2S::Nop,
            1 => {
                let version = r.u16()?;
                if version != VERSION {
                    // the rest may look different: enough to answer properly
                    return Some(C2S::Hello { version, mode: 0, key: 0, name: String::new(), craft: [0; 11], caps: 0, arms: [0; 2] });
                }
                C2S::Hello { version, mode: r.u8()?, key: r.u64()?, name: r.text()?, craft: r.craft()?, caps: r.u8().unwrap_or(0), arms: r.arms().unwrap_or_default() }
            }
            2 => C2S::State(r.state()?),
            3 => C2S::Profile { name: r.text()?, craft: r.craft()?, arms: r.arms().unwrap_or_default() },
            4 => C2S::Vote(r.u8()?),
            5 => C2S::Gate { round: r.u8()?, n: r.u8()?, total: r.u8()?, t: r.u32()?, penalty: r.u32()? },
            6 => C2S::Blast { pos: r.vec3()?, mask: r.mask()?, look: r.look() },
            7 => C2S::Chat(r.text()?),
            8 => C2S::Ping { t: r.u32()?, rtt: r.u16()? },
            9 => C2S::Fire(Shot { t: r.u32()?, from: r.vec3()?, to: r.vec3()?, victim: r.u16()?, seen: r.u32()?, pellets: r.u8().unwrap_or(1) }),
            10 => {
                let id = r.u16()?;
                // nothing else, and no bot of a bot
                if !matches!(r.0.first(), Some(2 | 9 | 11 | 12)) {
                    return None;
                }
                C2S::Bot(id, Box::new(C2S::decode(r.0)?))
            }
            11 => C2S::Touch(Touch { n: r.u8()?, t: r.u32()?, pos: r.vec3()?, vel: r.vec3()?, ball: r.vec3()? }),
            12 => C2S::Cut { t: r.u32()?, victim: r.u16()?, seen: r.u32()?, at: r.vec3()? },
            13 => C2S::Launch(r.u8()?),
            _ => return None,
        })
    }
}

impl S2C {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = W(Vec::with_capacity(48));
        match self {
            S2C::Welcome { version, id, mode, now } => {
                w.u8(0x81).u16(*version).u16(*id).u8(*mode).u32(*now);
            }
            S2C::Reject { code, why } => {
                w.u8(0x82).u8(*code).text(why);
            }
            S2C::Player { id, name, craft, arms } => {
                w.u8(0x83).u16(*id).text(name).raw(craft).raw(arms.as_ref().map_or(&[], |a| a));
            }
            S2C::Left(id) => {
                w.u8(0x84).u16(*id);
            }
            S2C::States { now, list } => {
                w.u8(0x85).u32(*now).u8(list.len() as u8);
                for (id, s) in list.iter().take(255) {
                    w.u16(*id).state(s);
                }
            }
            S2C::Map { epoch, since, current, candidates, votes, online, needed } => {
                w.u8(0x86).u8(*epoch).u32(*since).text(current);
                for c in candidates {
                    w.text(c);
                }
                w.raw(votes).u8(*online).u8(*needed);
            }
            S2C::Race { round, phase, at } => {
                w.u8(0x87).u8(*round).u8(*phase).u32(*at);
            }
            S2C::Standings { round, list } => {
                w.u8(0x88).u8(*round).u8(list.len() as u8);
                for s in list.iter().take(255) {
                    w.u16(s.id).u16(s.n).u8(s.flags).u32(s.time);
                }
            }
            S2C::Blast { id, old, pos, mask, look } => {
                w.u8(0x89).u16(*id).u8(*old as u8).vec3(pos).mask(*mask).raw(look);
            }
            S2C::Hit { victim, by } => {
                w.u8(0x8a).u16(*victim).u16(*by);
            }
            S2C::Chat { id, text } => {
                w.u8(0x8b).u16(*id).text(text);
            }
            S2C::Pong { t, now } => {
                w.u8(0x8c).u32(*t).u32(*now);
            }
            S2C::Pings(list) => {
                w.u8(0x8d).u8(list.len() as u8);
                for (id, ms) in list.iter().take(255) {
                    w.u16(*id).u16(*ms);
                }
            }
            S2C::Shots(list) => {
                w.u8(0x8e).u8(list.len() as u8);
                for (id, a, b) in list.iter().take(255) {
                    w.u16(*id).vec3(a).vec3(b);
                }
            }
            S2C::Hurt { victim, by, hp, from } => {
                w.u8(0x8f).u16(*victim).u16(*by).u8(*hp).vec3(from);
            }
            S2C::Kill { victim, by, shot } => {
                w.u8(0x90).u16(*victim).u16(*by).u8(*shot as u8);
            }
            S2C::Vitals(list) => {
                w.u8(0x91).u8(list.len() as u8);
                for (id, hp, flags) in list.iter().take(255) {
                    w.u16(*id).u8(*hp).u8(*flags);
                }
            }
            S2C::Rules { kills, time } => {
                w.u8(0x92).u16(*kills).u32(*time);
            }
            S2C::Bots { host, list } => {
                w.u8(0x93).u16(*host).u8(list.len() as u8);
                for (id, level) in list.iter().take(255) {
                    w.u16(*id).u8(*level);
                }
            }
            S2C::Game { game, votes } => {
                w.u8(0x94).u8(*game).u8(votes.len() as u8).raw(votes);
            }
            S2C::Scores(list) => {
                w.u8(0x95).u8(list.len() as u8);
                for t in list.iter().take(255) {
                    w.u16(t.id).u8(t.side).u32(t.score).u32(t.best).u16(t.value);
                }
            }
            S2C::Ball(b) => {
                w.u8(0x96).u32(b.t).u8(b.serve).u8(b.pause).u32(b.goals[0]).u32(b.goals[1]);
                w.vec3(&b.pos).vec3(&b.vel).vec3(&b.spin).u8(b.acks.len() as u8);
                for (id, n) in b.acks.iter().take(255) {
                    w.u16(*id).u8(*n);
                }
            }
            S2C::Goats { t, list } => {
                w.u8(0x97).u32(*t).u8(list.len() as u8);
                for g in list.iter().take(255) {
                    w.u16(g.x as u16).u16(g.z as u16).u8(g.yaw).u8(g.state);
                }
            }
            S2C::Event { what, who, whom, at, n } => {
                w.u8(0x98).u8(*what).u16(*who).u16(*whom).vec3(at).u16(*n);
            }
            S2C::Targets(list) => {
                w.u8(0x99).u8(list.len() as u8);
                for (i, ms) in list.iter().take(255) {
                    w.u8(*i).u16(*ms);
                }
            }
            S2C::Blasted { mask, pilots, why } => {
                w.u8(0x9a).u32(*mask).u8(*pilots).u8(*why);
            }
            S2C::Flights { t, list } => {
                w.u8(0x9b).u32(*t).u8(list.len() as u8);
                for (i, (ahead, boost, side, turn)) in list.iter().take(255) {
                    w.u8(*i).u16(*ahead as u16).u16(*boost as u16).u8(*side as u8).u8(*turn);
                }
            }
            S2C::Layout(l) => {
                w.u8(0x9c).u8(l.epoch).u32(l.mid[0].to_bits()).u32(l.mid[1].to_bits()).u32(l.yaw.to_bits()).u8(l.things.len() as u8);
                for (kind, side, at, yaw) in l.things.iter().take(255) {
                    w.u8(*kind).u8(*side).u16(at[0] as u16).u16(at[1] as u16).u16(*yaw);
                }
                w.u8(l.ways.len() as u8);
                for (pts, nets) in l.ways.iter().take(255) {
                    w.spots(pts).u8(nets.len() as u8);
                    nets.iter().take(255).for_each(|n| _ = w.u16(*n));
                }
                w.spots(&l.starts[0]).spots(&l.starts[1]);
            }
            S2C::Things { t, list } => {
                w.u8(0x9d).u32(*t).u8(list.len() as u8);
                for (i, bits, s, v, aim) in list.iter().take(255) {
                    w.u8(*i).u8(*bits).u16(*s).u8(*v as u8).u16(*aim);
                }
            }
            S2C::Front { line, supply, pushed, won } => {
                w.u8(0x9e).u16(*line as u16).raw(supply).u16(pushed[0]).u16(pushed[1]).u8(*won);
            }
            S2C::Go { id, kind, why } => {
                w.u8(0x9f).u16(*id).u8(*kind).u8(*why);
            }
            S2C::Link { link, jam, fibre, corners, hp } => {
                w.u8(0xa0).u8(*link).u8(*jam).u16(*fibre).u8(*corners).u8(*hp);
            }
            S2C::Down { id, by, why } => {
                w.u8(0xa1).u16(*id).u16(*by).u8(*why);
            }
        }
        w.0
    }

    pub fn decode(b: &[u8]) -> Option<S2C> {
        let mut r = R(b);
        Some(match r.u8()? {
            0x81 => S2C::Welcome { version: r.u16()?, id: r.u16()?, mode: r.u8()?, now: r.u32()? },
            0x82 => S2C::Reject { code: r.u8()?, why: r.text()? },
            0x83 => S2C::Player { id: r.u16()?, name: r.text()?, craft: r.craft()?, arms: r.arms() },
            0x84 => S2C::Left(r.u16()?),
            0x85 => {
                let now = r.u32()?;
                let n = r.u8()?;
                S2C::States { now, list: (0..n).map(|_| Some((r.u16()?, r.state()?))).collect::<Option<_>>()? }
            }
            0x86 => S2C::Map {
                epoch: r.u8()?,
                since: r.u32()?,
                current: r.text()?,
                candidates: [r.text()?, r.text()?, r.text()?],
                votes: [r.u8()?, r.u8()?, r.u8()?],
                online: r.u8()?,
                needed: r.u8()?,
            },
            0x87 => S2C::Race { round: r.u8()?, phase: r.u8()?, at: r.u32()? },
            0x88 => {
                let round = r.u8()?;
                let n = r.u8()?;
                let one = |r: &mut R| Some(Standing { id: r.u16()?, n: r.u16()?, flags: r.u8()?, time: r.u32()? });
                S2C::Standings { round, list: (0..n).map(|_| one(&mut r)).collect::<Option<_>>()? }
            }
            0x89 => S2C::Blast { id: r.u16()?, old: r.u8()? != 0, pos: r.vec3()?, mask: r.mask()?, look: r.look() },
            0x8a => S2C::Hit { victim: r.u16()?, by: r.u16()? },
            0x8b => S2C::Chat { id: r.u16()?, text: r.text()? },
            0x8c => S2C::Pong { t: r.u32()?, now: r.u32()? },
            0x8d => {
                let n = r.u8()?;
                S2C::Pings((0..n).map(|_| Some((r.u16()?, r.u16()?))).collect::<Option<_>>()?)
            }
            0x8e => {
                let n = r.u8()?;
                S2C::Shots((0..n).map(|_| Some((r.u16()?, r.vec3()?, r.vec3()?))).collect::<Option<_>>()?)
            }
            0x8f => S2C::Hurt { victim: r.u16()?, by: r.u16()?, hp: r.u8()?, from: r.vec3()? },
            0x90 => S2C::Kill { victim: r.u16()?, by: r.u16()?, shot: r.u8()? != 0 },
            0x91 => {
                let n = r.u8()?;
                S2C::Vitals((0..n).map(|_| Some((r.u16()?, r.u8()?, r.u8()?))).collect::<Option<_>>()?)
            }
            0x92 => S2C::Rules { kills: r.u16()?, time: r.u32()? },
            0x93 => {
                let host = r.u16()?;
                let n = r.u8()?;
                S2C::Bots { host, list: (0..n).map(|_| Some((r.u16()?, r.u8()?))).collect::<Option<_>>()? }
            }
            0x94 => {
                let (game, n) = (r.u8()?, r.u8()?);
                S2C::Game { game, votes: r.raw(n as usize)?.to_vec() }
            }
            0x95 => {
                let n = r.u8()?;
                let one = |r: &mut R| Some(Tally { id: r.u16()?, side: r.u8()?, score: r.u32()?, best: r.u32()?, value: r.u16()? });
                S2C::Scores((0..n).map(|_| one(&mut r)).collect::<Option<_>>()?)
            }
            0x96 => {
                let mut b = BallMsg { t: r.u32()?, serve: r.u8()?, pause: r.u8()?, goals: [r.u32()?, r.u32()?], ..Default::default() };
                (b.pos, b.vel, b.spin) = (r.vec3()?, r.vec3()?, r.vec3()?);
                let n = r.u8()?;
                b.acks = (0..n).map(|_| Some((r.u16()?, r.u8()?))).collect::<Option<_>>()?;
                S2C::Ball(b)
            }
            0x97 => {
                let (t, n) = (r.u32()?, r.u8()?);
                let one = |r: &mut R| Some(GoatMsg { x: r.u16()? as i16, z: r.u16()? as i16, yaw: r.u8()?, state: r.u8()? });
                S2C::Goats { t, list: (0..n).map(|_| one(&mut r)).collect::<Option<_>>()? }
            }
            0x98 => S2C::Event { what: r.u8()?, who: r.u16()?, whom: r.u16()?, at: r.vec3()?, n: r.u16()? },
            0x99 => {
                let n = r.u8()?;
                S2C::Targets((0..n).map(|_| Some((r.u8()?, r.u16()?))).collect::<Option<_>>()?)
            }
            0x9a => S2C::Blasted { mask: r.u32()?, pilots: r.u8()?, why: r.u8()? },
            0x9b => {
                let (t, n) = (r.u32()?, r.u8()?);
                let one = |r: &mut R| Some((r.u8()?, (r.u16()? as i16, r.u16()? as i16, r.u8()? as i8, r.u8()?)));
                S2C::Flights { t, list: (0..n).map(|_| one(&mut r)).collect::<Option<_>>()? }
            }
            0x9c => {
                let mut l = Layout { epoch: r.u8()?, ..Default::default() };
                let v = [r.u32()?, r.u32()?, r.u32()?].map(f32::from_bits);
                if v.iter().any(|v| !(v.abs() < 50_000.0)) {
                    return None;
                }
                (l.mid, l.yaw) = ([v[0], v[1]], v[2]);
                let n = r.u8()?;
                l.things = (0..n).map(|_| Some((r.u8()?, r.u8()?, [r.u16()? as i16, r.u16()? as i16], r.u16()?))).collect::<Option<_>>()?;
                for _ in 0..r.u8()? {
                    let pts = r.spots()?;
                    let n = r.u8()?;
                    l.ways.push((pts, (0..n).map(|_| r.u16()).collect::<Option<_>>()?));
                }
                l.starts = [r.spots()?, r.spots()?];
                S2C::Layout(l)
            }
            0x9d => {
                let (t, n) = (r.u32()?, r.u8()?);
                S2C::Things { t, list: (0..n).map(|_| Some((r.u8()?, r.u8()?, r.u16()?, r.u8()? as i8, r.u16()?))).collect::<Option<_>>()? }
            }
            0x9e => S2C::Front { line: r.u16()? as i16, supply: [r.u8()?, r.u8()?], pushed: [r.u16()?, r.u16()?], won: r.u8()? },
            0x9f => S2C::Go { id: r.u16()?, kind: r.u8()?, why: r.u8()? },
            0xa0 => S2C::Link { link: r.u8()?, jam: r.u8()?, fibre: r.u16()?, corners: r.u8()?, hp: r.u8()? },
            0xa1 => S2C::Down { id: r.u16()?, by: r.u16()?, why: r.u8()? },
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> State {
        State {
            t: 123_456,
            epoch: 3,
            flags: F_ARMED | F_SAFE,
            jump: 200,
            gate: 7,
            pos: [1.5, -20.25, 4000.0],
            rot: [0.5, -0.5, 0.5, 0.5],
            vel: [12.34, -300.0, 0.01],
            rpm: 0.6,
            ctl: [-1.0, 0.0, 1.0],
        }
    }

    fn c2s() -> Vec<C2S> {
        let craft = [9, 1, 2, 3, 0, 5, 4, 2, 1, 3, 2];
        vec![
            C2S::Nop,
            C2S::Hello { version: VERSION, mode: 2, key: u64::MAX - 5, name: "Jörg".into(), craft, caps: CAN_HOST, arms: [3, 1] },
            C2S::Profile { name: "PILOT-1234".into(), craft, arms: [1, 0] },
            C2S::Vote(2),
            C2S::Gate { round: 9, n: 3, total: 26, t: 77_000, penalty: 2000 },
            C2S::Blast { pos: [1.0, 2.0, 3.0], mask: 0xff_8fff, look: [7, 3] },
            C2S::Chat("GG".into()),
            C2S::Ping { t: u32::MAX, rtt: 40 },
            C2S::Fire(Shot { t: 5, from: [1.0; 3], to: [2.0; 3], victim: 7, seen: 4, pellets: 6 }),
            C2S::Bot(61_441, Box::new(C2S::Fire(Shot { t: 5, from: [1.0; 3], to: [2.0; 3], victim: 7, seen: 4, pellets: 6 }))),
            C2S::Touch(Touch { n: 250, t: 5, pos: [1.0; 3], vel: [2.0; 3], ball: [3.0; 3] }),
            C2S::Cut { t: 5, victim: 7, seen: 4, at: [1.0; 3] },
            C2S::Launch(3),
        ]
    }

    fn s2c() -> Vec<S2C> {
        vec![
            S2C::Welcome { version: VERSION, id: 40_000, mode: 1, now: 5 },
            S2C::Reject { code: R_FULL, why: "SERVER FULL".into() },
            S2C::Player { id: 7, name: "A".into(), craft: [1; 11], arms: Some([4, 2]) },
            S2C::Player { id: 7, name: "A".into(), craft: [1; 11], arms: None },
            S2C::Left(7),
            S2C::Map {
                epoch: 4,
                since: 99,
                current: "Petra".into(),
                candidates: ["A".into(), "B".into(), "C".into()],
                votes: [1, 0, 2],
                online: 3,
                needed: 2,
            },
            S2C::Race { round: 1, phase: P_COUNTDOWN, at: 5000 },
            S2C::Standings { round: 1, list: vec![Standing { id: 7, n: 12, flags: 1, time: 61_234 }] },
            S2C::Blast { id: 7, old: true, pos: [1.0, 2.0, 3.0], mask: 5, look: [255, 200] },
            S2C::Hit { victim: 1, by: 2 },
            S2C::Chat { id: 7, text: "hi".into() },
            S2C::Pong { t: 1, now: 2 },
            S2C::Pings(vec![(1, 20), (2, 65_535)]),
            S2C::Shots(vec![(1, [1.0; 3], [2.0; 3]), (2, [3.0; 3], [4.0; 3])]),
            S2C::Hurt { victim: 1, by: 2, hp: 90, from: [1.0; 3] },
            S2C::Kill { victim: 1, by: 0, shot: false },
            S2C::Vitals(vec![(1, 100, V_SAFE), (2, 0, V_DOWN)]),
            S2C::Rules { kills: 15, time: 300_000 },
            S2C::Bots { host: 7, list: vec![(61_441, 0), (61_442, 3)] },
            S2C::Game { game: 3, votes: vec![0, 1, 2, 0, 0] },
            S2C::Scores(vec![Tally { id: 7, side: 1, score: 1 << 30, best: 9, value: 400 }]),
            S2C::Ball(BallMsg { t: 9, serve: 3, pause: 1, goals: [70_000, 2], pos: [1.0; 3], vel: [2.0; 3], spin: [3.0; 3], acks: vec![(7, 250)] }),
            S2C::Goats { t: 9, list: vec![GoatMsg { x: -9000, z: 9000, yaw: 200, state: 1 }] },
            S2C::Event { what: E_GOAL, who: 1, whom: 2, at: [1.0; 3], n: 1 },
            S2C::Targets(vec![(3, 900), (29, 65_535)]),
            S2C::Blasted { mask: 1 << 29 | 1, pilots: 2, why: B_NOT_COUNTED },
            S2C::Flights { t: 9, list: vec![(3, (-3000, 6400, -90, 255))] },
            S2C::Layout(Layout {
                epoch: 3, mid: [-5.0, 90.0], yaw: 1.5, things: vec![(2, 1, [-900, 1200], 31_000)], ways: vec![(vec![[1, -2], [3, 4]], vec![320]), (vec![], vec![])],
                starts: [vec![[7, 8]], vec![]],
            }),
            S2C::Things { t: 9, list: vec![(27, 65, 3000, -90, 61_441)] },
            S2C::Front { line: -1000, supply: [30, 0], pushed: [90, 7], won: 2 },
            S2C::Go { id: 7, kind: 3, why: 2 },
            S2C::Link { link: 90, jam: 12, fibre: 600, corners: 5, hp: 80 },
            S2C::Down { id: 7, by: 0xe001, why: 4 },
        ]
    }

    #[test]
    fn messages_survive_a_round_trip() {
        for m in c2s() {
            assert_eq!(C2S::decode(&m.encode()), Some(m));
        }
        for m in s2c() {
            assert_eq!(S2C::decode(&m.encode()), Some(m));
        }
        let b = C2S::State(state()).encode();
        assert_eq!(b.len(), 1 + STATE_LEN);
        let Some(C2S::State(s)) = C2S::decode(&b) else { panic!() };
        let a = state();
        assert_eq!((s.t, s.epoch, s.flags, s.jump, s.gate, s.pos), (a.t, a.epoch, a.flags, a.jump, a.gate, a.pos));
        for (x, y) in s.rot.iter().chain(&s.vel).chain(&s.ctl).chain([&s.rpm]).zip(a.rot.iter().chain(&a.vel).chain(&a.ctl).chain([&a.rpm])) {
            assert!((x - y).abs() < 0.006, "{x} {y}");
        }
        let many = S2C::States { now: 1, list: vec![(1, s); 64] }.encode();
        assert!(many.len() < MAX_S2C);
        let Some(S2C::States { list, .. }) = S2C::decode(&many) else { panic!() };
        assert_eq!(list.len(), 64);
    }

    /// Games of all ages read each other's BLAST: the first ones end after 16
    /// bits of mask, the next ones after 32, and nobody minds what follows.
    #[test]
    fn blasts_of_every_age_are_understood() {
        let new = C2S::Blast { pos: [1.0, 2.0, 3.0], mask: 0x20_0005, look: [7, 3] }.encode();
        assert_eq!(new.len(), 1 + 12 + 2 + 4 + 2);
        let is = |m: &[u8], mask, look| assert_eq!(C2S::decode(m), Some(C2S::Blast { pos: [1.0, 2.0, 3.0], mask, look }));
        is(&new, 0x20_0005, [7, 3]);
        is(&new[..new.len() - 2], 0x20_0005, LOOK_PLAIN);
        is(&new[..new.len() - 6], 5, LOOK_PLAIN);
        is(&[&new[..], &[9, 9, 9]].concat(), 0x20_0005, [7, 3]);
        // half a look is none
        is(&new[..new.len() - 1], 0x20_0005, LOOK_PLAIN);
        let new = S2C::Blast { id: 7, old: true, pos: [1.0, 2.0, 3.0], mask: MASK_UNKNOWN, look: [2, 0] }.encode();
        for (cut, want) in [(0, [2, 0]), (2, LOOK_PLAIN), (6, LOOK_PLAIN)] {
            let got = S2C::decode(&new[..new.len() - cut]);
            assert_eq!(got, Some(S2C::Blast { id: 7, old: true, pos: [1.0, 2.0, 3.0], mask: MASK_UNKNOWN, look: want }));
        }
        // the start is what those games always read
        assert_eq!(new[..18], [0x89, 7, 0, 1, 0, 0, 0x80, 0x3f, 0, 0, 0, 0x40, 0, 0, 0x40, 0x40, 0, 0x80]);
    }

    #[test]
    fn malformed_messages_are_refused_without_panic() {
        // every truncation, and every byte replaced
        let mut all: Vec<Vec<u8>> = c2s().iter().map(C2S::encode).chain(s2c().iter().map(S2C::encode)).collect();
        all.push(C2S::State(state()).encode());
        all.push(S2C::States { now: 1, list: vec![(1, state()); 3] }.encode());
        for m in &all {
            for n in 0..m.len() {
                // a BLAST of an older game ends before the look or the last mask
                let old_blast = matches!(m[0], 6 | 0x89) && n + 6 >= m.len();
                // ... and others before the guns
                let no_guns = matches!(m[0], 3 | 0x83) && n + 2 >= m.len() || matches!(m[0], 9 | 10) && n + 1 >= m.len();
                assert!(C2S::decode(&m[..n]).is_none() || m[0] == 1 || old_blast || no_guns, "{:x} {n}", m[0]);
                assert!(S2C::decode(&m[..n]).is_none() || old_blast || no_guns);
            }
            for i in 0..m.len() {
                for v in [0, 1, 0x7f, 0x80, 0xff] {
                    let mut c = m.clone();
                    c[i] = v;
                    let _ = (C2S::decode(&c), S2C::decode(&c));
                }
            }
        }
        for bad in [f32::NAN, f32::INFINITY, 1e9] {
            assert!(C2S::decode(&C2S::State(State { pos: [0.0, bad, 0.0], ..state() }).encode()).is_none());
            assert!(C2S::decode(&C2S::Fire(Shot { t: 0, from: [0.0; 3], to: [0.0, 0.0, bad], victim: 1, seen: 0, pellets: 1 }).encode()).is_none());
            assert!(C2S::decode(&C2S::Blast { pos: [bad, 0.0, 0.0], mask: 0, look: LOOK_PLAIN }.encode()).is_none());
        }
        assert!(C2S::decode(&C2S::State(State { rot: [0.0; 4], ..state() }).encode()).is_none());
        // a bot only flies and shoots
        for m in [C2S::Vote(1), C2S::Nop, C2S::Bot(2, Box::new(C2S::State(state())))] {
            assert!(C2S::decode(&C2S::Bot(1, Box::new(m)).encode()).is_none());
        }
        // a game from before the bots doesn't say that it can fly them
        let mut old = c2s()[1].encode();
        old.truncate(old.len() - 3);
        assert!(matches!(C2S::decode(&old), Some(C2S::Hello { caps: 0, craft: [9, ..], arms: [0, 0], .. })));
        // another version is recognised whatever follows
        assert!(matches!(C2S::decode(&[1, 99, 0]), Some(C2S::Hello { version: 99, .. })));
    }

    /// Games and servers from before the guns end their messages earlier, and
    /// don't look at what is behind.
    #[test]
    fn who_does_not_know_the_guns_has_the_first_one() {
        let cut = |b: Vec<u8>, n: usize| b[..b.len() - n].to_vec();
        let mine = c2s();
        let craft = [9, 1, 2, 3, 0, 5, 4, 2, 1, 3, 2];
        assert!(matches!(C2S::decode(&cut(mine[1].encode(), 2)), Some(C2S::Hello { caps: CAN_HOST, arms: [0, 0], .. })));
        assert_eq!(C2S::decode(&cut(mine[2].encode(), 2)), Some(C2S::Profile { name: "PILOT-1234".into(), craft, arms: [0, 0] }));
        let shot = Shot { t: 5, from: [1.0; 3], to: [2.0; 3], victim: 7, seen: 4, pellets: 1 };
        assert_eq!(C2S::decode(&cut(mine[8].encode(), 1)), Some(C2S::Fire(shot)));
        assert_eq!(C2S::decode(&cut(mine[9].encode(), 1)), Some(C2S::Bot(61_441, Box::new(C2S::Fire(shot)))));
        let player = |arms| S2C::Player { id: 7, name: "A".into(), craft, arms };
        assert_eq!(S2C::decode(&cut(player(Some([4, 2])).encode(), 2)), Some(player(None)));
        // what the old ones read is where it always was
        assert!(player(Some([4, 2])).encode().starts_with(&player(None).encode()));
        assert_eq!((gun(0), gun(200)), (&GUNS[0], &GUNS[0]));
    }

    /// The first gun is the one there always was, with the same limits.
    #[test]
    fn the_guns_keep_what_they_promise() {
        let g = &GUNS[0];
        assert_eq!([0.0, 100.0, 175.0, 250.0, 900.0].map(|d| g.damage(d)), [10, 10, 8, 5, 5]);
        let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3;
        assert!(near(g.rate_limit(), (10.5, 5.0)) && near(g.heat_limit(), (5.0, 28.0)), "{:?} {:?}", g.rate_limit(), g.heat_limit());
        for g in &GUNS {
            assert!(g.full < g.range && g.damage.0 > g.damage.1 && g.pellets > 0);
            // however unevenly the shots arrive: no kill in one moment
            let at_once = g.rate_limit().1.floor() * g.damage(0.0) as f32 * g.pellets as f32;
            assert!(at_once <= 50.0, "{}: {at_once}", g.name);
        }
    }

    #[test]
    fn text_is_cleaned_and_limited() {
        assert_eq!(clean_text("  a\u{7}\u{1b}[31m  b\r\n\tc ", 80), "a[31m b c");
        assert_eq!(clean_text("\u{202e}abc\u{200b}", 80), "abc");
        assert_eq!(clean_text("Jörg-ßé", 5), "Jörg-");
        assert_eq!(clean_text("\u{0}\n ", 16), "");
        assert_eq!(clean_text(&"x".repeat(500), MAX_CHAT).len(), MAX_CHAT);
    }
}
