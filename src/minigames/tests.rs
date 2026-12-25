//! Whole games without a window: the server in this program, the client and
//! the bots as they are in the game.
use super::*;
use crate::wing::{tests::world, Scene};

struct Session {
    mp: NetClient,
    games: MiniGames,
    crew: bots::Host,
    land: (Palette, Terrain, Vec<Landmark>, Vec<Prop>, Vec<Obstacle>),
    d: Drone,
    goals: u32,
    events: u32,
    cost: f64,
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
        let mut mp = NetClient::solo_mini(a, bots, level, "ME", [5; 11]);
        mp.poll(0.016);
        assert_eq!(mp.map_to_load(), Some(a.name));
        mp.loaded(a.name, &[]);
        let mut games = MiniGames::at(a);
        let mut d = Drone::new();
        d.class = 5;
        place_on_pad(&mut d, terr);
        games.place(&mut d, &mp, terr, true);
        Session { mp, games, crew: Default::default(), land, d, goals: 0, events: 0, cost: 0.0 }
    }

    fn step(&mut self, dt: f32) {
        self.mp.poll(dt);
        for n in &self.mp.mini.news {
            if let S2C::Event { what, .. } = n {
                self.events += 1;
                self.goals += (*what == E_GOAL) as u32;
            }
        }
        let (_, terr, lm, st, obs) = &self.land;
        let sc = Scene { gates: &[], terr, landmarks: lm, structs: st, obstacles: obs };
        let t0 = std::time::Instant::now();
        let play = self.games.play(&self.mp, &self.d);
        assert!(play.is_some());
        self.crew.run(&self.mp, &self.d, 1, true, sc, &[], (1.0, 0.5), play.as_ref(), dt);
        self.games.heard(&self.crew.out);
        self.games.step(Some(&mut self.mp), &mut self.d, 1, false, dt, 0.0);
        self.cost += t0.elapsed().as_secs_f64();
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
            let sum: u32 = s.mp.mini.scores.iter().map(|t| t.score).sum();
            let crashes: u32 = s.crew.bots.iter().map(|b| b.tally.crashes).sum();
            let lost = s.crew.bots.iter().filter(|b| Vec3::from(a.local(b.d.pos.into())).with_y(0.0).length() > a.r + 25.0).count();
            let stuck = s.crew.bots.iter().map(|b| b.tally.stuck).fold(0.0, f32::max);
            if std::env::var_os("MG_LOG").is_some() {
                for t in &s.mp.mini.scores {
                    println!("T   {} side {} {} / {}", s.mp.name_of(t.id), t.side, t.score, t.best);
                }
            }
            println!("T {:<13} {}: {sum:>5} points, {:>3} events, {} goals, {crashes} crashes, {lost} lost, still {stuck:.0} s, {:.0} us a frame", a.name, LEVELS[level as usize], s.events, s.goals, s.cost / (secs as f64 * 60.0) * 1e6);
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

#[test]
fn what_client_and_server_have_in_common() {
    for i in 0..6u8 {
        assert_eq!(tilt(5, i), CAM_TILTS[i as usize]);
        assert_eq!(tilt(FIRST_PLANE, i), wing::CAM_TILTS[i as usize]);
    }
    assert!(!is_wing(FIRST_PLANE as usize - 1) && is_wing(FIRST_PLANE as usize));
    // the maps whose looks the arenas borrow are there
    let worlds: Vec<WorldEntry> = serde_json::from_str(WORLDS_JSON).unwrap();
    assert!(ARENAS.iter().all(|a| worlds.iter().any(|w| w.world == a.map)));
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
