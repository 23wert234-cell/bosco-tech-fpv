//! Pages of the menu for the player's own maps, and what the main loop needs
//! to know when one is flown.
use super::edit::Edit;
use super::map::{self, Map};
use super::store::{self, Entry};
use super::{generate, pack, picture};
use crate::custom::{self, MODES};
use crate::{Gate, WorldEntry};
use macroquad::prelude::*;
use std::rc::Rc;
#[cfg(target_arch = "wasm32")]
use crate::platform::std;

/// Numbers of the pages among the menu's: all maps, one map, a new one from
/// outside, and whether one shall really go.
pub const MAPS: usize = crate::update_page::MENU + 1;
pub const GAME: usize = MAPS + 1;
pub const ARRIVED: usize = MAPS + 2;
pub const DELETE: usize = MAPS + 3;
pub const LAST: usize = DELETE;

/// Whether the menu shows one of these pages.
pub fn is_page(sub: usize) -> bool {
    (MAPS..=LAST).contains(&sub)
}

const GREEN: Color = Color::new(0.45, 1.0, 0.6, 1.0);
const PLAIN: Color = Color::new(0.75, 0.78, 0.82, 1.0);
const AMBER: Color = Color::new(1.0, 0.80, 0.42, 1.0);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Purpose {
    Edit,
    /// from the editor, and back to it
    Test,
    Play,
}

/// The map the game flies on, if it is one of these.
pub struct Flight {
    pub map: Rc<Map>,
    pub hash: u64,
    pub purpose: Purpose,
}

/// Settings of the player that a game has its own of meanwhile: what the
/// player had, and what the game set. Whatever the player changes on the way stays.
#[derive(Default)]
pub struct Lent([Option<(usize, usize)>; 3]);
pub const TOD: usize = 0;
pub const WIND: usize = 1;
pub const CLASS: usize = 2;

impl Lent {
    pub fn lend(&mut self, which: usize, now: &mut usize, to: usize) {
        let own = self.own(which, *now);
        self.0[which] = Some((own, to));
        *now = to;
    }

    /// What the player has set.
    pub fn own(&self, which: usize, now: usize) -> usize {
        self.0[which].filter(|l| l.1 == now).map_or(now, |l| l.0)
    }

    pub fn back(&mut self, which: usize, now: &mut usize) {
        *now = self.own(which, *now);
        self.0[which] = None;
    }
}

pub struct Shelf {
    maps: Vec<Entry>,
    /// the map of the page `GAME`
    at: usize,
    /// from which tab the pages were opened
    pub tab: usize,
    note: (String, f32),
    /// what came from outside and waits for a yes, with notes on it
    guest: Option<(Map, Vec<String>)>,
    pub name: Option<String>,
    picture: Option<(u64, Texture2D)>,
    pub flight: Option<Flight>,
    /// a flight that shall begin
    start: bool,
    pub edit: Option<Box<Edit>>,
}

/// What the main loop does after a row was picked.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    None,
    Page(usize, usize),
    Start,
    /// typing a name begins
    Name,
}

/// Rows before the maps.
const HEAD: [&str; 3] = ["NEW MAP", "OPEN A .BOSCO FILE", "PASTE A SHARE CODE"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Row {
    Fly,
    Edit,
    Mode,
    Laps,
    Tod,
    Wind,
    Craft,
    Export,
    Code,
    Name,
    Copy,
    Delete,
}

impl Shelf {
    pub fn new() -> Shelf {
        Shelf { maps: Vec::new(), at: 0, tab: crate::pages::CREATE, note: (String::new(), 0.0), guest: None, name: None, picture: None, flight: None, start: false, edit: None }
    }

    pub fn open(&mut self, tab: usize) {
        self.tab = tab;
        self.load();
    }

    fn load(&mut self) {
        let bad;
        (self.maps, bad) = store::list();
        if bad > 0 {
            self.say(format!("{bad} DAMAGED {} IN THE MAP FOLDER", if bad == 1 { "FILE" } else { "FILES" }));
        }
    }

    /// The row of the list that is picked first: a game to play, or NEW MAP.
    pub fn first(&self) -> usize {
        if self.tab == crate::pages::SOLO { Self::head().len() } else { 0 }
    }

    pub fn say(&mut self, s: impl Into<String>) {
        self.note = (s.into(), 7.0);
    }

    /// No editor on a phone: it needs a mouse and room.
    fn builds() -> bool {
        !crate::touch::device()
    }

    fn head() -> &'static [&'static str] {
        if Self::builds() { &HEAD } else { &HEAD[1..2] }
    }

    fn rows_of(&self) -> Vec<Row> {
        use Row::*;
        let own = self.maps.get(self.at).is_some_and(|e| !e.file.is_empty());
        let race = self.maps.get(self.at).is_some_and(|e| MODES[e.map.rules.mode as usize].gates);
        let mut v = vec![Fly];
        if Self::builds() {
            v.push(Edit);
        }
        if own {
            v.push(Mode);
            if race {
                v.push(Laps);
            }
            v.extend([Tod, Wind, Craft]);
        }
        v.push(Export);
        if Self::builds() {
            v.push(Code);
            if own {
                v.push(Name);
            }
        }
        v.push(Copy);
        if own {
            v.push(Delete);
        }
        v
    }

    pub fn rows(&self, sub: usize) -> Vec<String> {
        match sub {
            MAPS => Self::head().iter().map(|s| s.to_string()).chain(self.maps.iter().map(|e| e.map.name.clone())).collect(),
            GAME => {
                let Some(e) = self.maps.get(self.at) else { return Vec::new() };
                let r = &e.map.rules;
                self.rows_of().into_iter().map(|row| match row {
                    Row::Fly => "FLY".into(),
                    Row::Edit => if e.file.is_empty() { "EDIT A COPY" } else { "EDIT" }.into(),
                    Row::Mode => format!("GAME            {}", MODES[r.mode as usize].name),
                    Row::Laps => format!("LAPS            {}", r.laps),
                    Row::Tod => format!("TIME OF DAY     {}", crate::TIME_OF_DAY_NAMES.get(r.tod as usize).unwrap_or(&"AS IN OPTIONS")),
                    Row::Wind => format!("WIND            {}", crate::WIND_PRESET_NAMES.get(r.wind as usize).unwrap_or(&"AS IN OPTIONS")),
                    Row::Craft => format!("DRONE           {}", crafts_text(r.aircraft)),
                    Row::Export => "EXPORT AS A FILE".into(),
                    Row::Code => "COPY SHARE CODE".into(),
                    Row::Name => match &self.name {
                        Some(t) => format!("RENAME {t}_"),
                        None => "RENAME".into(),
                    },
                    Row::Copy => "DUPLICATE".into(),
                    Row::Delete => "DELETE".into(),
                }).collect()
            }
            ARRIVED => vec!["ADD TO MY MAPS".into(), "NO THANKS".into()],
            DELETE => vec!["KEEP IT".into(), "DELETE FOR EVER".into()],
            _ => Vec::new(),
        }
    }

    /// Whether a row has something to turn, for the page on a phone.
    pub fn turns(&self, sub: usize, row: usize) -> bool {
        sub == GAME && matches!(self.rows_of().get(row), Some(Row::Mode | Row::Laps | Row::Tod | Row::Wind | Row::Craft))
    }

    pub fn title(&self, sub: usize) -> String {
        match sub {
            MAPS => if self.tab == crate::pages::SOLO { "CUSTOM GAMES" } else { "MAP EDITOR" }.into(),
            ARRIVED => self.guest.as_ref().map_or(String::new(), |g| g.0.name.clone()),
            _ => self.maps.get(self.at).map_or(String::new(), |e| e.map.name.clone()),
        }
    }

    fn change(&mut self, f: impl FnOnce(&mut Map)) {
        let Some(e) = self.maps.get_mut(self.at).filter(|e| !e.file.is_empty()) else { return };
        let mut m = (*e.map).clone();
        f(&mut m);
        m.tidy();
        *e = Entry::new(std::mem::take(&mut e.file), m);
        let r = store::save(&e.file, &e.map);
        if let Err(t) = r {
            self.say(t);
        }
    }

    pub fn turn(&mut self, sub: usize, row: usize, dir: i32) {
        if sub != GAME {
            return;
        }
        let Some(row) = self.rows_of().get(row).copied() else { return };
        self.change(|m| turn_rule(m, match row {
            Row::Mode => Rule::Mode,
            Row::Laps => Rule::Laps,
            Row::Tod => Rule::Tod,
            Row::Wind => Rule::Wind,
            Row::Craft => Rule::Craft,
            _ => return,
        }, dir));
    }

    pub fn act(&mut self, sub: usize, row: usize) -> Act {
        self.note.1 = 0.0;
        match sub {
            MAPS => match Self::head().get(row) {
                Some(&"NEW MAP") => {
                    let e = Edit::create(store::free_name("MY MAP", &self.maps));
                    self.begin(e);
                    Act::Start
                }
                Some(&"OPEN A .BOSCO FILE") => {
                    store::pick();
                    Act::None
                }
                Some(_) => self.paste(),
                None => {
                    let i = row - Self::head().len();
                    if i >= self.maps.len() {
                        return Act::None;
                    }
                    self.at = i;
                    Act::Page(GAME, (self.tab == crate::pages::CREATE && Self::builds()) as usize)
                }
            },
            GAME => {
                let Some(what) = self.rows_of().get(row).copied() else { return Act::None };
                let Some(e) = self.maps.get(self.at) else { return Act::Page(MAPS, 0) };
                match what {
                    Row::Fly => {
                        self.fly(e.map.clone(), Purpose::Play);
                        Act::Start
                    }
                    Row::Edit => {
                        let (file, mut m) = (e.file.clone(), (*e.map).clone());
                        if file.is_empty() {
                            m.name = store::free_name(&m.name, &self.maps);
                        }
                        self.begin(Edit::open(file, m));
                        Act::Start
                    }
                    Row::Export => {
                        let r = store::export(&e.map);
                        self.say(r.unwrap_or_else(|t| t));
                        Act::None
                    }
                    Row::Code => {
                        let t = match pack::code(&e.map) {
                            Some(c) => {
                                miniquad::window::clipboard_set(&c);
                                format!("COPIED: {} LETTERS TO PASTE IN A CHAT", c.len())
                            }
                            None => "THIS MAP IS TOO LARGE FOR A CODE: EXPORT IT AS A FILE".into(),
                        };
                        self.say(t);
                        Act::None
                    }
                    Row::Name => {
                        self.name = Some(e.map.name.clone());
                        Act::Name
                    }
                    Row::Copy => {
                        let mut m = (*e.map).clone();
                        m.name = store::free_name(&m.name, &self.maps);
                        self.add(m);
                        Act::Page(GAME, 0)
                    }
                    Row::Delete => Act::Page(DELETE, 0),
                    _ => {
                        self.turn(sub, row, 1);
                        Act::None
                    }
                }
            }
            ARRIVED => {
                let g = self.guest.take();
                if let (Some((m, notes)), 0) = (g, row) {
                    if !self.add(m.clone()) {
                        self.guest = Some((m, notes));
                        return Act::None;
                    }
                    return Act::Page(GAME, 0);
                }
                Act::Page(MAPS, 0)
            }
            DELETE => {
                if row == 1 {
                    if let Some(e) = self.maps.get(self.at) {
                        store::remove(&e.file);
                    }
                    self.load();
                    return Act::Page(MAPS, 0);
                }
                Act::Page(GAME, 0)
            }
            _ => Act::None,
        }
    }

    /// The page before this one.
    pub fn back(&mut self, sub: usize) -> usize {
        match sub {
            MAPS => 0,
            DELETE => GAME,
            _ => {
                self.guest = None;
                MAPS
            }
        }
    }

    /// Puts a map on the shelf, never over another one.
    fn add(&mut self, mut m: Map) -> bool {
        m.name = store::free_name(&m.name, &self.maps);
        let file = store::free(&m.name, &self.maps);
        match store::save(&file, &m) {
            Ok(()) => self.load(),
            Err(t) => {
                self.say(t);
                return false;
            }
        }
        self.at = self.maps.iter().position(|e| e.file == file).unwrap_or(0);
        true
    }

    fn paste(&mut self) -> Act {
        let t = miniquad::window::clipboard_get().unwrap_or_default();
        if t.trim().is_empty() {
            self.say(if cfg!(target_arch = "wasm32") { "PRESS CTRL+V HERE TO PASTE THE CODE" } else { "THERE IS NO CODE IN THE CLIPBOARD" });
            return Act::None;
        }
        self.guest(pack::read_code(&t), None)
    }

    fn guest(&mut self, r: Result<(Map, Vec<String>), pack::Error>, file: Option<&str>) -> Act {
        match r {
            Ok((m, notes)) => {
                eprintln!("maps: {:?} arrived, {} objects, hash {:016x}", m.name, m.objects.len(), pack::hash(&m));
                self.guest = Some((m, notes));
                Act::Page(ARRIVED, 0)
            }
            Err(pack::Error::NotOurs) if file.is_none() => {
                self.say("THERE IS NO SHARE CODE IN THE CLIPBOARD");
                Act::None
            }
            Err(e) => {
                self.say(e.text());
                Act::None
            }
        }
    }

    /// Every frame while the menu is shown: what was dropped or picked.
    pub fn wait(&mut self, sub: usize) -> Act {
        self.note.1 -= get_frame_time();
        #[cfg(target_arch = "wasm32")]
        if sub == MAPS && is_key_down(KeyCode::LeftControl) && is_key_pressed(KeyCode::V) {
            return self.paste();
        }
        match store::arrived() {
            Some(r) => {
                if !(MAPS..=LAST).contains(&sub) {
                    self.open(crate::pages::SOLO);
                }
                match r {
                    Ok((name, b)) => {
                        let a = self.guest(pack::read(&b), Some(&name));
                        if a == Act::None { Act::Page(MAPS, Self::builds() as usize) } else { a }
                    }
                    Err(t) => {
                        self.say(t);
                        Act::Page(MAPS, Self::builds() as usize)
                    }
                }
            }
            None => Act::None,
        }
    }

    pub fn rename(&mut self, to: &str) {
        self.change(|m| m.name = to.to_uppercase());
        self.load_keeping();
    }

    fn load_keeping(&mut self) {
        let file = self.maps.get(self.at).map(|e| e.file.clone()).unwrap_or_default();
        self.load();
        self.at = self.maps.iter().position(|e| e.file == file).unwrap_or(0);
    }

    // ---- flights ----

    fn fly(&mut self, map: Rc<Map>, purpose: Purpose) {
        crate::places::set_custom(&map);
        self.flight = Some(Flight { hash: pack::hash(&map), map, purpose });
        self.start = true;
    }

    fn begin(&mut self, e: Edit) {
        let m = Rc::new(e.map.clone());
        self.edit = Some(Box::new(e));
        self.fly(m, Purpose::Edit);
    }

    /// Straight into a file, for tests (`BOSCO_MAP=file`, with `BOSCO_EDIT` to edit it).
    pub fn hook(&mut self, file: &str, edit: bool) -> bool {
        if file == "create" {
            self.begin(Edit::create("MY MAP".into()));
            return true;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(to) = file.strip_prefix("cards:") {
            self.begin(Edit::cards_to(to.into()));
            return true;
        }
        let m = if file == "new" { Ok((Edit::create("MY MAP".into()).map, Vec::new())) } else { std::fs::read(file).map_err(|_| pack::Error::NotOurs).and_then(|b| pack::read(&b)) };
        match m {
            Ok((m, _)) if edit => self.begin(Edit::open("hook".into(), m)),
            Ok((m, _)) => self.fly(Rc::new(m), Purpose::Play),
            Err(e) => {
                eprintln!("maps: {file}: {}", e.text());
                return false;
            }
        }
        true
    }

    /// Does the race that starts now belong to a map of ours? If not, the
    /// last one is over.
    pub fn starts(&mut self) -> bool {
        let yes = std::mem::take(&mut self.start);
        if !yes {
            self.leave();
        }
        yes
    }

    pub fn leave(&mut self) {
        if let Some(mut e) = self.edit.take() {
            e.keep();
        }
        self.flight = None;
        self.start = false;
    }

    /// The editor is on the screen.
    pub fn building(&self) -> bool {
        self.flight.as_ref().is_some_and(|f| f.purpose == Purpose::Edit)
    }

    pub fn testing(&self) -> bool {
        self.flight.as_ref().is_some_and(|f| f.purpose == Purpose::Test)
    }

    /// The editor's new landscape is to be built.
    pub fn remake(&mut self) {
        if let Some(e) = &self.edit {
            let m = Rc::new(e.map.clone());
            self.fly(m, Purpose::Edit);
        }
    }

    /// From the editor into the air. The editor stays as it is.
    pub fn test(&mut self) {
        if let Some(e) = &mut self.edit {
            e.keep();
            let m = Rc::new(e.map.clone());
            self.fly(m, Purpose::Test);
        }
    }

    /// Back from a test flight, where the editor was left.
    pub fn resume(&mut self) {
        if let (Some(e), Some(f)) = (&mut self.edit, &mut self.flight) {
            e.resume();
            f.purpose = Purpose::Edit;
        }
    }

    /// The editor is closed: its map is saved and on the page. False if it could not be saved: the player is told and decides.
    pub fn close(&mut self) -> bool {
        if !self.may_go() {
            return false;
        }
        let file = self.edit.as_ref().map(|e| e.file.clone()).unwrap_or_default();
        self.leave();
        self.load();
        self.at = self.maps.iter().position(|e| e.file == file).unwrap_or(0);
        true
    }

    /// Nothing is lost if the program ends now, or the player knows.
    pub fn may_go(&mut self) -> bool {
        self.edit.as_mut().is_none_or(|e| e.may_go())
    }

    pub fn entry(&self) -> Option<WorldEntry> {
        let f = self.flight.as_ref()?;
        Some(WorldEntry::custom(format!("{:016x}", f.hash)))
    }

    // ---- drawing ----

    /// What just happened, or what the page is for.
    pub fn hint(&self, sub: usize) -> String {
        if self.note.1 > 0.0 {
            return self.note.0.clone();
        }
        match sub {
            MAPS if Self::builds() => "Pick a map, or drop a .bosco file on this window.",
            MAPS => "Maps that were sent to you can be flown here.",
            GAME => "The rules of the game on this map, and what can be done with it.",
            ARRIVED => "A map from somebody else.",
            _ => "It cannot be brought back.",
        }.into()
    }

    /// Beside the list: the picture and what is known of the map.
    pub fn draw(&mut self, sub: usize, sel: usize, side: Rect) {
        let (x, y) = (side.x, side.y);
        let e = match sub {
            MAPS => sel.checked_sub(Self::head().len()).and_then(|i| self.maps.get(i)).map(|e| (&*e.map, e.hash)),
            ARRIVED => self.guest.as_ref().map(|g| (&g.0, 1)),
            _ => self.maps.get(self.at).map(|e| (&*e.map, e.hash)),
        };
        let Some((m, hash)) = e else {
            if sub == MAPS && sel == 0 && Self::builds() {
                for (i, t) in ["CHOOSE A LANDSCAPE, PUT GATES", "AND BUILDINGS ON IT AND FLY."].iter().enumerate() {
                    draw_text(t, x, y + 20.0 + i as f32 * 22.0, 18.0, PLAIN);
                }
            }
            return;
        };
        let w = side.w.min(400.0);
        let h = w * picture::H as f32 / picture::W as f32;
        if m.picture.len() == picture::BYTES {
            let key = hash ^ m.picture.iter().fold(0u64, |h, b| h.wrapping_mul(31).wrapping_add(*b as u64));
            if self.picture.as_ref().is_none_or(|p| p.0 != key) {
                let bytes = m.picture.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect();
                self.picture = Some((key, Texture2D::from_image(&Image { bytes, width: picture::W as u16, height: picture::H as u16 })));
            }
            if let Some((_, t)) = &self.picture {
                draw_texture_ex(t, x, y, WHITE, DrawTextureParams { dest_size: Some(vec2(w, h)), ..Default::default() });
            }
        } else {
            draw_rectangle(x, y, w, h, Color::new(1.0, 1.0, 1.0, 0.05));
        }
        draw_rectangle_lines(x, y, w, h, 1.5, Color { a: 0.5, ..GREEN });
        let mut lines = facts(m);
        if let (ARRIVED, Some(g)) = (sub, &self.guest) {
            lines.extend(g.1.iter().map(|n| (n.clone(), AMBER)));
        }
        let mut ly = y + h + 24.0;
        for (t, c) in lines {
            for l in wrap(&t, w, 16.0) {
                draw_text(&l, x, ly, 16.0, c);
                ly += 20.0;
            }
        }
    }
}

fn facts(m: &Map) -> Vec<(String, Color)> {
    let r = &m.rules;
    let mode = &MODES[r.mode as usize % MODES.len()];
    let mut v = vec![(m.name.clone(), GREEN)];
    v.push((if mode.gates { format!("{}, {} GATES, {} {}", mode.name, m.gates.len(), r.laps, if r.laps == 1 { "LAP" } else { "LAPS" }) } else { mode.name.to_string() }, PLAIN));
    v.push((format!("{}, {}", map::SIZE_NAMES[m.size as usize].split_whitespace().collect::<Vec<_>>().join(" "), generate::LANDS[m.spec.land as usize % generate::LANDS.len()]), PLAIN));
    if !m.about.is_empty() {
        v.push((m.about.clone(), PLAIN));
    }
    if !m.author.is_empty() {
        v.push((format!("BY {}", m.author), PLAIN));
    }
    v
}

/// Lines no wider than `w`.
pub fn wrap(t: &str, w: f32, size: f32) -> Vec<String> {
    let mut out = vec![String::new()];
    for word in t.split_whitespace() {
        let last = out.last_mut().unwrap();
        let long = format!("{last}{}{word}", if last.is_empty() { "" } else { " " });
        if last.is_empty() || measure_text(&long, None, size as u16, 1.0).width <= w {
            *last = long;
        } else {
            out.push(word.to_string());
        }
    }
    out
}

pub fn crafts_text(bits: u32) -> String {
    match (0..crate::DRONE_SPECS.len()).filter(|i| bits >> i & 1 != 0).collect::<Vec<_>>()[..] {
        [] => "ANY".into(),
        [one] => crate::DRONE_SPECS[one].name.to_uppercase(),
        ref more => format!("{} KINDS", more.len()),
    }
}

/// What can be turned both here and in the editor.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    Mode,
    Laps,
    Tod,
    Wind,
    Craft,
}

pub fn turn_rule(m: &mut Map, which: Rule, dir: i32) {
    let gates = m.gates.len();
    let r = &mut m.rules;
    let up = |i: i32, n: i32| (i + dir).rem_euclid(n);
    // a preset, or as the player has it
    let own = |v: u8, n: usize| {
        let i = up(if v as usize >= n { n as i32 } else { v as i32 }, n as i32 + 1);
        if i as usize == n { map::NO } else { i as u8 }
    };
    match which {
        Rule::Mode => r.mode = custom::next(r.mode, dir),
        Rule::Laps => r.laps = up(r.laps as i32 - 1, map::max_laps(gates) as i32) as u8 + 1,
        Rule::Tod => r.tod = own(r.tod, crate::TIME_OF_DAY_NAMES.len()),
        Rule::Wind => r.wind = own(r.wind, crate::WIND_PRESET_NAMES.len()),
        Rule::Craft => {
            let order = crate::CLASS_ORDER;
            let i = order.iter().position(|c| r.aircraft >> c & 1 != 0).map_or(0, |i| i as i32 + 1);
            let i = up(i, order.len() as i32 + 1);
            r.aircraft = if i == 0 { 0 } else { 1 << order[i as usize - 1] };
        }
    }
}

impl Flight {
    pub fn race(&self) -> bool {
        self.purpose != Purpose::Edit && custom::MODES[self.map.rules.mode as usize % MODES.len()].gates && !self.map.gates.is_empty()
    }

    /// The gates to fly through: those of the map, once for every lap.
    pub fn gates(&self, ground: impl Fn(f32, f32) -> f32) -> Vec<Gate> {
        let laps = if self.race() { self.map.rules.laps as usize } else { return Vec::new() };
        let once = gates_of(&self.map, ground);
        let mut all = Vec::new();
        for _ in 0..laps {
            all.extend(once.iter().cloned());
        }
        all.truncate(map::MAX_CROSSINGS);
        all
    }

    /// The first of the aircraft that may fly here; `now` if it may.
    pub fn craft(&self, now: usize) -> usize {
        let bits = self.map.rules.aircraft;
        if bits == 0 || bits >> now & 1 != 0 { now } else { bits.trailing_zeros() as usize }
    }

    /// A good run in seconds, for the medals: from the way to fly, with the one
    /// from the pad to the first gate.
    pub fn lap(&self) -> f32 {
        let g = &self.map.gates;
        let way: f32 = g.windows(2).map(|w| ((w[1].x - w[0].x) as f32).hypot((w[1].z - w[0].z) as f32).hypot((w[1].y - w[0].y) as f32) * 0.01).sum();
        let back = match g[..] {
            [a, .., z] => ((z.x - a.x) as f32).hypot((z.z - a.z) as f32) * 0.01,
            _ => 0.0,
        };
        let way_in = g.first().map_or(0.0, |a| {
            let (x, z, _) = self.map.start();
            2.0 + (a.x as f32 * 0.01 - x).hypot(a.z as f32 * 0.01 - z) / 10.0
        });
        let laps = self.map.rules.laps as f32;
        way_in + 2.0 + (way * laps + back * (laps - 1.0)) / 15.0
    }
}

pub fn gates_of(m: &Map, ground: impl Fn(f32, f32) -> f32) -> Vec<Gate> {
    m.gates.iter().map(|g| {
        let (x, z) = (g.x as f32 * 0.01, g.z as f32 * 0.01);
        Gate { c: vec3(x, ground(x, z) + g.y as f32 * 0.01, z), yaw: map::radians(g.yaw), flash: 0.0, shape: g.kind }
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_that_came_waits_until_it_can_be_saved() {
        let dir = crate::saves::test_dir("shelf");
        std::fs::write(dir.join("custom_maps"), b"").unwrap();
        let mut s = Shelf::new();
        s.guest = Some((Map::new(0, Default::default()), Vec::new()));
        assert!(matches!(s.act(ARRIVED, 0), Act::None) && s.guest.is_some());
        std::fs::remove_file(dir.join("custom_maps")).unwrap();
        assert!(matches!(s.act(ARRIVED, 0), Act::Page(GAME, 0)) && s.guest.is_none());
    }

    #[test]
    fn what_is_lent_comes_back() {
        let mut l = Lent::default();
        let mut tod = 2;
        l.lend(TOD, &mut tod, 5);
        assert_eq!((tod, l.own(TOD, tod)), (5, 2));
        // again, for another map
        l.lend(TOD, &mut tod, 1);
        assert_eq!((tod, l.own(TOD, tod)), (1, 2));
        l.back(TOD, &mut tod);
        assert_eq!(tod, 2);
        // changed on the way: that stays
        l.lend(TOD, &mut tod, 5);
        tod = 3;
        assert_eq!(l.own(TOD, tod), 3);
        l.back(TOD, &mut tod);
        assert_eq!(tod, 3);
        l.back(TOD, &mut tod);
        assert_eq!(tod, 3);
    }

    #[test]
    fn laps_repeat_the_gates() {
        let mut m = Map::new(0, Default::default());
        m.gates = (0..50).map(|i| map::Spot { x: i * 100, ..Default::default() }).collect();
        m.rules.laps = 9;
        m.tidy();
        assert_eq!(m.rules.laps, 2);
        let f = Flight { map: Rc::new(m), hash: 0, purpose: Purpose::Play };
        let g = f.gates(|_, _| 0.0);
        assert_eq!((g.len(), g[50].c.x, g[99].c.x), (100, g[0].c.x, g[49].c.x));
        assert!(f.lap() > 1.0);
        assert_eq!(Flight { purpose: Purpose::Edit, ..f }.gates(|_, _| 0.0).len(), 0);
    }

    #[test]
    fn rules_turn_all_the_way_round() {
        let mut m = Map::new(0, Default::default());
        for which in [Rule::Mode, Rule::Laps, Rule::Tod, Rule::Wind, Rule::Craft] {
            let was = m.rules.clone();
            let mut n = 0;
            loop {
                turn_rule(&mut m, which, 1);
                let mut t = m.clone();
                t.tidy();
                assert!(t.rules == m.rules, "a rule out of its range");
                n += 1;
                if m.rules == was || n > 40 {
                    break;
                }
            }
            assert!(n > 1 && n <= 40, "{n}");
            turn_rule(&mut m, which, -1);
            turn_rule(&mut m, which, 1);
            assert!(m.rules == was);
        }
    }
}
