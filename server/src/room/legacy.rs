//! Pilots of the game before protocol 2, who poll over HTTP. They are
//! players of the same rooms: same map, votes, aircraft and blasts. They
//! have no countdown, points or hits, so races don't wait for them.
use super::*;

/// "BTMP", u32 id, u32 hash of world and mode, 8 f32: position, quaternion, rpm
pub const PKT: usize = 44;
const MAGIC: [u8; 4] = *b"BTMP";
const GONE_MS: i32 = 5_000;
/// such a client doesn't say what it flies
const CRAFT: Craft = [5, 0, 0, 0, 0, 0, 0, 1, 1, 0, 2];

pub struct Old {
    pub id: u32,
    seen: u32,
}

fn hash(world: &str, mode: u8) -> u32 {
    let mode = [b'0' + mode];
    world.bytes().chain(*b":").chain(mode).fold(2166136261u32, |h, b| h.wrapping_mul(16777619) ^ b as u32)
}

/// Under which number old clients see a player.
pub(super) fn old_id(id: u16, p: &Player) -> u32 {
    p.old.as_ref().map_or(id as u32, |o| o.id)
}

impl Room {
    fn find_old(&self, id: u32) -> Option<u16> {
        self.players.iter().find(|(_, p)| p.old.as_ref().is_some_and(|o| o.id == id)).map(|p| *p.0)
    }

    pub(super) fn drop_old(&mut self, now: u32) {
        let gone: Vec<u16> =
            self.players.iter().filter(|(_, p)| p.old.as_ref().is_some_and(|o| since(now, o.seen) > GONE_MS)).map(|p| *p.0).collect();
        for id in gone {
            self.leave(id, now);
        }
    }
}

impl World {
    /// Takes in a pose and answers with everybody else's; None: room full.
    pub fn old_sync(&mut self, mode: u8, pkt: &[u8], now: u32) -> Option<Vec<u8>> {
        if pkt.len() != PKT || pkt[..4] != MAGIC {
            return Some(Vec::new());
        }
        let word = |i: usize| u32::from_le_bytes(pkt[i..i + 4].try_into().unwrap());
        let (old, world) = (word(4), word(8));
        self.rooms[mode as usize].drop_old(now);
        let id = match self.rooms[mode as usize].find_old(old) {
            Some(id) => id,
            None => {
                let id = self.join(mode, 0, &format!("PILOT {:04X}", old & 0xffff), CRAFT, 0, [0; 2], Arc::new(Out::nobody()), now).ok()?;
                self.rooms[mode as usize].players.get_mut(&id)?.old = Some(Old { id: old, seen: now });
                id
            }
        };
        let r = &mut self.rooms[mode as usize];
        let p = r.players.get_mut(&id)?;
        p.old.as_mut()?.seen = now;
        // still flying on another map
        if world != hash(&r.vote.current, mode) {
            return Some(Vec::new());
        }
        let v: [f32; 8] = std::array::from_fn(|i| f32::from_bits(word(12 + i * 4)));
        let len = v[3..7].iter().map(|q| q * q).sum::<f32>().sqrt();
        if v.iter().all(|x| x.is_finite() && x.abs() < 50_000.0) && len > 0.5 {
            let pos = [v[0], v[1], v[2]];
            let mut s = State { t: now, epoch: r.epoch, pos, rot: [3, 4, 5, 6].map(|i| v[i] / len), rpm: v[7].clamp(0.0, 1.0), ..Default::default() };
            if let Some(l) = p.state {
                // the speed isn't sent either
                let dt = since(now, l.t).max(1) as f32 / 1000.0;
                let d = [0, 1, 2].map(|i| pos[i] - l.pos[i]);
                let far = d.iter().map(|x| x * x).sum::<f32>().sqrt();
                s.jump = l.jump;
                if far > 5.0 + 100.0 * dt {
                    s.jump = l.jump.wrapping_add(1);
                } else if dt < 1.0 {
                    s.vel = d.map(|x| x / dt);
                }
            }
            s.flags = if s.rpm > 0.15 { F_ARMED } else { 0 } | if p.down.is_some_and(|d| since(now, d) < 1500) { F_CRASHED } else { 0 };
            r.on_state(id, s, now);
        }
        let mut out = Vec::new();
        for (&i, p) in r.players.iter().filter(|p| *p.0 != id) {
            let Some(s) = p.state else { continue };
            out.extend(MAGIC);
            out.extend(old_id(i, p).to_le_bytes());
            out.extend(world.to_le_bytes());
            for x in s.pos.into_iter().chain(s.rot).chain([s.rpm]) {
                out.extend(x.to_le_bytes());
            }
        }
        Some(out)
    }

    pub fn old_leave(&mut self, old: u32, now: u32) {
        for r in &mut self.rooms {
            if let Some(id) = r.find_old(old) {
                r.leave(id, now);
            }
        }
    }

    /// State of the vote, after `cast`ing (pilot, choice) if there is one.
    pub fn old_vote(&mut self, mode: u8, cast: Option<(u32, usize)>, now: u32) -> String {
        let r = &mut self.rooms[mode as usize];
        r.drop_old(now);
        let mut changed = false;
        if let Some((id, c)) = cast.and_then(|(old, c)| Some((r.find_old(old)?, c))) {
            changed = r.on_vote(id, c, now);
        }
        let (v, n) = (&r.vote, r.players.len().max(1));
        let [a, b, c] = &v.candidates;
        format!(
            "{{\"mode\":\"{}\",\"current\":\"{}\",\"candidates\":[\"{a}\",\"{b}\",\"{c}\"],\"votes\":{:?},\"online\":{n},\"needed\":{},\"solo_control\":false,\"changed\":{changed}}}\n",
            ["RACING", "FREESTYLE", "KAMIKAZE"][mode as usize],
            v.current,
            v.counts(),
            needed_votes(n)
        )
    }

    pub fn old_blast(&mut self, mode: u8, old: u32, world: u32, pos: [f32; 3], now: u32) -> String {
        let r = &mut self.rooms[mode as usize];
        if let Some(id) = r.find_old(old).filter(|_| world == hash(&r.vote.current, mode) && pos.iter().all(|x| x.is_finite())) {
            r.on_blast(id, pos, MASK_UNKNOWN, LOOK_PLAIN, now);
        }
        format!("{{\"seq\":{}}}\n", r.blast_seq)
    }

    pub fn old_blasts(&self, mode: u8, world: u32, after: u64) -> String {
        let r = &self.rooms[mode as usize];
        let here = world == hash(&r.vote.current, mode);
        let list: Vec<String> = r
            .blasts
            .iter()
            .filter(|b| here && b.seq > after)
            .map(|b| format!("{{\"seq\":{},\"id\":{},\"x\":{:.3},\"y\":{:.3},\"z\":{:.3}}}", b.seq, b.old_id, b.pos[0], b.pos[1], b.pos[2]))
            .collect();
        format!("{{\"seq\":{},\"blasts\":[{}]}}\n", r.blast_seq.max(after), list.join(","))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pkt(id: u32, world: &str, mode: u8, x: f32) -> Vec<u8> {
        let mut p = MAGIC.to_vec();
        p.extend(id.to_le_bytes());
        p.extend(hash(world, mode).to_le_bytes());
        for v in [x, 5.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.5] {
            p.extend(v.to_le_bytes());
        }
        p
    }

    fn native(w: &mut World, mode: u8, key: u64, now: u32) -> u16 {
        let id = w.join(mode, key, "NEW", [0; 11], 0, [0; 2], Arc::new(Out::default()), now).unwrap();
        let epoch = w.rooms[mode as usize].epoch;
        w.message(mode, id, C2S::State(State { t: now, epoch, pos: [6.0, 5.0, 0.0], rot: [0.0, 0.0, 0.0, 1.0], ..Default::default() }), now);
        id
    }

    #[test]
    fn old_and_new_pilots_share_aircraft_votes_and_blasts() {
        let mut w = World::new(1);
        let new = native(&mut w, 2, 1, 1000);
        let seen = w.old_sync(2, &pkt(0xabcd_1234, "QuarryTerraces", 2, 0.0), 1000).unwrap();
        assert_eq!((seen.len(), &seen[4..8]), (PKT, &(new as u32).to_le_bytes()[..]));
        w.old_sync(2, &pkt(0xabcd_1234, "QuarryTerraces", 2, 1.0), 1100).unwrap();
        let p = w.rooms[2].players.values().find(|p| p.old.is_some()).unwrap();
        assert_eq!((p.name.as_str(), p.state.unwrap().vel[0].round()), ("PILOT 1234", 10.0));

        // an old pilot's blast: once in the log, a hit for the new one near it
        let room = hash("QuarryTerraces", 2);
        assert_eq!(w.old_blast(2, 0xabcd_1234, room, [1.0, 5.0, 0.0], 1200), "{\"seq\":1}\n");
        let msgs = w.rooms[2].players[&new].out.q.lock().unwrap().msgs.iter().filter_map(|m| S2C::decode(&m.1)).collect::<Vec<_>>();
        assert_eq!(msgs.iter().filter(|m| matches!(m, S2C::Blast { mask: MASK_UNKNOWN, old: false, look: LOOK_PLAIN, .. })).count(), 1);
        assert!(msgs.iter().any(|m| matches!(m, S2C::Hit { victim, .. } if *victim == new)));
        // a new pilot's reaches the old one, under the number of its aircraft
        w.message(2, new, C2S::Blast { pos: [6.5, 5.0, 0.0], mask: 0, look: [6, 2] }, 9000);
        let log = w.old_blasts(2, room, 1);
        assert_eq!(log, format!("{{\"seq\":2,\"blasts\":[{{\"seq\":2,\"id\":{new},\"x\":6.500,\"y\":5.000,\"z\":0.000}}]}}\n"));
        assert!(w.old_blasts(2, room, 0).contains("\"id\":2882343476"));
        assert!(w.old_blasts(2, room, 2).contains("[]") && w.old_blasts(2, room ^ 1, 0).contains("[]"));

        // gone after 5 s of silence; then one vote is enough
        w.old_sync(2, &pkt(7, "QuarryTerraces", 2, 0.0), 9000);
        assert!(w.old_vote(2, Some((7, 0)), 9000).contains("\"votes\":[1, 0, 0],\"online\":2,\"needed\":2"));
        let want = w.rooms[2].vote.candidates[0].clone();
        w.message(2, new, C2S::Vote(0), 9000);
        assert_eq!((w.rooms[2].vote.current == want, w.rooms[2].blasts.len()), (true, 0));
        w.old_leave(7, 9000);
        assert_eq!(w.players(), 1);
    }

    #[test]
    fn races_dont_wait_for_old_pilots() {
        let mut w = World::new(1);
        let mut now = 0;
        let mut run = |w: &mut World, ms: u32| {
            for _ in 0..ms / 100 {
                now += 100;
                w.old_sync(0, &pkt(7, "QuarryTerraces", 0, 0.0), now);
                w.tick(now, now / 33);
            }
            now
        };
        run(&mut w, 30_000);
        assert_eq!((w.rooms[0].phase, w.rooms[0].round), (P_WAIT, 0), "nobody races");
        let now = run(&mut w, 100);
        let id = native(&mut w, 0, 1, now);
        let now = run(&mut w, 6000);
        assert_eq!((w.rooms[0].phase, w.rooms[0].round), (P_RUNNING, 1));
        w.message(0, id, C2S::Gate { round: 1, n: 1, total: 1, t: now, penalty: 0 }, now);
        run(&mut w, 200);
        assert_eq!(w.rooms[0].phase, P_RESULTS);
        assert_eq!(w.rooms[0].standings().len(), 1);
    }
}
