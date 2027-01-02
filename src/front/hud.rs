//! What a pilot of the FRONT reads: the line, supply, link and fibre, warnings,
//! marks, the choice of a drone, the map and the page at the end.
use super::*;

pub const GREEN: Color = Color::new(0.45, 1.0, 0.6, 1.0);
pub const AMBER: Color = Color::new(1.0, 0.78, 0.25, 1.0);
pub const RED: Color = Color::new(1.0, 0.45, 0.35, 1.0);
pub const GREY: Color = Color::new(0.75, 0.80, 0.86, 1.0);

pub const SIDES: [&str; 2] = ["BLUE", "ORANGE"];
/// by kind; a decoy looks like what it stands for
pub const NAMES: [&str; field::KINDS] = ["POST", "JAMMER", "GUN", "CARRIER", "TRUCK", "GUN", "CARRIER"];

/// What each drone is for, in one line.
const FOR: [&str; 4] = [
    "FAST AND LIGHT  -  LOSES ITS LINK FAR OUT, BEHIND HILLS AND NEAR JAMMERS",
    "CANNOT BE JAMMED  -  SLOWER, 600 m OF FIBRE THAT SNAGS ON CORNERS, TAKES 2 OF THE SUPPLY",
    "NO CHARGE  -  LOOK AT THINGS FOR 1 s TO MARK THEM, LAND AT HOME AND IT COSTS NOTHING",
    "HUNTS DRONES  -  ITS BLAST CATCHES THEM FROM 7 m",
];

fn lit(c: Color) -> Color {
    // (bright enough to be read against the sky)
    Color::new(c.r * 0.5 + 0.5, c.g * 0.55 + 0.45, c.b * 0.6 + 0.4, 1.0)
}

fn mid(t: &str, y: f32, size: f32, col: Color) {
    let w = measure_text(t, None, size as u16, 1.0).width;
    hud_text(t, (screen_width() - w) * 0.5, y, size, col);
}

/// The sign of a side: a circle or a triangle, so that the colour isn't needed.
fn sign(side: u8, x: f32, y: f32, r: f32) {
    let c = lit(TEAM[side as usize & 1]);
    if side == rules::BLUE {
        draw_circle(x, y, r + 1.5, Color::new(0.0, 0.0, 0.0, 0.7));
        draw_circle(x, y, r, c);
    } else {
        for (r, c) in [(r + 2.5, Color::new(0.0, 0.0, 0.0, 0.7)), (r + 0.5, c)] {
            draw_triangle(vec2(x, y - r), vec2(x + r, y + r * 0.8), vec2(x - r, y + r * 0.8), c);
        }
    }
}

/// A small picture of each kind.
fn icon(kind: u8, p: Vec2, r: f32, c: Color) {
    let k = Color::new(0.0, 0.0, 0.0, 0.6 * c.a);
    match kind {
        field::POST => {
            draw_rectangle(p.x - r, p.y - r, 2.0 * r, 2.0 * r, k);
            draw_rectangle(p.x - r + 1.0, p.y - r + 1.0, 2.0 * r - 2.0, 2.0 * r - 2.0, c);
        }
        field::JAMMER => {
            draw_circle(p.x, p.y, r * 0.45, c);
            draw_circle_lines(p.x, p.y, r, 1.5, c);
        }
        field::GUN | field::DECOY_GUN => {
            draw_line(p.x - r, p.y, p.x + r, p.y, 2.0, c);
            draw_line(p.x, p.y - r, p.x, p.y + r, 2.0, c);
        }
        field::CARRIER | field::DECOY_CARRIER => {
            draw_rectangle(p.x - r * 0.65, p.y - r, r * 1.3, 2.0 * r, c);
        }
        _ => draw_rectangle_lines(p.x - r * 0.65, p.y - r, r * 1.3, 2.0 * r, 2.0, c),
    }
}

impl FrontGame {
    /// As the map of the pilot sees it: marked now, or seen once.
    fn shows(&self, t: &Seen) -> bool {
        t.is(rules::T_ALIVE) && (t.side == self.side || t.is(rules::T_MARKED) || (t.known || !self.more()) && !field::drives(t.kind) && !t.is(rules::T_KNOWN))
    }

    /// Over the picture, in the units of the flight display.
    pub fn draw_hud(&self, mp: &NetClient, cam: &Camera3D, d: &Drone, fx: &pvp::Pvp, pad: bool) {
        let (w, h) = (screen_width(), screen_height());
        if self.field.is_none() {
            return mid(if mp.online() { "THE FRONT IS BEING SET UP" } else { "" }, h * 0.2, 22.0, GREY);
        }
        self.marks(mp, cam, d);
        fx.draw_hurt(cam, d.pos);
        self.bar(mp, h * 0.155);
        let phase = mp.moment().3;
        if self.note.2 > 0.0 {
            let c = self.note.1;
            mid(&self.note.0, h * 0.285, 24.0, Color { a: (self.note.2 * 2.0).min(1.0), ..c });
        }
        if d.crash_t > 0.0 || phase == P_RESULTS {
            return;
        }
        if !self.off {
            self.choice(mp, h * 0.70, pad);
            return;
        }
        // left of the middle what the link is worth, right of it the charge
        let y = h * 0.60;
        let blink = crate::boom::prefs().soft || (self.time * 4.0).fract() < 0.6;
        match self.have {
            Some(rules::FIBRE) => {
                let c = if self.fibre < 120 || self.corners + 2 >= rules::CORNERS { AMBER } else { WHITE };
                hud_text(&format!("FIBRE {} m", self.fibre), w * 0.5 - 205.0, y + 110.0, 22.0, c);
                hud_text(&format!("SNAGS {}/{}", self.corners, rules::CORNERS), w * 0.5 + 105.0, y + 110.0, 22.0, c);
            }
            Some(k) => {
                let l = self.percent();
                let c = if l < 20 { RED } else if l < 45 { AMBER } else { WHITE };
                hud_text(&format!("LINK {l}%"), w * 0.5 - 205.0, y + 110.0, 22.0, c);
                if self.jam.1 > 0.02 {
                    hud_text(&format!("JAM {:.0}%", self.jam.1 * 100.0), w * 0.5 + 105.0, y + 110.0, 22.0, if blink || self.jam.1 < 0.15 { RED } else { AMBER });
                }
                if l == 0 {
                    if blink {
                        mid("N O  S I G N A L", h * 0.36, 34.0, RED);
                    }
                } else if self.jam.1 > 0.15 && blink {
                    mid("J A M M I N G", h * 0.36, 30.0, RED);
                } else if l < 30 && blink {
                    mid(if k == rules::SCOUT { "WEAK LINK  -  TURN BACK" } else { "WEAK LINK" }, h * 0.36, 26.0, AMBER);
                }
            }
            None => {}
        }
        if self.lock_t > 0.0 {
            let t = (rules::LOCK_MS as f32 / 1000.0 - self.lock_t).max(0.0);
            let s = if t > 0.0 { format!("GUN AIMS AT YOU  {t:.1}") } else { "UNDER FIRE  -  TAKE COVER OR BE FAST".into() };
            mid(&s, h * 0.40, 26.0, if blink { RED } else { AMBER });
        }
        if self.hp < 100 {
            let (x, y) = (w * 0.5 - 100.0, h * 0.655);
            draw_rectangle(x - 1.0, y - 1.0, 202.0, 11.0, Color::new(0.0, 0.0, 0.0, 0.6));
            draw_rectangle(x, y, 2.0 * self.hp as f32, 9.0, if self.hp > 50 { GREEN } else if self.hp > 25 { AMBER } else { RED });
        }
    }

    /// The line between the two ends, the time, and the drones each side has.
    fn bar(&self, mp: &NetClient, y: f32) {
        let w = screen_width();
        let wide = (w * 0.36).clamp(220.0, 420.0);
        let x = (w - wide) * 0.5;
        let at = x + wide * (0.5 + 0.5 * (self.shown_line / rules::END).clamp(-1.0, 1.0));
        let (b, o) = (TEAM[0], TEAM[1]);
        draw_rectangle(x - 2.0, y - 2.0, wide + 4.0, 12.0, Color::new(0.0, 0.0, 0.0, 0.65));
        draw_rectangle(x, y, at - x, 8.0, Color { a: 0.9, ..b });
        draw_rectangle(at, y, x + wide - at, 8.0, Color { a: 0.9, ..o });
        draw_line(x + wide * 0.5, y - 3.0, x + wide * 0.5, y + 11.0, 1.5, Color::new(1.0, 1.0, 1.0, 0.5));
        draw_rectangle(at - 2.0, y - 5.0, 4.0, 18.0, WHITE);
        sign(0, x - 16.0, y + 4.0, 7.0);
        sign(1, x + wide + 16.0, y + 4.0, 7.0);
        let mine = self.side as usize & 1;
        let supply = |s: usize| (format!("{}", self.supply[s]), if self.supply[s] < 4 { RED } else { lit(TEAM[s]) });
        let (t, c) = supply(0);
        let tw = measure_text(&t, None, 20, 1.0).width;
        hud_text(&t, x - 32.0 - tw, y + 11.0, 20.0, c);
        let (t, c) = supply(1);
        hud_text(&t, x + wide + 32.0, y + 11.0, 20.0, c);
        let left = mp.start_in().unwrap_or(0.0);
        let ahead = if mine == 0 { self.line } else { -self.line };
        let text = match mp.moment().3 {
            P_WAIT => "WAITING FOR THE OTHERS".to_string(),
            P_COUNTDOWN => format!("STARTS IN {:.0}", left.max(0.0).ceil()),
            P_RESULTS => format!("ROUND OVER  -  NEXT MAP IN {:.0} s", left.max(0.0).ceil()),
            _ => {
                let s = (rules::ROUND_MS as f32 / 1000.0 + left).max(0.0) as u32;
                let how = if ahead.abs() < rules::DRAW { "EVEN".into() } else { format!("{:.0} m {}", ahead.abs(), if ahead > 0.0 { "AHEAD" } else { "BEHIND" }) };
                format!("{}:{:02}  -  YOU ARE {}  -  {how}", s / 60, s % 60, SIDES[mine])
            }
        };
        mid(&text, y + 31.0, 18.0, if matches!(mp.moment().3, P_RUNNING) { lit(TEAM[mine]) } else { Color::new(0.55, 0.9, 1.0, 1.0) });
    }

    /// Which drone it shall be, on the ground.
    fn choice(&self, mp: &NetClient, y: f32, pad: bool) {
        let w = screen_width();
        let n = if self.more() { 4 } else { 2 };
        let cell = ((w - 40.0) / 4.0).min(168.0);
        let (x, bw) = (w * 0.5 - cell * n as f32 * 0.5, measure_text(FOR[1], None, if w < 720.0 { 12 } else { 15 }, 1.0).width.max(cell * 4.0) + 12.0);
        draw_rectangle((w - bw) * 0.5, y - 26.0, bw, 74.0, Color::new(0.04, 0.05, 0.07, 0.72));
        for (i, n) in rules::DRONES.iter().enumerate().take(n) {
            let on = self.want == i as u8;
            let cx = x + cell * i as f32;
            if on {
                draw_rectangle(cx + 2.0, y - 22.0, cell - 4.0, 32.0, Color::new(0.45, 1.0, 0.6, 0.22));
                draw_rectangle_lines(cx + 2.0, y - 22.0, cell - 4.0, 32.0, 2.0, GREEN);
            }
            let t = if pad { n.to_string() } else { format!("{} {n}", i + 1) };
            let size = if cell < 130.0 { 14.0 } else { 18.0 };
            let tw = measure_text(&t, None, size as u16, 1.0).width;
            hud_text(&t, cx + (cell - tw) * 0.5, y, size, if on { WHITE } else { GREY });
        }
        let size = if w < 720.0 { 12.0 } else { 15.0 };
        mid(FOR[self.want as usize & 3], y + 26.0, size, GREY);
        let how = touch::say("TAP THE BLAST BUTTON FOR ANOTHER DRONE", if pad { "ROLL STICK OR BLAST BUTTON: ANOTHER DRONE" } else { if n == 4 { "1 2 3 4: ANOTHER DRONE" } else { "1 2: ANOTHER DRONE" } });
        mid(how, y + 43.0, size, GREY);
        let (t, c) = if self.have == Some(self.want) {
            if mp.moment().3 == P_RUNNING { ("READY  -  TAKE OFF", GREEN) } else { ("READY", GREEN) }
        } else if self.why == rules::GO_EMPTY && self.asked.is_some() {
            ("NO DRONES LEFT  -  THE NEXT ONES ARE ON THEIR WAY", AMBER)
        } else {
            ("THE NEXT DRONE IS MADE READY", AMBER)
        };
        mid(t, y - 36.0, 22.0, c);
    }

    /// Marked things in the picture, and where the line is for who looks away.
    fn marks(&self, mp: &NetClient, cam: &Camera3D, d: &Drone) {
        let view = cam.matrix();
        let (w, h) = (screen_width(), screen_height());
        let on = |p: Vec3| {
            let c = view * p.extend(1.0);
            (c.w > 0.1).then(|| vec2((c.x / c.w + 1.0) * 0.5 * w, (1.0 - c.y / c.w) * 0.5 * h)).filter(|p| p.x > 0.0 && p.x < w && p.y > 0.0 && p.y < h)
        };
        for t in self.things.iter().filter(|t| t.side != self.side && t.is(rules::T_ALIVE) && t.is(rules::T_MARKED)) {
            let Some(p) = on(t.at + Vec3::Y * 1.3) else { continue };
            let dist = t.at.distance(d.pos);
            let decoy = t.is(rules::T_KNOWN);
            let c = if decoy { GREY } else { AMBER };
            // four corners around it
            let r = (900.0 / dist.max(8.0)).clamp(9.0, 60.0);
            for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let q = p + vec2(sx, sy) * r;
                draw_line(q.x, q.y, q.x - sx * r * 0.5, q.y, 2.0, c);
                draw_line(q.x, q.y, q.x, q.y - sy * r * 0.5, 2.0, c);
            }
            let text = format!("{} {dist:.0}m", if decoy { "DECOY" } else { NAMES[t.kind as usize] });
            let tw = measure_text(&text, None, 15, 1.0).width;
            hud_text(&text, p.x - tw * 0.5, p.y - r - 5.0, 15.0, c);
        }
        // what the enemy flies nearby
        for t in mp.mini.scores.iter().filter(|t| t.side != self.side) {
            let Some(n) = mp.peers.get(&t.id).and_then(|p| p.now).filter(|n| n.flags & (F_CRASHED | F_ON_PAD) == 0 && n.pos.distance(d.pos) < 90.0) else { continue };
            if let Some(p) = on(n.pos) {
                draw_circle_lines(p.x, p.y, 13.0, 2.0, RED);
            }
        }
    }

    /// The field with the own end below, instead of the map of the gates.
    pub fn draw_map(&self, mp: &NetClient, x0: f32, y0: f32, size: f32, pos: Vec3, fwd: Vec3) -> bool {
        let Some(f) = &self.field else { return false };
        draw_rectangle(x0, y0, size, size, Color::new(0.04, 0.05, 0.07, 0.66));
        let flip = if self.side == rules::BLUE { 1.0 } else { -1.0 };
        let k = size / 330.0;
        let to = |p: Vec3| {
            let [u, v] = f.from_map(p.x, p.z);
            vec2((x0 + size * 0.5 + v * flip * k).clamp(x0 + 4.0, x0 + size - 4.0), (y0 + size * 0.5 - u * flip * k).clamp(y0 + 4.0, y0 + size - 4.0))
        };
        // ground that each side holds
        let y = y0 + size * 0.5 - self.shown_line * flip * k;
        let (up, down) = if self.side == rules::BLUE { (TEAM[1], TEAM[0]) } else { (TEAM[0], TEAM[1]) };
        draw_rectangle(x0, y0, size, y - y0, Color { a: 0.13, ..up });
        draw_rectangle(x0, y, size, y0 + size - y, Color { a: 0.16, ..down });
        draw_line(x0, y, x0 + size, y, 2.0, Color::new(1.0, 1.0, 1.0, 0.85));
        for w in &f.ways {
            for p in w.pts.windows(2) {
                let (a, b) = (to(p[0].into()), to(p[1].into()));
                draw_line(a.x, a.y, b.x, b.y, 1.0, Color::new(1.0, 1.0, 1.0, 0.13));
            }
        }
        for t in self.things.iter().filter(|t| self.shows(t)) {
            let own = t.side == self.side;
            let now = own || t.is(rules::T_MARKED);
            let c = Color { a: if now { 1.0 } else { 0.45 }, ..lit(TEAM[t.side as usize & 1]) };
            let p = to(t.at);
            if t.kind == field::JAMMER && !own {
                draw_circle_lines(p.x, p.y, rules::JAM_R * k, 1.0, Color { a: 0.5, ..c });
            }
            // the own decoys are only for the others
            if !(own && matches!(t.kind, field::DECOY_GUN | field::DECOY_CARRIER)) {
                icon(t.kind, p, 4.0, c);
            }
        }
        for t in mp.mini.scores.iter().filter(|t| t.side == self.side && t.id != mp.id) {
            if let Some(n) = mp.peers.get(&t.id).and_then(|p| p.now).filter(|n| n.flags & (F_CRASHED | F_ON_PAD) == 0) {
                let p = to(n.pos);
                draw_circle(p.x, p.y, 2.5, lit(TEAM[self.side as usize & 1]));
            }
        }
        let (p, q) = (to(pos), to(pos + fwd.with_y(0.0).normalize_or(Vec3::NEG_Z) * 20.0));
        let n = (q - p).normalize_or(vec2(0.0, -1.0));
        draw_triangle(p + n * 8.0, p - n * 4.0 + n.perp() * 5.0, p - n * 4.0 - n.perp() * 5.0, GREEN);
        draw_rectangle_lines(x0, y0, size, size, 1.5, Color::new(1.0, 1.0, 1.0, 0.35));
        true
    }

    /// Who won and by what, both sides' pilots, and the vote; in the units of
    /// the menus.
    pub fn draw_results(&self, mp: &NetClient) {
        if !mp.online() || mp.moment().3 != P_RESULTS {
            return;
        }
        let rows = 7;
        let (sw, sh) = (screen_width(), screen_height());
        let w = 640.0f32.min(sw - 16.0);
        let vote = mp.vote.as_ref();
        let h = 142.0 + rows as f32 * 20.0 + if vote.is_some() { 92.0 } else { 0.0 };
        let pics = if vote.is_some() { crate::maps::vote_height(w, 3, sh - 190.0 - h) } else { 0.0 };
        let h = h + pics;
        let (x, y) = ((sw - w) * 0.5, ((sh - h) * 0.5).max(4.0));
        let edge = match self.won { 1 => lit(TEAM[0]), 2 => lit(TEAM[1]), _ => GREY };
        draw_rectangle(x, y, w, h, Color::new(0.04, 0.06, 0.09, 0.92));
        draw_rectangle_lines(x, y, w, h, 2.0, edge);
        let mine = self.side as usize & 1;
        let title = match self.won {
            1 | 2 => format!("{} HOLDS THE FRONT", SIDES[self.won as usize - 1]),
            _ => "NOBODY GAINED GROUND".into(),
        };
        let tx = if matches!(self.won, 1 | 2) {
            sign(self.won - 1, x + 26.0, y + 24.0, 9.0);
            44.0
        } else {
            16.0
        };
        draw_text(&title, x + tx, y + 32.0, 26.0, edge);
        let you = if self.won == 3 || self.won == 0 { "DRAW" } else if self.won as usize - 1 == mine { "YOUR SIDE WON" } else { "YOUR SIDE LOST" };
        let yw = measure_text(you, None, 18, 1.0).width;
        draw_text(you, x + w - 16.0 - yw, y + 31.0, 18.0, if self.won as usize == mine + 1 { GREEN } else { GREY });
        // where the line ended
        let (bx, by, bw) = (x + 16.0, y + 48.0, w - 32.0);
        let at = bx + bw * (0.5 + 0.5 * (self.line / rules::END).clamp(-1.0, 1.0));
        draw_rectangle(bx, by, at - bx, 10.0, TEAM[0]);
        draw_rectangle(at, by, bx + bw - at, 10.0, TEAM[1]);
        draw_rectangle(at - 2.0, by - 4.0, 4.0, 18.0, WHITE);
        for side in 0..2usize {
            let cx = x + 16.0 + side as f32 * (w * 0.5);
            let c = lit(TEAM[side]);
            sign(side as u8, cx + 8.0, y + 84.0, 6.0);
            draw_text(&format!("{}   PUSHED {} m", SIDES[side], self.pushed[side]), cx + 22.0, y + 90.0, 18.0, c);
            draw_text("POINTS  HITS", cx + w * 0.5 - 118.0, y + 108.0, 12.0, GREY);
            let list: Vec<&Tally> = mp.mini.scores.iter().filter(|t| t.side as usize == side).collect();
            let own = list.iter().position(|t| t.id == mp.id);
            for i in 0..rows.min(list.len()) {
                // the last row is ours if we are further down
                let i2 = if i == rows - 1 { own.filter(|o| *o > i).unwrap_or(i) } else { i };
                let t = list[i2];
                let ry = y + 126.0 + i as f32 * 20.0;
                let me = t.id == mp.id;
                let bot = mp.level_of(t.id).is_some();
                let c = if me { GREEN } else if bot { Color::new(1.0, 0.84, 0.55, 0.88) } else { WHITE };
                let name: String = format!("{}. {}", i2 + 1, mp.name_of(t.id)).chars().take(22).collect();
                draw_text(&name, cx, ry, 16.0, c);
                draw_text(&t.score.to_string(), cx + w * 0.5 - 112.0, ry, 16.0, c);
                draw_text(&t.best.to_string(), cx + w * 0.5 - 60.0, ry, 16.0, c);
            }
        }
        if let Some(v) = vote {
            let vy = y + h - pics - 76.0;
            draw_text(touch::say("NEXT MAP  -  TAP ONE, MOST VOTES WIN", "NEXT MAP  -  PRESS [1] [2] [3], MOST VOTES WIN"), x + 16.0, vy, 15.0, GREEN);
            for i in 0..3 {
                let c = if mp.my_vote == Some(i) { GREEN } else { WHITE };
                let ry = vy + 21.0 + i as f32 * 20.0;
                draw_text(&format!("[{}]  {}", i + 1, net::ballot(&v.candidates[i])), x + 16.0, ry, 16.0, c);
                draw_text(&v.votes[i].to_string(), x + 300.0, ry, 16.0, c);
            }
            if pics > 0.0 {
                crate::maps::draw_vote(&v.candidates, mp.my_vote, x, vy + 70.0, w);
            }
        }
    }
}
