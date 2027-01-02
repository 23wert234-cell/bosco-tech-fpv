use super::*;
use crate::bots::tests::Land;

const DT: f32 = 1.0 / 60.0;

fn lock() -> std::sync::MutexGuard<'static, ()> {
    crate::TEST_GLOBALS.lock().unwrap_or_else(|e| e.into_inner())
}

fn seen(kind: u8) -> Seen {
    Seen { kind, side: 1, way: 0, at: vec3(10.0, 5.0, -20.0), yaw: 0.7, pitch: 0.0, bits: rules::T_ALIVE, s: 0.0, v: 0.0, t: 0, shown: 0.0, lock: 0, aim: (0.0, 0.0), wreck: None, known: false }
}

#[test]
fn a_net_and_a_cage_are_open_at_the_back_only() {
    for (kind, out, at) in [(field::POST, 9.0, 1.0), (field::CARRIER, 7.0, 1.2)] {
        let t = seen(kind);
        let world = |p: Vec3| t.at + Quat::from_rotation_y(t.yaw) * p;
        let edge = if kind == field::POST { 4.6 } else { 3.5 };
        // just inside from behind: nothing yet; from the front and above: the net
        assert!(!t.stops(world(vec3(0.3, at, out)), world(vec3(0.3, at, edge))), "behind {kind}");
        assert!(t.stops(world(vec3(0.3, at, -out)), world(vec3(0.3, at, -edge))), "front {kind}");
        assert!(t.stops(world(vec3(0.0, 12.0, 0.0)), world(vec3(0.0, 3.3, 0.0))) == (kind == field::POST), "above {kind}");
        assert!(t.stops(world(vec3(-out, at, 1.0)), world(vec3(-1.7, at, 1.0))), "side {kind}");
        // all the way in
        assert!(t.stops(world(vec3(0.0, at, 4.0)), world(vec3(0.0, at, 2.0))));
        // open after a first hit
        let t = Seen { bits: rules::T_ALIVE | rules::T_OPEN, ..seen(kind) };
        assert!(!t.stops(world(vec3(0.0, at, -out)), world(vec3(0.0, at, -edge - 0.3))));
        let t = Seen { bits: 0, ..seen(kind) };
        assert!(!t.stops(world(vec3(0.0, at, 4.0)), world(vec3(0.0, at, 0.0))));
    }
}

#[test]
fn the_link_is_heard_and_seen_before_it_is_gone() {
    let mut f = FrontGame::silent();
    (f.have, f.off) = (Some(rules::RADIO), true);
    let mut at = |l: f32, soft: bool| {
        f.link.1 = l;
        // over a while, as it flickers
        let s: Vec<f32> = (0..300).map(|i| {
            f.time = i as f32 * 0.05;
            f.signal(soft).unwrap()
        }).collect();
        (s.iter().sum::<f32>() / 300.0, s.iter().copied().fold(1.0, f32::min), f.lq())
    };
    assert!(at(0.9, false).1 > 0.9 && at(0.9, false).2 == 100);
    let (mid, low) = (at(0.3, false), at(0.1, false));
    assert!(mid.1 > 0.5 && mid.0 < 0.75 && mid.2 == 100, "{mid:?}");
    assert!(low.1 < 0.05 && low.0 < 0.3 && low.2 < 60, "{low:?}");
    assert!(at(0.0, false).2 >= 18, "the last of the sticks stays");
    // for those who can't stand flicker it is even
    let soft = at(0.1, true);
    assert!((soft.0 - soft.1).abs() < 0.01 && soft.0 < 0.6);
    f.have = Some(rules::FIBRE);
    assert!(f.signal(false).is_none() && f.lq() == 100);
}

#[test]
fn models_stand_on_the_ground_and_stay_cheap() {
    let m = models::Models::new();
    for (k, size) in field::SIZE.iter().enumerate() {
        for g in [&m.whole[k], &m.burnt[k]] {
            let (a, b) = g.v.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), v| (a.min(v.position), b.max(v.position)));
            assert!(g.i.iter().all(|&i| (i as usize) < g.v.len()) && g.v.iter().all(|v| v.position.is_finite() && v.normal.is_finite()));
            assert!(a.y < 0.1 && a.y > -0.5, "{k}: {a}");
            println!("{}: {} corners, {a:.1} to {b:.1}", hud::NAMES[k], g.v.len());
            assert!(g.v.len() < 12_000);
            assert!(b.y < size[1] + 2.5);
        }
    }
    println!("net {} cage {} tunnel {} dugout {} mast {}", m.net.v.len(), m.cage.v.len(), models::tunnel().v.len(), models::dugout().v.len(), models::mast().v.len());
    assert!(m.net.v.len() < 9_000 && m.cage.v.len() < 4_000);
}

#[test]
fn noises_are_loud_enough_and_do_not_click() {
    for s in sound::ALL {
        let w = sound::make(s);
        let v: Vec<f32> = w[44..].chunks(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
        let rms = (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt();
        assert!((0.02..0.5).contains(&rms), "{s:?} {rms}");
        if s != Snd::Hiss {
            assert!(v[v.len() - 1].abs() < 0.05, "{s:?}");
        }
    }
}

/// A round against bots in this program: a field is laid, the drone is given
/// out, and who comes in from behind destroys a post.
#[test]
fn a_solo_front_from_the_dugout_to_the_post() {
    let _g = lock();
    let map = crate::local::MAPS.into_iter().find(|m| crate::local::allowed(m, FRONT)).unwrap();
    let land = Land::new(map);
    let mut trees = land.scene().obstacles.to_vec();
    let mut mp = NetClient::solo_front(map, 7, 0, "ME", [5; 11]);
    let (mut f, mut d, mut fx) = (FrontGame::silent(), Drone::new(), pvp::Pvp::silent());
    d.pos = active_pad().0;
    for _ in 0..30 {
        mp.poll(DT);
    }
    assert_eq!(mp.map_to_load(), Some(map));
    mp.loaded(map, &[]);
    mp.give_land(|| crate::solid_make::land(&land.scene()));
    let (mut flew, mut hit, mut way, mut t) = (false, false, 0usize, 0.0f32);
    let mut kinds = Vec::new();
    for i in 0..60 * 90 {
        mp.poll(DT);
        // another kind for a moment, then back
        let keys = Keys { pick: if i == 200 { Some(1) } else if i == 260 { Some(0) } else { None }, ..Keys::default() };
        let todo = f.step(&mut mp, &d, keys, land.scene().terr, &mut trees, &mut fx, DT, 0.0);
        if todo.place {
            f.place(&mut d, &mp, land.scene().terr);
        }
        if let Some(fell) = todo.fell {
            println!("fell: {} at {:.0}", fell.text, d.pos);
            f.place(&mut d, &mp, land.scene().terr);
            way = 0;
        }
        if f.have.is_some() && kinds.last() != Some(&f.have) {
            kinds.push(f.have);
        }
        f.keep(&mut d, &mp);
        if f.field.is_some() && !f.holds(&mp) {
            // over the field, behind the nearest post of the others, and in
            let p = f.things.iter().filter(|t| t.kind == field::POST && t.side != f.side).min_by(|a, b| a.at.distance(Vec3::ZERO).total_cmp(&b.at.distance(Vec3::ZERO))).unwrap();
            let (at, q) = (p.at, Quat::from_rotation_y(p.yaw));
            let stops = [d.pos.with_y(at.y + 24.0), at + Vec3::Y * 24.0 + q * vec3(0.0, 0.0, 22.0), at + q * vec3(0.0, 1.2, 14.0), at + q * vec3(0.0, 1.0, 0.0)];
            let to = stops[way];
            let v = (to - d.pos).clamp_length_max(18.0 * DT);
            (d.pos, d.vel, d.on_pad, d.armed) = (d.pos + v, v / DT, false, true);
            flew = true;
            if d.pos.distance(to) < 0.1 && way < 3 {
                way += 1;
            }
            if f.hits(&d, &mp) {
                assert!(f.charged());
                mp.send_blast(d.pos, boom::Style { kind: 0, size: 0 }, &[]);
                d.crash_t = 1.0;
                hit = true;
            }
        }
        let flags = f.flags(&d);
        mp.send_state(&d, 0, flags, [0.0; 3]);
        if hit {
            t += DT;
            if t > 1.0 {
                break;
            }
        }
    }
    let me = mp.mini.scores.iter().find(|t| t.id == mp.id).unwrap();
    println!("{map}: side {}, line {:.1}, {} points, note {:?}, drones {kinds:?}", f.side, f.line, me.score, f.note.0);
    assert!(flew && hit && me.score >= 9 && f.things.iter().any(|t| t.wreck.is_some()));
    assert!(kinds.starts_with(&[Some(0), Some(1), Some(0)]), "{kinds:?}");
    assert!(trees.iter().filter(|o| o.sp == Species::DeadTree).count() > 8);
    places::leave();
}
