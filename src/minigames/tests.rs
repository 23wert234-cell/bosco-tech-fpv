//! Whole games without a window: the server in this program, the client and
//! the bots as they are in the game.
use super::*;
use crate::wing::{tests::world, Scene};
use ::std::rc::Rc;

type Land = (Palette, Terrain, Vec<Landmark>, Vec<Prop>, Vec<Obstacle>);

struct Session {
    mp: NetClient,
    games: MiniGames,
    crew: bots::Host,
    land: Rc<Land>,
    d: Drone,
    goals: u32,
    events: u32,
    cost: f64,
    /// the most that one frame asked of the map
    work: u64,
}

impl Session {
    fn new(a: &'static Arena, bots: usize, level: u8) -> Session {
        let looks = arena::enter(a.name);
        let land = if a.on_map {
            let (pal, _, terr, lm, st, obs) = world(&looks, "FREESTYLE");
            (pal, terr, lm, st, obs)
        } else {
            // as in make_world
            places::leave();
            let mut pal = palette_for(&looks);
            (pal.open, pal.seed) = (true, course_seed(a.name, "FREESTYLE"));
            let tex = Texture2D::from_miniquad_texture(miniquad::TextureId::from_raw_id(miniquad::RawId::OpenGl(0)));
            let (_, _, terr) = build_terrain(&tex, &tex, &pal);
            let obs = build_world_obstacles(pal.seed, &pal, &terr, &[], &[], &[], Vec3::ZERO);
            (pal, terr, Vec::new(), Vec::new(), obs)
        };
        let (pad, yaw) = arena::pad_at().unwrap();
        set_active_pad(pad, yaw);
        let terr = &land.1;
        // the ground is where the rules have it
        for k in 0..64 {
            let (s, c) = (k as f32 * 2.4).sin_cos();
            let r = a.pitch().map_or(130.0, |p| p.half[0]) * (k as f32 / 64.0);
            let p = Vec3::from(a.world([s * r, 0.0, c * r]));
            let off = terr.height(p.x, p.z) - p.y;
            assert!(off.abs() < 0.3, "{} at {p}: {off}", a.name);
        }
        Session::with(a, Rc::new(land), NetClient::solo_mini(a, bots, level, "ME", [5; 11]))
    }

    /// Somebody else's game on the same server.
    fn beside(&self) -> Session {
        Session::with(self.games.site().unwrap().at, self.land.clone(), self.mp.beside("YOU"))
    }

    fn with(a: &'static Arena, land: Rc<Land>, mut mp: NetClient) -> Session {
        let terr = &land.1;
        mp.poll(0.016);
        assert_eq!(mp.map_to_load(), Some(a.name));
        mp.loaded(a.name, &[]);
        let mut games = MiniGames::at(a);
        let mut d = Drone::new();
        d.class = 5;
        place_on_pad(&mut d, terr);
        games.place(&mut d, &mp, terr, true);
        Session { mp, games, crew: Default::default(), land, d, goals: 0, events: 0, cost: 0.0, work: 0 }
    }

    fn step(&mut self, dt: f32) {
        self.mp.poll(dt);
        for n in &self.mp.mini.news {
            if let S2C::Event { what, .. } = n {
                self.events += 1;
                self.goals += (*what == E_GOAL) as u32;
            }
        }
        let (_, terr, lm, st, obs) = &*self.land;
        let sc = Scene { gates: &[], terr, landmarks: lm, structs: st, obstacles: obs };
        places::work::take();
        let t0 = std::time::Instant::now();
        let play = self.games.play(&self.mp, &self.d);
        assert!(play.is_some());
        self.crew.run(&self.mp, &self.d, 1, true, sc, &[], (1.0, 0.5), play.as_ref(), dt);
        self.games.heard(&self.crew.out);
        self.games.step(Some(&mut self.mp), &mut self.d, 1, false, dt, 0.0);
        self.cost += t0.elapsed().as_secs_f64();
        self.work = self.work.max(places::work::take());
        self.mp.send_state(&self.d, 0, F_MENU | F_ON_PAD, [0.0; 3]);
    }

    fn run(&mut self, s: f32) {
        for _ in 0..(s * 60.0) as u32 {
            self.step(1.0 / 60.0);
        }
    }
}

#[test]
fn bots_play_every_game() {
    let secs = std::env::var("MG_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(60.0f32);
    let only = std::env::var("MG_ARENA").ok();
    for a in ARENAS.iter().filter(|a| only.as_ref().is_none_or(|o| o == a.name)) {
        let mut last = 0.0;
        // a goal takes a minute or two
        let secs = if a.game == BALL { secs * 4.0 } else { secs };
        let mut goals = 0;
        for level in 0..4u8 {
            let mut s = Session::new(a, 6, level);
            for i in 0..(secs * 60.0) as u32 {
                s.step(1.0 / 60.0);
                if std::env::var_os("MG_TRACE").is_some() && i % 20 == 0 {
                    let b = s.games.ball.now;
                    let v: Vec<String> = s.crew.bots.iter().map(|x| format!("{}{:.0?}v{:.0}", if s.mp.mini.scores.iter().any(|t| t.id == x.id && t.side == 1) { "+" } else { "-" }, x.d.pos.to_array(), x.d.vel.length())).collect();
                    println!("T b {:.0?} v {:.0?} mine {} {}", b.pos, b.vel, s.games.ball.mine.len(), v.join(" "));
                }
            }
            // chance decides when they score: the last ones play on until they do
            for _ in 0..(secs * 180.0) as u32 {
                if a.game != BALL || level < 3 || goals + s.goals > 0 {
                    break;
                }
                s.step(1.0 / 60.0);
            }
            let sum: u32 = s.mp.mini.scores.iter().map(|t| t.score).sum();
            let crashes: u32 = s.crew.bots.iter().map(|b| b.tally.crashes).sum();
            let lost = s.crew.bots.iter().filter(|b| Vec3::from(a.local(b.d.pos.into())).with_y(0.0).length() > a.r + 25.0).count();
            let stuck = s.crew.bots.iter().map(|b| b.tally.stuck).fold(0.0, f32::max);
            if std::env::var_os("MG_LOG").is_some() {
                for t in &s.mp.mini.scores {
                    println!("T   {} side {} {} / {}", s.mp.name_of(t.id), t.side, t.score, t.best);
                }
            }
            println!("T {:<13} {}: {sum:>5} points, {:>3} events, {} goals, {crashes} crashes, {lost} lost, still {stuck:.0} s, {:.0} us a frame, work at most {}", a.name, LEVELS[level as usize], s.events, s.goals, s.cost / (secs as f64 * 60.0) * 1e6, s.work);
            assert!(s.work < 300_000, "{}: {}", a.name, s.work);
            assert_eq!((s.crew.bots.len(), lost), (6, 0));
            goals += s.goals;
            if a.game == BALL {
                assert!(level < 3 || goals > 0, "{}", a.name);
            } else if level == 3 {
                assert!(sum as f32 > last * 0.8 && sum > 0, "{}", a.name);
            } else if level == 0 {
                last = sum as f32;
            }
        }
    }
}

/// The server has no flight model: when the game that flies the bots leaves,
/// another one goes on with them. For it the ball flies on as before, also
/// after the first touches of its bots.
#[test]
fn the_ball_does_not_jerk_when_another_game_flies_the_bots() {
    let (mut touches, mut jerks, mut worst) = (0, 0, 0.0f32);
    let games = std::env::var("MG_GAMES").ok().and_then(|n| n.parse().ok()).unwrap_or(40);
    let land = Session::new(of_game(BALL, 0), 0, 0).land;
    for seed in 1..=games {
        let mut a = Session::with(of_game(BALL, 0), land.clone(), NetClient::solo_seed(of_game(BALL, 0), 6, 3, seed));
        a.run(20.0);
        let mut b = a.beside();
        for s in [&a, &b] {
            s.mp.server_here().lag(50.0);
        }
        for _ in 0..40 * 60 {
            a.step(1.0 / 60.0);
            b.step(1.0 / 60.0);
        }
        assert!(a.mp.hosting() && !b.mp.hosting());
        a.mp.server_here().quit();
        drop(a);
        // the last touches of the other game are still on their way
        b.run(0.3);
        assert!(b.mp.hosting() && b.crew.bots.len() >= 5);
        let mut off = false;
        for i in 0..25 * 60 {
            b.step(1.0 / 60.0);
            touches += b.crew.out.iter().filter(|(_, m)| matches!(m, C2S::Touch(_))).count();
            let miss = b.games.ball.missed;
            if miss > 0.5 && !off {
                jerks += 1;
                println!("T game {seed}: {miss:.2} m after {:.1} s", i as f32 / 60.0);
            }
            (off, worst) = (miss > 0.5, worst.max(miss));
        }
    }
    println!("T {touches} touches, {jerks} jerks, the largest {worst:.2} m");
    // a touch that the server refuses may still take the ball back
    assert!(touches > 100 && jerks * 40 <= touches, "{jerks} of {touches}");
}

#[test]
fn what_client_and_server_have_in_common() {
    for i in 0..6u8 {
        assert_eq!(tilt(5, i), CAM_TILTS[i as usize]);
        assert_eq!(tilt(FIRST_PLANE, i), wing::CAM_TILTS[i as usize]);
    }
    assert!(!is_wing(FIRST_PLANE as usize - 1) && is_wing(FIRST_PLANE as usize));
    // no page of the menu has the number of another
    assert!(![update_page::MENU, boom::MENU, loadout::MENU].contains(&MENU) && !(shelf::MAPS..=shelf::LAST).contains(&MENU));
    // the maps whose looks the arenas borrow are there
    let worlds: Vec<WorldEntry> = serde_json::from_str(WORLDS_JSON).unwrap();
    for a in &ARENAS {
        // or a land of its own that is known here, not the grey one for unknown names
        let own = super::rules::arena::LANDS.contains(&a.map) && !a.on_map && GROUND_TEX.iter().any(|g| g.0 == a.map);
        assert!(own || worlds.iter().any(|w| w.world == a.map), "{}", a.name);
    }
}

/// The land around RIBBON CUTTING was that of a map which has been rebuilt since. It
/// is still the same: ground, plants, colours, light, weather and sounds.
#[test]
fn the_windy_meadow_keeps_its_land() {
    let a = ARENAS.iter().find(|a| a.name == "WindyMeadow").unwrap();
    let looks = arena::enter(a.name);
    assert!(arena::active());
    places::leave();
    let mut pal = palette_for(&looks);
    (pal.open, pal.seed) = (true, course_seed(a.name, "FREESTYLE"));
    let hash = |v: &mut dyn Iterator<Item = f32>| v.flat_map(|f| f.to_bits().to_le_bytes()).fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    let tex = Texture2D::from_miniquad_texture(miniquad::TextureId::from_raw_id(miniquad::RawId::OpenGl(0)));
    let (ground, cliffs, terr) = build_terrain(&tex, &tex, &pal);
    let obs = build_world_obstacles(pal.seed, &pal, &terr, &[], &[], &[], Vec3::ZERO);
    let drawn = |m: &Mesh| hash(&mut m.vertices.iter().flat_map(|v| [v.position.x, v.position.y, v.position.z, v.uv.x, v.uv.y, v.normal.x, v.normal.y, v.normal.z, v.normal.w]).chain(m.vertices.iter().flat_map(|v| v.color.map(|c| c as f32))));
    let b = nature::biome(&looks);
    let light = [pal.sky, pal.ground, pal.cliff, pal.sun_col, pal.haze, pal.sun.to_array(), [pal.fog.0, pal.fog.1, pal.snow as u8 as f32], haze_for(&looks, pal.sky)];
    let rest = [ground_tile_m(&looks), light::soil(&looks), downwash::loose(&looks), wet_ground(&looks), gust_exposure(pal.kind), shaft_strength(&looks, false, pal.sun, pal.sun), rain_world(&looks) as u8 as f32, facade::homes(&looks) as u8 as f32];
    let now = format!(
        "{:016x} {:016x} {:016x} {} {:016x} {:016x} {rest:?} {:?} {:?} {:?} {}",
        hash(&mut terr.h.iter().copied()),
        drawn(&ground),
        drawn(&cliffs),
        obs.len(),
        hash(&mut obs.iter().flat_map(|o| [o.p.x, o.p.y, o.p.z, o.r, o.hp, o.sp as u8 as f32])),
        hash(&mut light.into_iter().flatten()),
        pal.kind,
        amb_family(&looks),
        (b.grass, b.blade, b.fresh, b.dry, b.dryness, b.flowers, b.bushes, b.woods, b.lake, b.water),
        GROUND_TEX.iter().find(|g| g.0 == looks).unwrap().1,
    );
    arena::enter("");
    println!("{now}");
    assert_eq!(now, include_str!("meadow.in").trim_end());
}

#[test]
fn a_lone_pilot_changes_the_game_at_once() {
    let mut s = Session::new(of_game(RIBBON, 0), 3, 1);
    s.run(1.0);
    s.mp.vote_game(GOATS);
    s.mp.poll(0.1);
    assert_eq!((s.mp.mini.game, s.mp.map_to_load()), (Some(GOATS), Some(of_game(GOATS, 0).name)));
    assert!(s.mp.mini_game().is_none(), "not before its arena is there");
}

#[test]
fn rules_leave_the_flight_display_alone() {
    // the font is a little narrower than this
    let wide = |t: &str, size: f32| t.chars().count() as f32 * size * 0.44;
    // a phone of 667 x 375 points has 1120 x 630 units, see platform.js
    for (w, h, phone) in [(1120.0f32, 630.0f32, true), (1364.0, 630.0, true), (1120.0, 630.0, false), (1280.0, 720.0, false), (1920.0, 1080.0, false), (2560.0, 1080.0, false)] {
        touch::set(touch::State { on: phone, device: phone, sticks: phone, free: [w * 0.25, w * 0.75, h - 10.0], ..Default::default() });
        for disarmed in [true, false] {
            for game in 0..GAMES {
                let osd: Vec<Rect> = (0..10).map(|i| {
                    let (x, y, bw, bh) = osd_widget_box(i, w, h, &osd_layout_defaults());
                    Rect::new(x - 4.0, y - 24.0, bw + 8.0, bh)
                }).collect();
                let mut room = Room::new(w, h, osd, Rect::new(10.0, 108.0, 345.0, 150.0), disarmed);
                if game == BALL as usize {
                    room.taken.push(Rect::new(w * 0.5 - 165.0, 34.0, 330.0, 64.0));
                }
                let before = room.taken.clone();
                let lines = room.rules(game, phone, wide);
                assert!(lines.iter().filter(|l| l.kind > 0).count() >= 2, "{w}x{h} {phone} {disarmed} {game}: {lines:?}");
                for l in &lines {
                    // letters have no tails, all are capitals
                    let r = Rect::new(l.at.x, l.at.y - l.size * 0.75, wide(&l.text, l.size), l.size * 0.8);
                    assert!(!before.iter().any(|t| t.overlaps(&r)) && r.bottom() < h * 0.42 - 26.0, "{w}x{h} {phone} {disarmed}: {l:?}");
                    // 11 points on that phone
                    assert!(!phone || l.size * 667.0 / 1120.0 > 9.0, "{l:?}");
                }
            }
        }
    }
    touch::set(Default::default());
}
