//! `.bosco` files, described in docs/CUSTOM_MAPS.md. Whoever opens one may
//! have it from anywhere: nothing in here trusts a byte of it. The size of
//! everything is known before it is read, and no count makes it larger.
use super::generate::{self, Spec};
use super::map::*;
use super::picture;

pub const MAGIC: &[u8; 5] = b"BOSCO";
pub const VERSION: u8 = 1;
/// nobody's map comes near this
pub const MAX_FILE: usize = 1_500_000;
/// longest share code that is offered or taken
pub const MAX_CODE: usize = 120_000;
const CODE: &str = "BOSCO1-";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Error {
    NotOurs,
    Newer,
    Damaged,
    TooBig,
    TooMuch,
}

impl Error {
    pub fn text(self) -> &'static str {
        match self {
            Error::NotOurs => "THIS IS NOT A .BOSCO FILE",
            Error::Newer => "MADE WITH A NEWER VERSION OF THE GAME - PLEASE UPDATE",
            Error::Damaged => "THE FILE IS DAMAGED OR INCOMPLETE",
            Error::TooBig => "THE FILE IS TOO BIG FOR A MAP",
            Error::TooMuch => "MORE IS BUILT ON THIS MAP THAN THE GAME ALLOWS",
        }
    }
}

// ---- numbers squeezed into few bits: an adaptive binary range coder ----

/// Chance of a 0, of 4096.
type Bit = u16;
const EVEN: Bit = 2048;
const TOP: u32 = 1 << 24;

struct Enc {
    low: u64,
    range: u32,
    cache: u8,
    /// bytes a carry may still run through
    held: u64,
    out: Vec<u8>,
}

struct Dec<'a> {
    b: &'a [u8],
    at: usize,
    range: u32,
    code: u32,
}

/// Writing and reading are the same walk through the same models; what is
/// written goes in and what is read comes out.
trait Coder {
    fn bit(&mut self, p: &mut Bit, v: bool) -> bool;
    /// bits without a pattern, highest first
    fn raw(&mut self, n: u32, v: u32) -> u32;
}

impl Enc {
    fn new() -> Enc {
        Enc { low: 0, range: u32::MAX, cache: 0, held: 1, out: Vec::new() }
    }
    fn shift(&mut self) {
        if self.low < 0xff00_0000 || self.low > 0xffff_ffff {
            let carry = (self.low >> 32) as u8;
            let mut c = self.cache;
            while self.held > 0 {
                self.out.push(c.wrapping_add(carry));
                c = 0xff;
                self.held -= 1;
            }
            self.cache = (self.low >> 24) as u8;
        }
        self.held += 1;
        self.low = (self.low & 0x00ff_ffff) << 8;
    }
    fn done(mut self) -> Vec<u8> {
        (0..5).for_each(|_| self.shift());
        // the first byte is always 0
        self.out.remove(0);
        self.out
    }
}

impl Coder for Enc {
    fn bit(&mut self, p: &mut Bit, v: bool) -> bool {
        let bound = (self.range >> 12) * *p as u32;
        if v {
            self.low += bound as u64;
            self.range -= bound;
            *p -= *p >> 5;
        } else {
            self.range = bound;
            *p += (4096 - *p) >> 5;
        }
        while self.range < TOP {
            self.range <<= 8;
            self.shift();
        }
        v
    }
    fn raw(&mut self, n: u32, v: u32) -> u32 {
        for k in (0..n).rev() {
            self.range >>= 1;
            if v >> k & 1 == 1 {
                self.low += self.range as u64;
            }
            while self.range < TOP {
                self.range <<= 8;
                self.shift();
            }
        }
        v
    }
}

impl<'a> Dec<'a> {
    fn new(b: &'a [u8]) -> Dec<'a> {
        let mut d = Dec { b, at: 0, range: u32::MAX, code: 0 };
        (0..4).for_each(|_| d.code = d.code << 8 | d.next());
        d
    }
    fn next(&mut self) -> u32 {
        self.at += 1;
        self.b.get(self.at - 1).copied().unwrap_or(0) as u32
    }
    /// Read far past its end: this was not all of it.
    fn short(&self) -> bool {
        self.at > self.b.len() + 8
    }
}

impl Coder for Dec<'_> {
    fn bit(&mut self, p: &mut Bit, _: bool) -> bool {
        let bound = (self.range >> 12) * *p as u32;
        let v = self.code >= bound;
        if v {
            self.code -= bound;
            self.range -= bound;
            *p -= *p >> 5;
        } else {
            self.range = bound;
            *p += (4096 - *p) >> 5;
        }
        while self.range < TOP {
            self.range <<= 8;
            self.code = self.code << 8 | self.next();
        }
        v
    }
    fn raw(&mut self, n: u32, _: u32) -> u32 {
        let mut v = 0;
        for _ in 0..n {
            self.range >>= 1;
            let one = self.code >= self.range;
            if one {
                self.code -= self.range;
            }
            v = v << 1 | one as u32;
            while self.range < TOP {
                self.range <<= 8;
                self.code = self.code << 8 | self.next();
            }
        }
        v
    }
}

/// Whole numbers, small ones in few bits.
struct Int {
    zero: Bit,
    minus: Bit,
    long: [Bit; 20],
    high: [[Bit; 4]; 20],
}

impl Int {
    const NEW: Int = Int { zero: EVEN, minus: EVEN, long: [EVEN; 20], high: [[EVEN; 4]; 20] };
    /// up to about a million either way
    fn code(&mut self, c: &mut impl Coder, v: i32) -> i32 {
        if !c.bit(&mut self.zero, v != 0) {
            return 0;
        }
        let minus = c.bit(&mut self.minus, v < 0);
        let a = v.unsigned_abs().clamp(1, (1 << 20) - 1);
        // its length, the two bits after the first by habit, the rest plain
        let len = 31 - a.leading_zeros();
        let mut n = 0;
        while n < 19 && c.bit(&mut self.long[n as usize], n < len) {
            n += 1;
        }
        let mut r = 1u32;
        for k in 0..n.min(2) {
            let at = if k == 0 { 0 } else { 1 + (r & 1) as usize };
            r = r << 1 | c.bit(&mut self.high[n as usize][at], a >> (n - 1 - k) & 1 == 1) as u32;
        }
        if n > 2 {
            r = r << (n - 2) | c.raw(n - 2, a & ((1 << (n - 2)) - 1));
        }
        if minus { -(r as i32) } else { r as i32 }
    }
}

/// One of `1 << bits` symbols.
fn symbol(c: &mut impl Coder, tree: &mut [Bit], bits: u32, v: u8) -> u8 {
    let mut at = 1usize;
    for k in (0..bits).rev() {
        at = at << 1 | c.bit(&mut tree[at], v >> k & 1 == 1) as usize;
    }
    (at - (1 << bits)) as u8
}

/// Heights as the difference `d` to the generated landscape.
fn heights(c: &mut impl Coder, n: usize, d: &mut [i32]) {
    let w = n + 1;
    let mut models = [Int::NEW; 4];
    let mut err = vec![0i32; w];
    for j in 0..w {
        let mut last = 0;
        for i in 0..w {
            let g = |a: usize, b: usize| if i >= a && j >= b { d[(j - b) * w + i - a] } else { 0 };
            let (l, u, q) = (g(1, 0), g(0, 1), g(1, 1));
            let guess = if q >= l.max(u) { l.min(u) } else if q <= l.min(u) { l.max(u) } else { l + u - q };
            let near = last + err[i];
            let m = &mut models[match near { 0 => 0, 1..=3 => 1, 4..=16 => 2, _ => 3 }];
            let e = m.code(c, d[j * w + i] - guess);
            // no file gets it out of range
            d[j * w + i] = (guess + e).clamp(-40_000, 40_000);
            last = e.abs().min(1000);
            err[i] = last;
        }
    }
}

fn paints(c: &mut impl Coder, w: usize, base: &[u8], p: &mut [u8]) {
    let mut same = [EVEN; 4];
    let mut trees = [[EVEN; 8]; 8];
    for j in 0..w {
        for i in 0..w {
            let k = j * w + i;
            let left = i > 0 && p[k - 1] != base[k - 1];
            let up = j > 0 && p[k - w] != base[k - w];
            if c.bit(&mut same[left as usize + 2 * up as usize], p[k] != base[k]) {
                let near = if left { p[k - 1] } else if up { p[k - w] } else { 7 };
                p[k] = symbol(c, &mut trees[near as usize & 7], 3, p[k]);
            } else {
                p[k] = base[k];
            }
        }
    }
}

fn object(c: &mut impl Coder, m: &mut ObjModel, was: &[Obj; 256], prev: &Obj, o: &Obj) -> Obj {
    let kind = symbol(c, &mut m.kind, 8, o.kind);
    let w = was[kind as usize];
    let mut r = Obj { kind, ..w };
    r.x = prev.x.wrapping_add(m.n[0].code(c, o.x.wrapping_sub(prev.x)));
    r.z = prev.z.wrapping_add(m.n[1].code(c, o.z.wrapping_sub(prev.z)));
    r.yaw = (m.n[2].code(c, o.yaw as i32 - w.yaw as i32) + w.yaw as i32) as u16;
    if c.bit(&mut m.same[0], (o.y, o.ground) != (w.y, w.ground)) {
        r.ground = c.bit(&mut m.ground, o.ground);
        r.y = m.n[3].code(c, o.y);
    }
    if c.bit(&mut m.same[1], o.size != w.size) {
        for k in 0..3 {
            r.size[k] = (m.n[4 + k].code(c, o.size[k] as i32 - w.size[k] as i32) + w.size[k] as i32) as u16;
        }
    }
    if c.bit(&mut m.same[2], (o.style, o.color, o.n) != (w.style, w.color, w.n)) {
        r.style = c.raw(8, o.style as u32) as u8;
        r.color = c.raw(8, o.color as u32) as u8;
        r.n = c.raw(8, o.n as u32) as u8;
    }
    r
}

struct ObjModel {
    kind: [Bit; 256],
    n: [Int; 7],
    same: [Bit; 3],
    ground: Bit,
}

fn objects(c: &mut impl Coder, list: &mut [Obj]) {
    let mut m = ObjModel { kind: [EVEN; 256], n: [Int::NEW; 7], same: [EVEN; 3], ground: EVEN };
    let mut was = [Obj { ground: true, ..Default::default() }; 256];
    let mut prev = Obj::default();
    for o in list {
        *o = object(c, &mut m, &was, &prev, o);
        was[o.kind as usize] = *o;
        prev = *o;
    }
}

fn picture(c: &mut impl Coder, p: &mut [u8]) {
    let mut m = [Int::NEW; 9];
    let row = picture::W * 3;
    let mut near = [0i32; 3];
    for k in 0..p.len() {
        let g = |d: usize, ok: bool| if ok { (p[k - d] >> 2) as i32 } else { 0 };
        let (x, y) = (k % row >= 3, k >= row);
        let (l, u, q) = (g(3, x), g(row, y), g(row + 3, x && y));
        let guess = if !y { l } else if !x { u } else if q >= l.max(u) { l.min(u) } else if q <= l.min(u) { l.max(u) } else { l + u - q };
        // the colours mostly change together
        let ch = k % 3;
        let guess = if ch > 0 { (guess + near[ch - 1]).clamp(0, 63) } else { guess };
        let base = if ch > 0 { guess - near[ch - 1] } else { guess };
        let ctx = ch * 3 + (near[ch].abs().min(4) as usize + 1) / 2;
        let e = m[ctx.min(8)].code(c, (p[k] >> 2) as i32 - guess);
        let v = (guess + e).clamp(0, 63);
        near[ch] = v - base;
        p[k] = (v << 2 | v >> 4) as u8;
    }
}

// ---- the file ----

fn crc(b: &[u8]) -> u32 {
    !b.iter().fold(!0u32, |c, &v| (0..8).fold(c ^ v as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xedb8_8320 } else { c >> 1 }))
}

const S_META: u8 = 1;
const S_RULES: u8 = 2;
const S_HEIGHTS: u8 = 3;
const S_PAINT: u8 = 4;
const S_OBJECTS: u8 = 5;
const S_SPOTS: u8 = 6;
const S_PICTURE: u8 = 7;

fn rules_bytes(r: &Rules, o: &mut Vec<u8>) {
    o.extend([r.mode, r.laps, r.kills, r.bots, r.level, r.guns, r.wind, r.tod, r.boom]);
    o.extend(r.limit.to_le_bytes());
    o.extend(r.aircraft.to_le_bytes());
    r.times.iter().for_each(|t| o.extend(t.to_le_bytes()));
    o.push(r.extra.len() as u8);
    for e in &r.extra {
        o.push(e.0);
        o.extend(e.1.to_le_bytes());
    }
}

fn spots_bytes(m: &Map, o: &mut Vec<u8>) {
    let pad: Vec<Spot> = m.pad.into_iter().collect();
    for l in [&pad, &m.gates, &m.spawns, &m.targets, &m.route] {
        o.push(l.len() as u8);
        for s in l {
            o.extend(&s.x.to_le_bytes()[..3]);
            o.extend(&s.z.to_le_bytes()[..3]);
            o.extend((s.y as u16).to_le_bytes());
            o.extend(s.yaw.to_le_bytes());
            o.push(s.kind);
        }
    }
}

/// The map as a file. `share` leaves out the picture and, as always, the
/// pilot's name is only in it if there is one in the map.
pub fn write(m: &Map, share: bool) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    out.push(VERSION);
    let mut section = |tag: u8, b: Vec<u8>| {
        out.push(tag);
        out.extend((b.len() as u32).to_le_bytes());
        out.extend(b);
    };
    let mut b = vec![m.size, m.spec.land, m.spec.rough, m.spec.sea, m.spec.green];
    b.extend(m.spec.seed.to_le_bytes());
    b.push(m.water.is_some() as u8);
    b.extend(m.water.unwrap_or(0).to_le_bytes());
    for s in [&m.name, &m.author, &m.about] {
        b.extend((s.len() as u16).to_le_bytes());
        b.extend(s.as_bytes());
    }
    section(S_META, b);
    let mut b = Vec::new();
    rules_bytes(&m.rules, &mut b);
    section(S_RULES, b);
    let base = generate::base(m.size, m.spec);
    if m.h != base.h {
        let mut d: Vec<i32> = m.h.iter().zip(&base.h).map(|(a, b)| *a as i32 - *b as i32).collect();
        let mut c = Enc::new();
        heights(&mut c, m.n(), &mut d);
        section(S_HEIGHTS, c.done());
    }
    if m.paint != base.paint {
        let mut p = m.paint.clone();
        let mut c = Enc::new();
        paints(&mut c, 2 * m.n() + 1, &base.paint, &mut p);
        section(S_PAINT, c.done());
    }
    if !m.objects.is_empty() {
        let mut c = Enc::new();
        objects(&mut c, &mut m.objects.clone());
        let mut b = (m.objects.len() as u16).to_le_bytes().to_vec();
        b.extend(c.done());
        section(S_OBJECTS, b);
    }
    let mut b = Vec::new();
    spots_bytes(m, &mut b);
    section(S_SPOTS, b);
    if !share && m.picture.len() == picture::BYTES {
        let mut c = Enc::new();
        picture(&mut c, &mut m.picture.clone());
        section(S_PICTURE, c.done());
    }
    let sum = crc(&out);
    out.extend(sum.to_le_bytes());
    out
}

/// Bytes of a section, front to back; `None` once they run out.
struct Cut<'a>(&'a [u8]);

impl<'a> Cut<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    fn arr<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.arr::<1>()?[0])
    }
    fn u16(&mut self) -> Option<u16> {
        self.arr().map(u16::from_le_bytes)
    }
    fn u32(&mut self) -> Option<u32> {
        self.arr().map(u32::from_le_bytes)
    }
    fn i24(&mut self) -> Option<i32> {
        let b: [u8; 3] = self.arr()?;
        Some(i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8)
    }
    fn text(&mut self) -> Option<String> {
        let n = self.u16()? as usize;
        Some(String::from_utf8_lossy(self.take(n)?).into_owned())
    }
}

fn read_rules(b: &[u8]) -> Option<Rules> {
    let mut c = Cut(b);
    let [mode, laps, kills, bots, level, guns, wind, tod, boom] = c.arr()?;
    let (limit, aircraft) = (c.u16()?, c.u32()?);
    let times = [c.u16()?, c.u16()?, c.u16()?];
    let n = c.u8()? as usize;
    let mut extra = Vec::new();
    for _ in 0..n.min(MAX_EXTRA) {
        extra.push((c.u8()?, c.u32()? as i32));
    }
    Some(Rules { mode, laps, limit, kills, bots, level, aircraft, guns, wind, tod, boom, times, extra })
}

fn read_spots(m: &mut Map, b: &[u8]) -> Option<()> {
    let mut c = Cut(b);
    let mut lists: [Vec<Spot>; 5] = Default::default();
    for (l, max) in lists.iter_mut().zip([1, MAX_GATES, MAX_SPAWNS, MAX_TARGETS, MAX_ROUTE]) {
        for k in 0..c.u8()? as usize {
            let s = Spot { x: c.i24()?, z: c.i24()?, y: c.u16()? as i32, yaw: c.u16()?, kind: c.u8()? };
            if k < max {
                l.push(s);
            }
        }
    }
    let pad;
    [pad, m.gates, m.spawns, m.targets, m.route] = lists;
    m.pad = pad.first().copied();
    Some(())
}

/// Reads a file and puts every number in it into its range. With the map come
/// notes on what had to be left out.
pub fn read(b: &[u8]) -> Result<(Map, Vec<String>), Error> {
    let (m, notes) = parse(b)?;
    // (some room, for things may get finer in a later version)
    if crate::places::custom::more_than(&m, MAX_TRIS + MAX_TRIS / 4) {
        return Err(Error::TooMuch);
    }
    Ok((m, notes))
}

/// The same without a look at what it costs to draw.
fn parse(b: &[u8]) -> Result<(Map, Vec<String>), Error> {
    if b.len() < 6 || &b[..5] != MAGIC {
        return Err(Error::NotOurs);
    }
    if b.len() > MAX_FILE {
        return Err(Error::TooBig);
    }
    if b[5] > VERSION {
        return Err(Error::Newer);
    }
    let (body, sum) = b.split_at_checked(b.len().wrapping_sub(4)).filter(|s| s.0.len() >= 6).ok_or(Error::Damaged)?;
    if crc(body) != u32::from_le_bytes(sum.try_into().unwrap()) {
        return Err(Error::Damaged);
    }
    sections(&body[6..]).ok_or(Error::Damaged)
}

fn sections(b: &[u8]) -> Option<(Map, Vec<String>)> {
    let mut found: [Option<&[u8]>; 8] = [None; 8];
    let mut notes = Vec::new();
    let mut c = Cut(b);
    while !c.0.is_empty() {
        let (tag, n) = (c.u8()? as usize, c.u32()? as usize);
        let data = c.take(n)?;
        match found.get_mut(tag).filter(|_| tag > 0) {
            // twice the same is nothing this game writes
            Some(f) => f.replace(data).is_none().then_some(())?,
            None if notes.is_empty() => notes.push("SOMETHING FROM A NEWER VERSION WAS LEFT OUT".to_string()),
            None => {}
        }
    }
    let mut c = Cut(found[S_META as usize]?);
    let [size, land, rough, sea, green] = c.arr()?;
    let seed = c.u32()?;
    if size as usize >= SIDES.len() || land as usize >= generate::LANDS.len() || rough > 100 || sea > 16 || green > 100 {
        return None;
    }
    let (wet, water) = (c.u8()? != 0, c.u16()? as i16);
    let (name, author, about) = (c.text()?, c.text()?, c.text()?);
    let rules = read_rules(found[S_RULES as usize]?)?;
    let spec = Spec { land, rough, sea, seed, green };
    let count = match found[S_OBJECTS as usize] {
        Some(b) => u16::from_le_bytes(b.get(..2)?.try_into().unwrap()) as usize,
        None => 0,
    };
    if count > MAX_OBJECTS {
        return None;
    }
    let base = generate::base(size, spec);
    let mut m = Map {
        name, author, about, size, spec, rules,
        h: base.h.clone(),
        paint: base.paint.clone(),
        water: wet.then_some(water),
        objects: vec![Obj::default(); count],
        pad: None,
        gates: Vec::new(),
        spawns: Vec::new(),
        targets: Vec::new(),
        route: Vec::new(),
        picture: Vec::new(),
    };
    if let Some(b) = found[S_HEIGHTS as usize] {
        let mut d = vec![0i32; m.h.len()];
        let mut c = Dec::new(b);
        heights(&mut c, m.n(), &mut d);
        if c.short() {
            return None;
        }
        let (lo, hi) = ((LOW / UNIT) as i32, (HIGH / UNIT) as i32);
        for (h, d) in m.h.iter_mut().zip(d) {
            *h = (*h as i32 + d).clamp(lo, hi) as i16;
        }
    }
    if let Some(b) = found[S_PAINT as usize] {
        let mut c = Dec::new(b);
        paints(&mut c, 2 * m.n() + 1, &base.paint, &mut m.paint);
        if c.short() {
            return None;
        }
    }
    if let Some(b) = found[S_OBJECTS as usize] {
        let mut c = Dec::new(&b[2..]);
        objects(&mut c, &mut m.objects);
        if c.short() {
            return None;
        }
    }
    read_spots(&mut m, found[S_SPOTS as usize]?)?;
    if let Some(b) = found[S_PICTURE as usize] {
        m.picture = vec![0; picture::BYTES];
        let mut c = Dec::new(b);
        picture(&mut c, &mut m.picture);
        if c.short() {
            return None;
        }
    }
    let unknown = m.tidy();
    if unknown > 0 {
        notes.push(format!("{unknown} OBJECTS THIS VERSION DOES NOT KNOW WERE LEFT OUT"));
    }
    if m.rules.mode as usize >= crate::custom::MODES.len() {
        notes.push("A GAME MODE THIS VERSION DOES NOT KNOW: PLAYED AS FREESTYLE".into());
        m.rules.mode = crate::custom::FREESTYLE;
    }
    Some((m, notes))
}

/// Names the records flown on a map: everything that matters to a run, but
/// not what the map is called, who made it or which times earn a medal.
pub fn hash(m: &Map) -> u64 {
    let mut b = vec![m.size];
    b.extend(m.water.unwrap_or(i16::MIN).to_le_bytes());
    let mut rules = m.rules.clone();
    rules.times = [0; 3];
    // the hour changes the view, not the run
    rules.tod = 0;
    rules.boom = 0;
    rules_bytes(&rules, &mut b);
    spots_bytes(m, &mut b);
    for o in &m.objects {
        b.push(o.kind);
        [o.x, o.y, o.z].iter().for_each(|v| b.extend(v.to_le_bytes()));
        [o.ground as u16, o.yaw, o.size[0], o.size[1], o.size[2]].iter().for_each(|v| b.extend(v.to_le_bytes()));
        b.extend([o.style, o.color, o.n]);
    }
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut eat = |v: u8| h = (h ^ v as u64).wrapping_mul(0x0100_0000_01b3);
    b.iter().for_each(|&v| eat(v));
    m.h.iter().for_each(|v| v.to_le_bytes().iter().for_each(|&v| eat(v)));
    m.paint.iter().for_each(|&v| eat(v));
    h ^ h >> 29
}

// ---- share codes ----

const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

pub fn to_text(b: &[u8]) -> String {
    let mut s = String::with_capacity(b.len() * 4 / 3 + 4);
    for c in b.chunks(3) {
        let v = (0..3).fold(0u32, |v, k| v << 8 | c.get(k).copied().unwrap_or(0) as u32);
        (0..=c.len()).for_each(|k| s.push(ABC[(v >> (18 - 6 * k) & 63) as usize] as char));
    }
    s
}

pub fn from_text(s: &str) -> Option<Vec<u8>> {
    let (mut v, mut bits) = (0u32, 0);
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    for c in s.bytes().filter(|c| !c.is_ascii_whitespace()) {
        v = v << 6 | ABC.iter().position(|a| *a == c)? as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((v >> bits) as u8);
        }
    }
    Some(out)
}

/// The map as text to paste somewhere; `None` if that would be too long.
pub fn code(m: &Map) -> Option<String> {
    let s = format!("{CODE}{}", to_text(&write(m, true)));
    (s.len() <= MAX_CODE).then_some(s)
}

pub fn read_code(s: &str) -> Result<(Map, Vec<String>), Error> {
    read(&bytes_of(s)?)
}

fn bytes_of(s: &str) -> Result<Vec<u8>, Error> {
    let s = s.trim().trim_matches(['"', '`', '\'']);
    let s = s.strip_prefix(CODE).ok_or(Error::NotOurs)?;
    if s.len() > MAX_CODE {
        return Err(Error::TooBig);
    }
    from_text(s).ok_or(Error::Damaged)
}

#[cfg(test)]
pub mod tests {
    use super::super::kit;
    use super::*;

    // (maps thrown together at random have more on them than is allowed)
    fn read(b: &[u8]) -> Result<(Map, Vec<String>), Error> {
        parse(b)
    }

    fn read_code(s: &str) -> Result<(Map, Vec<String>), Error> {
        parse(&bytes_of(s)?)
    }

    #[test]
    fn nobody_sends_more_than_can_be_drawn() {
        let mut m = Map::new(0, Spec { land: 0, rough: 0, sea: 0, seed: 1, green: 0 });
        m.objects = (0..MAX_OBJECTS).map(|i| Obj { size: [200, 90, 360 + i as u16 / 4], ..kit::fresh(kit::HALL) }).collect();
        let t = std::time::Instant::now();
        assert_eq!(super::read(&write(&m, false)).err(), Some(Error::TooMuch));
        assert!(t.elapsed().as_secs_f32() < 2.0);
    }

    pub struct Dice(pub u64);
    impl Dice {
        pub fn next(&mut self) -> u32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 20) as u32
        }
        pub fn to(&mut self, n: usize) -> usize {
            self.next() as usize % n.max(1)
        }
        pub fn span(&mut self, a: i32, b: i32) -> i32 {
            a + (self.next() as i64 % (b - a + 1) as i64) as i32
        }
    }

    /// A map with something of everything in it.
    pub fn any(d: &mut Dice, size: u8) -> Map {
        let spec = Spec { land: d.to(6) as u8, rough: d.to(101) as u8, sea: d.to(17) as u8, seed: d.next(), green: d.to(101) as u8 };
        let mut m = Map::new(size, spec);
        m.name = format!("Map {}", d.to(1000));
        m.about = "Über den Fluß; 3 laps!".into();
        let edge = (m.half() * 100.0) as i32;
        for _ in 0..d.to(200) {
            let k = &kit::KINDS[d.to(kit::KINDS.len())];
            let o = Obj {
                kind: k.id,
                x: d.span(-edge, edge),
                y: d.span(-500, 9000),
                z: d.span(-edge, edge),
                ground: d.to(4) > 0,
                yaw: d.to(3600) as u16,
                size: std::array::from_fn(|i| d.span(k.min[i] as i32, k.max[i] as i32) as u16),
                style: d.to(k.styles.len()) as u8,
                color: d.to(16) as u8,
                n: d.span(k.count.1 as i32, k.count.2 as i32) as u8,
            };
            m.objects.push(o);
        }
        let mut spot = |kind: u8| Spot { x: d.span(500 - edge, edge - 500), y: d.span(0, 20_000), z: d.span(500 - edge, edge - 500), yaw: d.to(3600) as u16, kind };
        m.pad = Some(spot(0));
        m.gates = (0..14).map(|k| spot(GATES[k % 5].0)).collect();
        m.targets = (0..5).map(|_| spot(20)).collect();
        m.spawns = (0..3).map(|_| spot(0)).collect();
        m.rules.extra = vec![(3, -77_000)];
        for _ in 0..3 {
            let (n, at) = (m.h.len(), d.to(m.h.len()));
            for k in 0..400 {
                m.h[(at + k) % n] = m.h[(at + k) % n].saturating_add(d.span(-40, 60) as i16);
            }
            let (n, at) = (m.paint.len(), d.to(m.paint.len()));
            (0..900).for_each(|k| m.paint[(at + k) % n] = (k / 130) as u8);
        }
        m.picture = (0..picture::BYTES).map(|k| picture::level((k / 200 + d.to(9)) as u8)).collect();
        m.tidy();
        m
    }

    #[test]
    fn files_come_back_the_same() {
        let mut d = Dice(7);
        for k in 0..36 {
            let m = any(&mut d, (k % 2) as u8);
            let b = write(&m, false);
            let (r, notes) = read(&b).unwrap();
            assert!(r == m && notes.is_empty(), "map {k}: {notes:?}");
            assert_eq!(hash(&r), hash(&m));
            assert_eq!(write(&r, false), b);
            assert!(b.len() < 500_000, "{} bytes", b.len());
            if let Some(c) = code(&m) {
                let (r, _) = read_code(&format!("  {c}\n")).unwrap();
                assert_eq!(hash(&r), hash(&m));
                assert!(r.picture.is_empty());
            }
        }
    }

    #[test]
    fn a_new_map_is_a_small_file() {
        for size in 0..2 {
            for land in 0..6 {
                let m = Map::new(size, Spec { land, rough: 50, sea: 8 * (land == 3) as u8, seed: 5, green: 50 });
                let b = write(&m, true);
                assert!(b.len() < 12_000 && code(&m).is_some(), "size {size} land {land}: {} bytes, {} plants", b.len(), m.objects.len());
            }
        }
    }

    #[test]
    fn names_do_not_change_the_hash_but_walls_do() {
        let m = any(&mut Dice(3), 0);
        let mut n = m.clone();
        (n.name, n.author, n.about) = ("A".into(), "B".into(), "C".into());
        n.picture.clear();
        n.rules.times = [100, 200, 300];
        assert_eq!(hash(&m), hash(&n));
        n.objects[0].yaw ^= 1;
        assert_ne!(hash(&m), hash(&n));
        let mut n = m.clone();
        n.h[77] += 1;
        assert_ne!(hash(&m), hash(&n));
        let mut n = m.clone();
        n.rules.laps += 1;
        assert_ne!(hash(&m), hash(&n));
    }

    #[test]
    fn wrong_files_are_refused_politely() {
        let m = any(&mut Dice(5), 0);
        let b = write(&m, false);
        assert_eq!(read(b"PK\x03\x04nonsense").err(), Some(Error::NotOurs));
        assert_eq!(read(&[]).err(), Some(Error::NotOurs));
        let mut n = b.clone();
        n[5] = VERSION + 1;
        assert_eq!(read(&n).err(), Some(Error::Newer));
        assert_eq!(read(&b[..b.len() - 1]).err(), Some(Error::Damaged));
        let mut n = b.clone();
        n[200] ^= 4;
        assert_eq!(read(&n).err(), Some(Error::Damaged));
        let mut n = b.clone();
        n.resize(MAX_FILE + 1, 0);
        assert_eq!(read(&n).err(), Some(Error::TooBig));
        assert_eq!(read_code("hello").err(), Some(Error::NotOurs));
        assert_eq!(read_code("BOSCO1-%%%").err(), Some(Error::Damaged));
        // an object of a later version, and a section of one
        let mut n = m.clone();
        n.objects.push(Obj { kind: 200, ..n.objects[0] });
        let (r, notes) = read(&write(&n, false)).unwrap();
        assert_eq!((r.objects.len(), notes.len()), (m.objects.len(), 1));
        let mut n = b[..b.len() - 4].to_vec();
        n.extend([99, 3, 0, 0, 0, 1, 2, 3]);
        n.extend(crc(&n).to_le_bytes());
        let (r, notes) = read(&n).unwrap();
        assert!(r == m && notes.len() == 1);
    }

    /// Everything a tidy map promises.
    fn sound(m: &Map) {
        let edge = (m.half() * 100.0) as i32;
        assert!(m.objects.len() <= MAX_OBJECTS && m.plants() <= MAX_PLANTS);
        assert!(m.name.chars().count() <= MAX_NAME && !m.name.is_empty() && m.about.chars().count() <= MAX_ABOUT);
        assert!(m.gates.len() <= MAX_GATES && m.gates.len() * m.rules.laps as usize <= MAX_CROSSINGS.max(m.gates.len()));
        assert!(m.objects.iter().all(|o| o.x.abs() <= edge && o.z.abs() <= edge && kit::kind(o.kind).is_some()));
        assert!(m.paint.iter().all(|p| (*p as usize) < PAINTS.len()));
        assert!((m.rules.mode as usize) < crate::custom::MODES.len());
        let mut n = m.clone();
        assert_eq!(n.tidy(), 0);
        assert!(n == *m, "tidying twice changes a map");
    }

    /// `FUZZ=1000000 cargo test --release fuzz` does as many files as wanted.
    #[test]
    fn fuzz_broken_files_do_no_harm() {
        let rounds: usize = std::env::var("FUZZ").ok().and_then(|v| v.parse().ok()).unwrap_or(4_000);
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        let good = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|s| {
            for t in 0..threads {
                let good = &good;
                s.spawn(move || {
                    let mut d = Dice(1000 + t as u64);
                    let seeds: Vec<Vec<u8>> = (0..4).map(|k| write(&any(&mut d, 0), k % 2 == 1)).collect();
                    for r in 0..rounds / threads {
                        let mut b = seeds[r % seeds.len()].clone();
                        b.truncate(b.len() - 4);
                        for _ in 0..1 + d.to(6) {
                            let at = d.to(b.len());
                            match d.to(12) {
                                0 => b.truncate(at),
                                1 => {
                                    let (from, n) = (d.to(b.len()), d.to(40));
                                    let some: Vec<u8> = b[from..].iter().take(n).copied().collect();
                                    b.splice(at..at, some);
                                }
                                2 => {
                                    let to = (at + d.to(60)).min(b.len());
                                    b.drain(at..to);
                                }
                                3 if at + 4 < b.len() => b[at..at + 4].copy_from_slice(&[0xff; 4]),
                                4 => b[at] = 0,
                                5 => b[at] = 0xff,
                                _ => b[at] ^= 1 << d.to(8),
                            }
                            if b.is_empty() {
                                b.push(0);
                            }
                        }
                        // the checksum of some fits, so that it isn't all that stops them
                        if d.to(20) > 0 {
                            let c = crc(&b);
                            b.extend(c.to_le_bytes());
                        }
                        if d.to(10) > 0 && b.len() > 6 {
                            b[..6].copy_from_slice(b"BOSCO\x01");
                            let n = b.len();
                            if n > 10 {
                                let c = crc(&b[..n - 4]);
                                b[n - 4..].copy_from_slice(&c.to_le_bytes());
                            }
                        }
                        if let Ok((m, _)) = read(&b) {
                            good.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            if r % 8 == 0 {
                                sound(&m);
                                let again = read(&write(&m, false)).unwrap().0;
                                assert!(again == m);
                            }
                        }
                    }
                });
            }
        });
        let good = good.into_inner();
        eprintln!("{rounds} broken files, {good} of them still a map");
        assert!(good > rounds / 50, "hardly any got past the checks: {good}");
    }

    #[test]
    fn fuzz_broken_codes_do_no_harm() {
        let mut d = Dice(99);
        let s = code(&any(&mut d, 0)).unwrap().into_bytes();
        for _ in 0..2000 {
            let mut b = s.clone();
            for _ in 0..1 + d.to(4) {
                let at = d.to(b.len());
                b[at] = d.next() as u8;
            }
            let _ = read_code(&String::from_utf8_lossy(&b));
        }
    }
}
