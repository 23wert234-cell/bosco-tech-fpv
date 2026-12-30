use super::super::tests::{Client, Sim};
use super::*;

fn sim(game: u8) -> Sim {
    let mut s = Sim::new(MINI);
    s.w = World::new(1).on_game(game);
    s
}

fn pose(s: &mut Sim, c: &Client, pos: P3, vel: P3) {
    let epoch = s.room().epoch;
    s.send(c, C2S::State(State { t: s.now, epoch, pos, vel, flags: F_ARMED, rot: [0.0, 0.0, 0.0, 1.0], ..Default::default() }));
}

fn points(s: &Sim, c: &Client) -> (u32, u32, u32) {
    let p = s.room().players[&c.id].score.mini;
    (p.score as u32, p.best as u32, p.run as u32)
}

fn tallies(got: &[S2C]) -> Vec<Tally> {
    got.iter().rev().find_map(|m| if let S2C::Scores(v) = m { Some(v.clone()) } else { None }).unwrap()
}

/// `a` flies along X at 10 m/s, `b` stays behind and waits.
fn ribbon() -> (Sim, Client, Client) {
    let mut s = sim(arena::RIBBON);
    let (a, b) = (s.join(1), s.join(2));
    fly(&mut s, &a, &b, 0.0, 6_000);
    (s, a, b)
}

/// returns where `a` is then
fn fly(s: &mut Sim, a: &Client, b: &Client, from: f32, ms: u32) -> f32 {
    let mut x = from;
    for _ in 0..ms / 50 {
        x += 0.5;
        s.run(50);
        pose(s, a, [x, 10.0, 0.0], [10.0, 0.0, 0.0]);
        pose(s, b, [x - 8.0, 10.0, 0.0], [10.0, 0.0, 0.0]);
    }
    x
}

#[test]
fn a_ribbon_is_cut_where_it_hangs_and_grows_again() {
    let (mut s, a, b) = ribbon();
    a.got();
    // 8 m behind the nose of a
    let cut = |s: &Sim, at: P3| C2S::Cut { t: s.now, victim: a.id, seen: s.now, at };
    let m = cut(&s, [52.0, 10.0, 0.0]);
    s.send(&b, m);
    assert_eq!(points(&s, &b), (1, 1, 1));
    let got = a.got();
    assert!(got.iter().any(|m| matches!(m, S2C::Event { what: E_CUT, who, whom, n: 1, .. } if (*who, *whom) == (b.id, a.id))));
    let v = tallies(&got).iter().find(|t| t.id == a.id).unwrap().value;
    assert!((70..90).contains(&v), "{v}");
    // too short or not: 8 m can be cut again, 2 m can't
    let m = cut(&s, [58.0, 10.0, 0.0]);
    s.send(&b, m);
    assert_eq!(points(&s, &b).0, 1, "b isn't there");
    let x = fly(&mut s, &a, &b, 60.0, 8_000);
    let v = s.room().players[&a.id].mine.length(s.now);
    assert_eq!(v, RIBBON, "whole again");
    // a cuts back: the series of b is over, the score is not
    let c = s.join(3);
    let m = C2S::Cut { t: s.now, victim: b.id, seen: s.now, at: [x - 15.0, 10.0, 0.0] };
    s.send(&a, m);
    assert_eq!(points(&s, &a).0, 0, "15 m behind, not through it");
    s.now = s.now.wrapping_add(500);
    pose(&mut s, &a, [x - 1.0, 10.0, 3.0], [0.0, 0.0, 10.0]);
    pose(&mut s, &b, [x + 4.0, 10.0, 0.0], [10.0, 0.0, 0.0]);
    let m = C2S::Cut { t: s.now, victim: b.id, seen: s.now, at: [x - 1.0, 10.0, 0.5] };
    s.send(&a, m);
    assert_eq!((points(&s, &a), points(&s, &b)), ((1, 1, 1), (1, 1, 0)));
    drop(c);
}

#[test]
fn impossible_cuts_are_refused() {
    let (mut s, a, b) = ribbon();
    let good = |s: &Sim| (s.now, a.id, s.now, [52.0, 10.0, 0.0]);
    let (t, v, seen, at) = good(&s);
    let now = s.now;
    for (why, (t, v, seen, at)) in [
        ("long ago", (t.wrapping_sub(1_200), v, seen, at)),
        ("seen long ago", (t, v, seen.wrapping_sub(1_200), at)),
        ("from the future", (t.wrapping_add(300), v, seen, at)),
        ("beside the ribbon", (t, v, seen, [52.0, 10.0, 3.2])),
        ("behind its end", (t, v, seen, [20.0, 10.0, 0.0])),
        ("one's own", (t, b.id, seen, [50.0, 10.0, 0.0])),
        ("nobody's", (t, 999, seen, at)),
        ("no number", (t, v, seen, [f32::NAN, 10.0, 0.0])),
    ] {
        let d = s.now.wrapping_sub(now);
        s.send(&b, C2S::Cut { t: t.wrapping_add(d), victim: v, seen: seen.wrapping_add(d), at });
        assert_eq!(points(&s, &b).0, 0, "{why}");
        s.now = s.now.wrapping_add(400);
        pose(&mut s, &a, [60.0, 10.0, 0.0], [10.0, 0.0, 0.0]);
        pose(&mut s, &b, [52.0, 10.0, 0.0], [10.0, 0.0, 0.0]);
    }
    // a flood of the same cut is one cut, the rest of the ribbon is too short
    for _ in 0..50 {
        let m = C2S::Cut { t: s.now, victim: a.id, seen: s.now, at: [57.0, 10.0, 0.0] };
        s.send(&b, m);
    }
    assert!(points(&s, &b).0 <= 1);
    // other games have no ribbons
    for g in 1..GAMES as u8 {
        let mut s = sim(g);
        let (a, b) = (s.join(1), s.join(2));
        fly(&mut s, &a, &b, 0.0, 6_000);
        let was = points(&s, &b).0;
        let m = C2S::Cut { t: s.now, victim: a.id, seen: s.now, at: [52.0, 10.0, 0.0] };
        s.send(&b, m);
        assert_eq!(points(&s, &b).0, was);
    }
}

fn game(s: &Sim) -> u8 {
    s.room().mini.here.game
}

#[test]
fn votes_choose_the_game_and_there_is_no_end() {
    let mut s = sim(0);
    let a = s.join(1);
    let got = a.got();
    assert!(got.iter().any(|m| matches!(m, S2C::Map { current, .. } if current == ARENAS[0].name)));
    assert!(got.contains(&S2C::Game { game: 0, votes: vec![0; GAMES] }));
    assert!(!got.iter().any(|m| matches!(m, S2C::Race { .. } | S2C::Standings { .. } | S2C::Rules { .. })));
    // alone one decides
    for g in [4, 1, 3, 2, 0] {
        let was = s.room().epoch;
        s.send(&a, C2S::Vote(g));
        assert_eq!((game(&s), s.room().epoch), (g, was.wrapping_add(1)));
        assert_eq!(s.room().vote.current, of_game(g, 0).name);
        s.run(2_000);
    }
    // what each game is told comes before the map
    let got = a.got();
    let i = got.iter().position(|m| matches!(m, S2C::Game { game: 1, .. })).unwrap();
    assert!(matches!(&got[i + 1], S2C::Map { current, .. } if current == ARENAS[1].name));
    let (b, c) = (s.join(2), s.join(3));
    s.send(&a, C2S::Vote(3));
    s.send(&a, C2S::Vote(3));
    s.send(&b, C2S::Vote(9));
    assert_eq!(game(&s), 0);
    assert!(b.got().iter().any(|m| matches!(m, S2C::Game { game: 0, votes } if votes[3] == 1)));
    // taken back
    s.send(&a, C2S::Vote(0));
    s.send(&b, C2S::Vote(3));
    assert_eq!(game(&s), 0);
    // two of three
    s.send(&c, C2S::Vote(3));
    assert_eq!(game(&s), 3);
    // one of two is enough when the other one leaves
    s.w.leave(MINI, c.id, &c.out, s.now);
    s.send(&a, C2S::Vote(2));
    assert_eq!(game(&s), 3);
    s.w.leave(MINI, b.id, &b.out, s.now);
    assert_eq!(game(&s), 2);
    // hours later it is still the same one
    for _ in 0..200 {
        pose(&mut s, &a, [0.0, 50.0, 0.0], [0.0; 3]);
        s.run(1_000);
        s.now = s.now.wrapping_add(3_600_000);
    }
    assert_eq!((game(&s), s.room().phase), (2, P_RUNNING));
}

#[test]
fn a_reconnect_does_not_decide_the_vote() {
    let mut s = Sim::new(MINI);
    let (a, b) = (s.join(1), s.join(2));
    s.send(&a, C2S::Vote(2));
    assert_eq!(game(&s), 0);
    let b2 = s.join(2);
    assert_eq!((b2.id, game(&s)), (b.id, 0));
    s.w.leave(MINI, b2.id, &b2.out, s.now);
    assert_eq!(game(&s), 2);
}

#[test]
fn a_seat_is_kept_for_a_moment_and_an_empty_room_starts_over() {
    let (mut s, a, b) = ribbon();
    let m = C2S::Cut { t: s.now, victim: a.id, seen: s.now, at: [52.0, 10.0, 0.0] };
    s.send(&b, m);
    s.w.leave(MINI, b.id, &b.out, s.now);
    s.run(20_000);
    let b = s.join(2);
    assert_eq!(points(&s, &b), (1, 1, 1));
    s.w.leave(MINI, b.id, &b.out, s.now);
    s.run(70_000);
    let b = s.join(2);
    assert_eq!(points(&s, &b), (0, 0, 0));
    s.w.leave(MINI, b.id, &b.out, s.now);
    // votes cast do not survive either
    s.w.leave(MINI, a.id, &a.out, s.now);
    assert_eq!(s.w.players(), 0);
    s.run(1_000);
    let c = s.join(3);
    s.w.rooms[MINI as usize].players.get_mut(&c.id).unwrap().score.mini.score = 9.0;
    s.w.leave(MINI, c.id, &c.out, s.now);
    let d = s.join(4);
    assert_eq!((points(&s, &d).0, s.room().seats.len()), (0, 0));
}

fn ball(s: &Sim) -> ball::Ball {
    s.room().mini.ball
}

/// `c` hits the ball towards `dir` from behind it, `ago` ms ago.
fn hit(s: &mut Sim, c: &Client, n: u8, dir: P3, v: f32, ago: u32) {
    let t = s.now.wrapping_sub(ago);
    let at = s.room().mini.was.iter().rev().find(|w| since(t, w.0) >= 0).map_or(ball(s).pos, |w| w.1.pos);
    let pos = add(at, dir, -ball::R - 0.3);
    s.send(c, C2S::Touch(Touch { n, t, pos, vel: dir.map(|x| x * v), ball: at }));
    s.run(50);
}

/// stays behind the ball
fn follow(s: &mut Sim, c: &Client, dir: P3, v: f32, ms: u32) {
    for _ in 0..ms / 50 {
        let at = add(ball(s).pos, dir, -ball::R - 0.3);
        pose(s, c, at, dir.map(|x| x * v));
        s.run(50);
    }
    let at = add(ball(s).pos, dir, -ball::R - 0.3);
    s.now = s.now.wrapping_add(1);
    pose(s, c, at, dir.map(|x| x * v));
}

const AHEAD: P3 = [0.0, 0.0, -1.0];

#[test]
fn a_goal_counts_for_the_team_and_the_ball_comes_back() {
    let mut s = sim(BALL);
    let (a, b, c) = (s.join(1), s.join(2), s.join(3));
    let side = |s: &Sim, c: &Client| s.room().players[&c.id].mine.side;
    assert_eq!([&a, &b, &c].map(|c| side(&s, c)), [0, 1, 0]);
    s.run(200);
    // team 0 plays towards -Z; c passes, a shoots
    follow(&mut s, &c, AHEAD, 8.0, 100);
    hit(&mut s, &c, 1, AHEAD, 8.0, 0);
    assert!(ball(&s).vel[2] < -8.0);
    follow(&mut s, &a, AHEAD, 24.0, 1_000);
    hit(&mut s, &a, 1, AHEAD, 24.0, 0);
    b.got();
    let mut goal = None;
    for _ in 0..200 {
        s.run(50);
        goal = goal.or(b.got().into_iter().find(|m| matches!(m, S2C::Event { .. })));
    }
    let Some(S2C::Event { what: E_GOAL, who, whom, n: 0, .. }) = goal else { panic!("{goal:?}") };
    assert_eq!((who, whom), (a.id, c.id));
    assert_eq!((points(&s, &a).0, points(&s, &c).0, points(&s, &b).0), (3, 1, 0));
    assert_eq!((s.room().mini.goals, ball(&s)), ([1, 0], ball::Ball::kickoff()));
    // the wrong goal is a present for the others
    follow(&mut s, &b, AHEAD, 25.0, 100);
    hit(&mut s, &b, 1, AHEAD, 25.0, 0);
    b.got();
    s.run(9_000);
    assert_eq!(s.room().mini.goals, [2, 0]);
    assert!(b.got().iter().any(|m| matches!(m, S2C::Event { who: 0, whom, n: 0, .. } if *whom == b.id)));
    assert_eq!(points(&s, &b).0, 0);
}

#[test]
fn a_late_touch_moves_the_ball_as_if_it_had_come_at_once() {
    let one = |ago: u32| {
        let mut s = sim(BALL);
        let a = s.join(1);
        s.run(300);
        follow(&mut s, &a, AHEAD, 12.0, 500);
        s.run(ago);
        hit(&mut s, &a, 1, AHEAD, 12.0, ago);
        s.run(1_000 - ago);
        ball(&s)
    };
    let (at_once, late) = (one(0), one(250));
    assert!(dist(at_once.pos, late.pos) < 0.05, "{at_once:?} {late:?}");
    assert!(at_once.pos[2] < -5.0);
    // too late
    assert_eq!(one(600).pos, ball::Ball::kickoff().pos);
}

#[test]
fn impossible_touches_are_refused() {
    let mut s = sim(BALL);
    let a = s.join(1);
    s.run(200);
    follow(&mut s, &a, AHEAD, 10.0, 200);
    let at = ball(&s).pos;
    let good = Touch { n: 1, t: s.now, pos: add(at, AHEAD, -2.2), vel: [0.0, 0.0, -10.0], ball: at };
    for (why, t) in [
        ("too fast", Touch { vel: [0.0, 0.0, -90.0], ..good }),
        ("not there", Touch { pos: [0.0, 9.0, 0.0], ..good }),
        ("ball elsewhere", Touch { ball: [0.0, 8.0, -20.0], ..good }),
        ("both elsewhere", Touch { ball: [0.0, 8.0, -20.0], pos: [0.0, 8.0, -18.0], ..good }),
        ("future", Touch { t: good.t.wrapping_add(200), ..good }),
        ("old", Touch { t: good.t.wrapping_sub(600), ..good }),
        ("no number", Touch { n: 0, ..good }),
        ("not a number", Touch { vel: [f32::NAN; 3], ..good }),
    ] {
        let d = s.now.wrapping_sub(good.t);
        s.send(&a, C2S::Touch(Touch { t: t.t.wrapping_add(d), ..t }));
        follow(&mut s, &a, AHEAD, 10.0, 300);
        assert_eq!(ball(&s).vel, [0.0; 3], "{why}");
    }
    // the same one twice, then a flood
    let good = Touch { t: s.now, ..good };
    for _ in 0..2 {
        s.send(&a, C2S::Touch(good));
        s.run(50);
        let v = ball(&s).vel;
        assert!((-18.0..-14.0).contains(&v[2]), "{v:?}");
    }
    for n in 2..200 {
        s.send(&a, C2S::Touch(Touch { n, ..good }));
    }
    assert!(s.room().mini.touches.len() <= 10 && len(ball(&s).vel) < 39.0);
    // aeroplanes are not for this
    let mut s = sim(BALL);
    let out = Arc::new(Out::default());
    let id = s.w.join(MINI, 5, "WING", [9, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], 0, [0; 2], out.clone(), s.now).unwrap();
    let p = Client { id, out };
    follow(&mut s, &p, AHEAD, 10.0, 200);
    hit(&mut s, &p, 1, AHEAD, 10.0, 0);
    assert_eq!(ball(&s).vel, [0.0; 3]);
}

#[test]
fn teams_stay_even() {
    let mut s = sim(BALL);
    let c: Vec<Client> = (1..=6).map(|k| s.join(k)).collect();
    let n = |s: &Sim| [0, 1].map(|x| s.room().players.values().filter(|p| p.mine.side == x).count());
    assert_eq!(n(&s), [3, 3]);
    for x in [&c[1], &c[3]] {
        s.w.leave(MINI, x.id, &x.out, s.now);
    }
    assert_eq!(n(&s), [3, 1]);
    s.run(3_000);
    assert_eq!(n(&s), [3, 1], "it may be back in a moment");
    c[0].got();
    s.run(6_000);
    assert_eq!(n(&s), [2, 2]);
    assert_eq!(tallies(&c[0].got()).iter().filter(|t| t.side == 0).count(), 2, "and everybody knows");
}

/// Another game that flies the bots counts their touches from 1 again. The
/// last number of the one before must neither refuse nor confirm them.
#[test]
fn touches_of_bots_count_anew_for_another_game() {
    let mut s = Sim::new(MINI);
    s.w = World::new(1).with_bots(4, 1).on_game(BALL);
    let enter = |s: &mut Sim, key: u64| {
        let out = Arc::new(Out::default());
        let id = s.w.join(MINI, key, "ACE", [5; 11], CAN_HOST, [0; 2], out.clone(), s.now).unwrap();
        Client { id, out }
    };
    let (a, b) = (enter(&mut s, 1), enter(&mut s, 2));
    let hit = |s: &mut Sim, host: &Client, n: u8| {
        let id = *s.room().players.iter().find(|p| p.1.bot.is_some()).unwrap().0;
        let pos = add(ball(s).pos, AHEAD, -ball::R - 0.3);
        let pose = State { t: s.now, epoch: s.room().epoch, pos, flags: F_ARMED, rot: [0.0, 0.0, 0.0, 1.0], ..Default::default() };
        s.send(host, C2S::Bot(id, Box::new(C2S::State(pose))));
        let t = Touch { n, t: s.now, pos, vel: [0.0; 3], ball: ball(s).pos };
        s.send(host, C2S::Bot(id, Box::new(C2S::Touch(t))));
        id
    };
    let ack = |c: &Client, id: u16| c.got().iter().rev().find_map(|m| if let S2C::Ball(b) = m { Some(b.acks.iter().find(|a| a.0 == id).map(|a| a.1)) } else { None }).unwrap();
    s.pose(&a, [40.0, 0.0, 0.0], F_ARMED);
    s.pose(&b, [44.0, 0.0, 0.0], F_ARMED);
    s.run(500);
    assert_eq!(s.room().bots.host, a.id);
    let id = hit(&mut s, &a, 1);
    s.run(50);
    assert_eq!(ack(&b, id), Some(1));
    s.w.leave(MINI, a.id, &a.out, s.now);
    s.pose(&b, [44.0, 0.0, 0.0], F_ARMED);
    s.run(100);
    assert_eq!((s.room().bots.host, ack(&b, id)), (b.id, None), "nothing of b is confirmed yet");
    let was = len(ball(&s).vel);
    assert_eq!(hit(&mut s, &b, 1), id);
    s.run(50);
    assert!(len(ball(&s).vel) > was + 1.0, "the first touch counts: {was} {:?}", ball(&s));
    assert_eq!(ack(&b, id), Some(1));
}

#[test]
fn a_ball_nobody_can_reach_goes_back() {
    let mut s = sim(BALL);
    let _a = s.join(1);
    s.run(100);
    s.w.rooms[MINI as usize].mini.ball.pos = [15.0, 4.0, 40.0];
    s.run(29_000);
    assert_eq!(ball(&s), ball::Ball::kickoff());
    assert_eq!(s.room().mini.goals, [0, 0]);
}

#[test]
fn goats_come_home_to_their_owner() {
    let mut s = sim(GOATS);
    let (a, b) = (s.join(1), s.join(2));
    let sides = [&a, &b].map(|c| s.room().players[&c.id].mine.side);
    assert_eq!(sides, [0, 4], "opposite pens");
    s.run(100);
    let (si, co) = pen_angle(sides[0]).sin_cos();
    let mut home = 0;
    for _ in 0..12_000 {
        let list = &s.room().mini.flock.goats;
        assert!(list.len() == 20);
        let g = *list.iter().filter(|g| g.home.is_none()).max_by(|p, q| (p.x * si + p.z * co).total_cmp(&(q.x * si + q.z * co))).unwrap();
        let (dx, dz) = (g.x - si * 80.0, g.z - co * 80.0);
        let l = dx.hypot(dz).max(1.0);
        pose(&mut s, &a, [g.x + dx / l * 5.0, 2.0, g.z + dz / l * 5.0], [0.0; 3]);
        s.run(50);
        home += a.got().iter().filter(|m| matches!(m, S2C::Event { what: E_GOAT, who, .. } if *who == a.id)).count();
        if home > 5 {
            break;
        }
    }
    assert!(home > 5);
    assert_eq!((points(&s, &a).0, points(&s, &b).0), (home as u32, 0));
    // 32 pilots have 8 pens
    for k in 3..=32 {
        s.join(k);
    }
    let v = tallies(&b.got());
    for pen in 0..PENS {
        assert_eq!(v.iter().filter(|t| t.side == pen).count(), 4);
    }
}

fn film(game: u8, shake: bool, gap: bool) -> (Sim, Client) {
    let mut s = sim(game);
    let a = s.join(1);
    s.run(100);
    let c = of_game(game, 0).course().unwrap();
    for i in 0..400u32 {
        s.run(50);
        let ms = since(s.now, s.room().since);
        let r = c.ride(0, ms);
        // eight metres behind it, looking the same way
        let (sy, cy) = r.yaw.sin_cos();
        let pos = [r.pos[0] + sy * 8.0, r.pos[1] + 0.7, r.pos[2] + cy * 8.0];
        let away = if gap && i / 80 % 2 == 1 { std::f32::consts::PI } else { 0.0 };
        let yaw = r.yaw + away + if shake { ((i % 2) as f32 - 0.5) * 0.5 } else { 0.0 };
        let (q, w) = (yaw * 0.5).sin_cos();
        let epoch = s.room().epoch;
        s.send(&a, C2S::State(State { t: s.now, epoch, pos, flags: F_ARMED, rot: [0.0, q, 0.0, w], ..Default::default() }));
    }
    (s, a)
}

#[test]
fn filming_well_is_worth_more() {
    for game in [DRIFT, BIKES] {
        let (s, a) = film(game, false, false);
        let (good, best, run) = points(&s, &a);
        assert!((300..2_500).contains(&good), "{game}: {good}");
        assert_eq!((best, run), (good, good), "one take");
        let (s, a) = film(game, true, false);
        let shaky = points(&s, &a).0;
        assert!(shaky < good / 2, "{shaky} of {good}");
        let (s, a) = film(game, false, true);
        let (cut, best, _) = points(&s, &a);
        assert!(cut < good * 2 / 3 && best < cut, "{cut} {best} of {good}");
    }
}

#[test]
fn a_camera_that_leaps_or_lies_on_the_ground_films_nothing() {
    let mut s = sim(DRIFT);
    let a = s.join(1);
    s.run(100);
    let c = of_game(DRIFT, 0).course().unwrap();
    for i in 0..200u32 {
        s.run(50);
        // before another car every time
        let r = c.ride((i % 2) as usize * 2, since(s.now, s.room().since));
        let (sy, cy) = r.yaw.sin_cos();
        let (q, w) = (r.yaw * 0.5).sin_cos();
        let epoch = s.room().epoch;
        let pos = [r.pos[0] + sy * 6.0, 1.0, r.pos[2] + cy * 6.0];
        s.send(&a, C2S::State(State { t: s.now, epoch, pos, flags: F_ARMED, rot: [0.0, q, 0.0, w], ..Default::default() }));
    }
    assert_eq!(points(&s, &a).0, 0);
}

#[test]
fn bots_come_to_the_mini_games_without_aeroplanes() {
    let mut s = sim(BALL);
    s.w = World::new(1).with_bots(6, MIXED).on_game(BALL);
    let out = Arc::new(Out::default());
    let id = s.w.join(MINI, 1, "ACE", [0; 11], CAN_HOST, [0; 2], out.clone(), s.now).unwrap();
    let a = Client { id, out };
    pose(&mut s, &a, [30.0, 5.0, 0.0], [0.0; 3]);
    s.run(1_000);
    let r = s.room();
    let bots: Vec<&Player> = r.players.values().filter(|p| p.bot.is_some()).collect();
    assert!(bots.len() == 5 && bots.iter().all(|p| p.craft[0] < FIRST_PLANE));
    let n = [0, 1].map(|x| r.players.values().filter(|p| p.mine.side == x).count());
    assert_eq!(n, [3, 3]);
    // a second pilot who lands in the same team is moved to the other one
    let b = s.join(2);
    for _ in 0..240 {
        pose(&mut s, &a, [30.0, 5.0, 0.0], [0.0; 3]);
        pose(&mut s, &b, [-30.0, 5.0, 0.0], [0.0; 3]);
        s.run(50);
    }
    let sides = [&a, &b].map(|c| s.room().players[&c.id].mine.side);
    assert_eq!(s.room().players.len(), 6);
    assert_ne!(sides[0], sides[1]);
    // they don't vote
    let need = s.room().game_msg();
    s.send(&a, C2S::Vote(0));
    assert_eq!(need, S2C::Game { game: BALL, votes: vec![0; GAMES] });
    s.send(&b, C2S::Vote(0));
    assert_eq!(game(&s), 0);
}

/// 32 pilots for a day in fast motion: nothing grows, nothing breaks.
#[test]
fn nothing_grows_for_ever() {
    for g in 0..GAMES as u8 {
        let mut s = sim(g);
        let c: Vec<Client> = (1..=32).map(|k| s.join(k)).collect();
        for i in 0..1_500u32 {
            s.now = s.now.wrapping_add(if i % 100 == 99 { 5_000_000 } else { 33 });
            for (k, c) in c.iter().enumerate() {
                let a = i as f32 * 0.02 + k as f32;
                pose(&mut s, c, [a.sin() * 40.0, 3.0, a.cos() * 40.0], [8.0, 0.0, 0.0]);
                if i % 50 == 0 {
                    c.got();
                }
            }
            s.w.tick(s.now, i);
        }
        let r = s.room();
        let m = &r.mini;
        assert!(m.was.len() <= 41 && m.touches.len() <= 256 && m.had.len() <= 6 && m.flock.goats.len() <= goats::MOST);
        assert!(r.players.values().all(|p| p.mine.trail.len() <= 91 && p.mine.path.len() <= 256));
        for m in c[0].got() {
            assert!(m.encode().len() <= 8192);
        }
    }
}

/// The same game on a map, off the origin and turned: nothing in the rules
/// notices, only the poses are the map's.
#[test]
fn an_arena_can_be_anywhere() {
    let place = &arena::tests::ELSEWHERE;
    let run = |a: &'static Arena| {
        let mut s = Sim::new(MINI);
        s.w = World::new(1).on_arena(a);
        let c = s.join(1);
        s.run(200);
        let put = |s: &mut Sim| {
            let at = add(ball(s).pos, AHEAD, -ball::R - 0.3);
            pose(s, &c, a.world(at), a.world_dir([0.0, 0.0, -18.0]));
        };
        put(&mut s);
        s.run(50);
        put(&mut s);
        hit(&mut s, &c, 1, AHEAD, 18.0, 0);
        assert!(ball(&s).vel[2] < -20.0, "{:?}", ball(&s));
        s.run(300);
        ball(&s)
    };
    let (there, here) = (run(place), run(&ARENAS[BALL as usize]));
    assert!(dist(there.pos, here.pos) < 0.01, "{there:?} {here:?}");
}

/// An hour at the server's own pace with pilots who come, fly, vote and go,
/// some without a word, and bots in the empty places.
/// `cargo test --release an_hour -- --ignored --nocapture`
#[test]
#[ignore = "half a minute"]
fn an_hour_of_joins_leaves_and_votes() {
    let mut s = Sim::new(MINI);
    s.w = World::new(1).with_bots(4, MIXED);
    let mut rng = 77u32;
    let mut rnd = move |n: u32| {
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        rng % n
    };
    let mut here: Vec<(Client, u32)> = Vec::new();
    let (mut joins, mut leaves, mut votes, mut changes, mut empty, mut most) = (0, 0, 0, 0, 0, 0);
    let (mut key, mut epoch, mut slowest) = (1u64, s.room().epoch, std::time::Duration::ZERO);
    let mut played = [0u32; GAMES];
    for i in 0..3_600 * 30u32 {
        s.now = s.now.wrapping_add(33);
        if here.len() < 8 && rnd(30 * 40) == 0 {
            key += 1;
            let out = Arc::new(Out::default());
            let id = s.w.join(MINI, key, "PILOT", [0; 11], CAN_HOST, [0; 2], out.clone(), s.now).unwrap();
            here.push((Client { id, out }, s.now));
            joins += 1;
            // the late one is told all there is
            let got = here.last().unwrap().0.got();
            assert!(got.iter().any(|m| matches!(m, S2C::Map { .. })) && got.iter().any(|m| matches!(m, S2C::Game { .. })));
        }
        if !here.is_empty() && rnd(30 * 60) == 0 {
            let (c, _) = here.swap_remove(rnd(here.len() as u32) as usize);
            s.w.leave(MINI, c.id, &c.out, s.now);
            leaves += 1;
        }
        // every now and then all of them go
        if i % 27_000 == 26_999 {
            for (c, _) in here.drain(..) {
                s.w.leave(MINI, c.id, &c.out, s.now);
            }
        }
        if !here.is_empty() && rnd(30 * 25) == 0 {
            let g = rnd(GAMES as u32) as u8;
            for (c, _) in &here {
                if rnd(3) > 0 {
                    s.send(c, C2S::Vote(g));
                    votes += 1;
                }
            }
        }
        let S2C::Bots { host, .. } = s.room().bots_msg() else { panic!() };
        let bots: Vec<u16> = s.room().players.iter().filter(|p| p.1.bot.is_some()).map(|p| *p.0).collect();
        for k in 0..here.len() {
            let c = &here[k].0;
            let c = Client { id: c.id, out: c.out.clone() };
            let n = s.now;
            let at = |id: u16| {
                let a = n as f32 * 0.0004 + id as f32 * 1.3;
                ([a.sin() * 24.0, 3.0, a.cos() * 24.0], [a.cos() * 9.6, 0.0, -a.sin() * 9.6])
            };
            let (p, v) = at(c.id);
            pose(&mut s, &c, p, v);
            if c.id == host {
                for b in &bots {
                    let (pos, vel) = at(*b);
                    let st = State { t: n, epoch: s.room().epoch, pos, vel, flags: F_ARMED, rot: [0.0, 0.0, 0.0, 1.0], ..Default::default() };
                    s.send(&c, C2S::Bot(*b, Box::new(C2S::State(st))));
                }
            }
            if rnd(20) == 0 {
                hit(&mut s, &c, (i / 7) as u8 | 1, AHEAD, 9.0, 0);
                let victim = here[rnd(here.len() as u32) as usize].0.id;
                s.send(&c, C2S::Cut { t: n, victim, seen: n, at: p });
            }
            if i % 15 == 0 {
                assert!(c.got().iter().all(|m| m.encode().len() < 8_192));
            }
        }
        let t = std::time::Instant::now();
        s.w.tick(s.now, i);
        slowest = slowest.max(t.elapsed());
        let r = s.room();
        if r.epoch != epoch {
            (epoch, changes) = (r.epoch, changes + 1);
        }
        played[r.mini.here.game as usize] += 1;
        assert!(here.is_empty() || r.phase == P_RUNNING);
        most = most.max(r.players.len());
        if here.is_empty() {
            empty += 1;
            assert_eq!(r.players.len(), 0, "bots stay for nobody");
        }
        assert!(r.players.len() <= 9 && r.seats.len() <= 64 && r.mini.touches.len() <= 256);
    }
    println!("{joins} joins, {leaves} leaves, {votes} votes, {changes} games, {} min empty, {most} at once, slowest tick {slowest:?}, min per game {:?}", empty / 1800, played.map(|p| p / 1800));
    assert!(changes > 30 && joins > 40 && played.iter().all(|p| *p > 0));
}
