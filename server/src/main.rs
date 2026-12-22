use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const MAGIC: [u8; 4] = *b"BTMP";
const PKT_LEN: usize = 44; // 4 magic + 4 id + 4 room_hash + 32 (8 f32s: px,py,pz,qx,qy,qz,qw,rpm)

const MAPS: [&str; 23] = [
    "QuarryValley", "AlpineRide", "DesertLostTemple", "WinterMood", "SanCarlo",
    "Forges", "Stadium", "Alizol", "Bardwell", "CementFactory",
    "Luminy", "MegaBando", "Paris", "Disney", "Festival",
    "Rudersdorf", "ChinaRace", "61RA", "IronMine", "OderTwins",
    "SpecialBeef", "Fjordland", "BlockWorld",
];

struct Peer {
    room: u32,
    mode: String,
    pkt: [u8; PKT_LEN],
    last_seen: Instant,
}

const MAX_BLAST_EVENTS: usize = 512;

struct BlastEvent {
    seq: u64,
    room: u32,
    sender: u32,
    x: f32,
    y: f32,
    z: f32,
}

struct BlastState {
    next_seq: u64,
    events: Vec<BlastEvent>,
}

impl BlastState {
    fn new() -> Self {
        Self { next_seq: 1, events: Vec::new() }
    }

    fn record(&mut self, room: u32, sender: u32, x: f32, y: f32, z: f32) -> u64 {
        if !x.is_finite() || !y.is_finite() || !z.is_finite() {
            return self.next_seq.saturating_sub(1);
        }
        let seq = self.next_seq;
        self.next_seq += 1;
        self.events.push(BlastEvent { seq, room, sender, x, y, z });
        if self.events.len() > MAX_BLAST_EVENTS {
            let extra = self.events.len() - MAX_BLAST_EVENTS;
            self.events.drain(..extra);
        }
        seq
    }

    fn clear(&mut self) {
        self.events.clear();
    }

    fn since_json(&self, room: u32, since: u64) -> String {
        let mut latest = since;
        let mut items = Vec::new();
        for e in &self.events {
            if e.room == room && e.seq > since {
                if e.seq > latest {
                    latest = e.seq;
                }
                items.push(format!(
                    "{{\"seq\":{},\"id\":{},\"x\":{:.3},\"y\":{:.3},\"z\":{:.3}}}",
                    e.seq, e.sender, e.x, e.y, e.z
                ));
            }
        }
        let seq_out = self.next_seq.saturating_sub(1).max(latest);
        format!("{{\"seq\":{seq_out},\"blasts\":[{}]}}\n", items.join(","))
    }
}

fn norm_mode(raw: Option<&str>, fallback: &str) -> String {
    match raw.unwrap_or("").trim().to_ascii_uppercase().as_str() {
        "RACING" | "FREESTYLE" | "KAMIKAZE" => raw.unwrap().trim().to_ascii_uppercase(),
        _ => fallback.trim().to_ascii_uppercase(),
    }
}

fn count_mode_peers(map: &HashMap<u32, Peer>, mode: &str) -> usize {
    map.values().filter(|p| p.mode == mode).count()
}

fn needed_votes(online: usize) -> usize {
    if online <= 1 {
        1
    } else {
        // Exact ceil(online * 0.51): e.g. 2->2, 3->2, 4->3, 5->3, 6->4, 10->6
        (online * 51 + 99) / 100
    }
}

struct VoteState {
    current: String,
    candidates: [String; 3],
    votes: HashMap<u32, usize>,
    rng: u64,
}

impl VoteState {
    fn new() -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        let mut s = Self {
            current: "QuarryValley".to_string(),
            candidates: ["AlpineRide".to_string(), "SanCarlo".to_string(), "Paris".to_string()],
            votes: HashMap::new(),
            rng: seed | 1,
        };
        s.pick_three();
        s
    }

    fn next_rand(&mut self) -> usize {
        self.rng = self.rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.rng >> 33) as usize
    }

    fn pick_three(&mut self) {
        let mut picked: Vec<&str> = Vec::with_capacity(3);
        let mut guard = 0;
        while picked.len() < 3 && guard < 200 {
            guard += 1;
            let m = MAPS[self.next_rand() % MAPS.len()];
            if m != self.current && !picked.contains(&m) {
                picked.push(m);
            }
        }
        if picked.len() == 3 {
            self.candidates = [picked[0].to_string(), picked[1].to_string(), picked[2].to_string()];
        }
        self.votes.clear();
    }

    fn prune_voters(&mut self, active: &HashMap<u32, Peer>, mode: &str) {
        self.votes
            .retain(|id, _| active.get(id).is_some_and(|p| p.mode == mode));
    }

    fn counts(&self) -> [usize; 3] {
        let mut c = [0usize; 3];
        for &v in self.votes.values() {
            if v < 3 {
                c[v] += 1;
            }
        }
        c
    }

    /// Cast a vote for one of the 3 random candidates. Returns `true` if this
    /// vote triggered an immediate map change (solo control or >= 51% majority).
    fn cast(&mut self, voter: u32, choice: usize, online: usize) -> bool {
        if choice >= 3 {
            return false;
        }
        self.votes.insert(voter, choice);
        let needed = needed_votes(online);
        let c = self.counts();
        if c[choice] >= needed {
            self.current = self.candidates[choice].clone();
            self.pick_three();
            return true;
        }
        false
    }

    /// Direct map change — only permitted when 1 person (or fewer) is online.
    fn set_solo(&mut self, map_name: &str, online: usize) -> bool {
        if online > 1 {
            return false;
        }
        if !MAPS.contains(&map_name) {
            return false;
        }
        self.current = map_name.to_string();
        self.pick_three();
        true
    }

    fn roll_winner(&mut self, online: usize) -> bool {
        let needed = needed_votes(online);
        let c = self.counts();
        let best = if c[1] > c[0] && c[1] >= c[2] {
            1
        } else if c[2] > c[0] && c[2] > c[1] {
            2
        } else {
            0
        };
        if c[best] >= needed {
            self.current = self.candidates[best].clone();
            self.pick_three();
            return true;
        }
        false
    }

    fn to_json(&self, mode: &str, online: usize, changed: bool) -> String {
        let c = self.counts();
        let eff_online = online.max(1);
        let needed = needed_votes(eff_online);
        format!(
            "{{\"mode\":\"{mode}\",\"current\":\"{}\",\"candidates\":[\"{}\",\"{}\",\"{}\"],\"votes\":[{},{},{}],\"online\":{eff_online},\"needed\":{needed},\"solo_control\":false,\"changed\":{changed}}}\n",
            self.current, self.candidates[0], self.candidates[1], self.candidates[2], c[0], c[1], c[2]
        )
    }
}

fn query_param<'a>(path: &'a str, key: &str) -> Option<&'a str> {
    let (_, q) = path.split_once('?')?;
    for pair in q.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                return Some(v);
            }
        }
    }
    None
}

fn handle_client(
    mut stream: TcpStream,
    peers: Arc<Mutex<HashMap<u32, Peer>>>,
    votes: Arc<Mutex<HashMap<String, VoteState>>>,
    blasts: Arc<Mutex<HashMap<String, BlastState>>>,
    default_mode: Arc<String>,
) {
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

    let Ok(cloned) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(cloned);

    loop {
        let mut req_line = String::new();
        match reader.read_line(&mut req_line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let req_line = req_line.trim_end();
        if req_line.is_empty() {
            continue;
        }
        let mut parts = req_line.split_whitespace();
        let method = parts.next().unwrap_or("");
        let path = parts.next().unwrap_or("/");
        let version = parts.next().unwrap_or("HTTP/1.1");
        let route = path.split_once('?').map_or(path, |(r, _)| r);

        let mut content_len = 0usize;
        let mut keep_alive = version.eq_ignore_ascii_case("HTTP/1.1");
        loop {
            let mut line = String::new();
            match reader.read_line(&mut line) {
                Ok(0) | Err(_) => return,
                Ok(_) => {}
            }
            let t = line.trim();
            if t.is_empty() {
                break;
            }
            if let Some((k, v)) = t.split_once(':') {
                let k = k.trim().to_ascii_lowercase();
                let v = v.trim();
                if k == "content-length" {
                    content_len = v.parse().unwrap_or(0);
                } else if k == "connection" {
                    if v.eq_ignore_ascii_case("close") {
                        keep_alive = false;
                    } else if v.eq_ignore_ascii_case("keep-alive") {
                        keep_alive = true;
                    }
                }
            }
        }

        if content_len > 1024 {
            let msg = b"Payload Too Large\n";
            let hdr = format!(
                "HTTP/1.1 413 Payload Too Large\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                msg.len()
            );
            let _ = stream.write_all(hdr.as_bytes());
            let _ = stream.write_all(msg);
            break;
        }

        let mut body = vec![0u8; content_len];
        if content_len > 0 && reader.read_exact(&mut body).is_err() {
            break;
        }

        let conn_hdr = if keep_alive { "keep-alive" } else { "close" };
        let req_mode = norm_mode(query_param(path, "mode"), &default_mode);

        if method == "POST" && route == "/sync" && body.len() == PKT_LEN && body[..4] == MAGIC {
            let id = u32::from_le_bytes(body[4..8].try_into().unwrap());
            let room = u32::from_le_bytes(body[8..12].try_into().unwrap());
            let mut pkt = [0u8; PKT_LEN];
            pkt.copy_from_slice(&body[..PKT_LEN]);

            let mut out = Vec::new();
            {
                let mut map = peers.lock().unwrap();
                map.retain(|_, p| p.last_seen.elapsed() < Duration::from_secs(5));
                map.insert(
                    id,
                    Peer {
                        room,
                        mode: req_mode.clone(),
                        pkt,
                        last_seen: Instant::now(),
                    },
                );
                for (&other_id, other) in map.iter() {
                    if other_id != id && other.mode == req_mode && other.room == room {
                        out.extend_from_slice(&other.pkt);
                    }
                }
            }

            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: {conn_hdr}\r\nCache-Control: no-store\r\n\r\n",
                out.len()
            );
            if stream.write_all(hdr.as_bytes()).is_err() || stream.write_all(&out).is_err() {
                break;
            }
        } else if method == "POST" && route == "/leave" {
            let id = query_param(path, "id").and_then(|v| v.parse::<u32>().ok());
            if let Some(pid) = id {
                let mut map = peers.lock().unwrap();
                map.remove(&pid);
                map.retain(|_, p| p.last_seen.elapsed() < Duration::from_secs(5));
                let mut vmap = votes.lock().unwrap();
                for (m, v) in vmap.iter_mut() {
                    v.prune_voters(&map, m);
                }
            }
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 3\r\nConnection: {conn_hdr}\r\nCache-Control: no-store\r\n\r\nOK\n"
            );
            if stream.write_all(hdr.as_bytes()).is_err() {
                break;
            }
        } else if method == "POST" && route == "/vote/set" {
            // Direct map overrides are disabled: all map changes go through the 3-choice vote.
            let json = {
                let mut map = peers.lock().unwrap();
                map.retain(|_, p| p.last_seen.elapsed() < Duration::from_secs(5));
                let online = count_mode_peers(&map, &req_mode);
                let mut vmap = votes.lock().unwrap();
                let v = vmap.entry(req_mode.clone()).or_insert_with(VoteState::new);
                v.prune_voters(&map, &req_mode);
                v.to_json(&req_mode, online, false)
            };
            let hdr = format!(
                "HTTP/1.1 403 Forbidden\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: {conn_hdr}\r\nCache-Control: no-store\r\n\r\n",
                json.len()
            );
            if stream.write_all(hdr.as_bytes()).is_err() || stream.write_all(json.as_bytes()).is_err() {
                break;
            }
        } else if method == "POST" && route == "/vote" {
            let voter = query_param(path, "id").and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
            let choice = query_param(path, "choice").and_then(|v| v.parse::<usize>().ok());
            let json = {
                let mut map = peers.lock().unwrap();
                map.retain(|_, p| p.last_seen.elapsed() < Duration::from_secs(5));
                let online = count_mode_peers(&map, &req_mode);
                let mut vmap = votes.lock().unwrap();
                let v = vmap.entry(req_mode.clone()).or_insert_with(VoteState::new);
                v.prune_voters(&map, &req_mode);
                let changed = if let Some(ch) = choice {
                    v.cast(voter, ch, online)
                } else {
                    false
                };
                if changed {
                    if let Some(bs) = blasts.lock().unwrap().get_mut(&req_mode) {
                        bs.clear();
                    }
                }
                v.to_json(&req_mode, online, changed)
            };
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: {conn_hdr}\r\nCache-Control: no-store\r\n\r\n",
                json.len()
            );
            if stream.write_all(hdr.as_bytes()).is_err() || stream.write_all(json.as_bytes()).is_err() {
                break;
            }
        } else if method == "GET" && route == "/vote/roll" {
            let json = {
                let mut map = peers.lock().unwrap();
                map.retain(|_, p| p.last_seen.elapsed() < Duration::from_secs(5));
                let online = count_mode_peers(&map, &req_mode);
                let mut vmap = votes.lock().unwrap();
                let v = vmap.entry(req_mode.clone()).or_insert_with(VoteState::new);
                v.prune_voters(&map, &req_mode);
                let changed = v.roll_winner(online);
                if changed {
                    if let Some(bs) = blasts.lock().unwrap().get_mut(&req_mode) {
                        bs.clear();
                    }
                }
                v.to_json(&req_mode, online, changed)
            };
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: {conn_hdr}\r\nCache-Control: no-store\r\n\r\n",
                json.len()
            );
            if stream.write_all(hdr.as_bytes()).is_err() || stream.write_all(json.as_bytes()).is_err() {
                break;
            }
        } else if method == "GET" && route == "/vote" {
            let json = {
                let mut map = peers.lock().unwrap();
                map.retain(|_, p| p.last_seen.elapsed() < Duration::from_secs(5));
                let online = count_mode_peers(&map, &req_mode);
                let mut vmap = votes.lock().unwrap();
                let v = vmap.entry(req_mode.clone()).or_insert_with(VoteState::new);
                v.prune_voters(&map, &req_mode);
                v.to_json(&req_mode, online, false)
            };
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: {conn_hdr}\r\nCache-Control: no-store\r\n\r\n",
                json.len()
            );
            if stream.write_all(hdr.as_bytes()).is_err() || stream.write_all(json.as_bytes()).is_err() {
                break;
            }
        } else if method == "POST" && route == "/blast" {
            let sender = query_param(path, "id").and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
            let room = query_param(path, "room").and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
            let x = query_param(path, "x").and_then(|v| v.parse::<f32>().ok()).unwrap_or(f32::NAN);
            let y = query_param(path, "y").and_then(|v| v.parse::<f32>().ok()).unwrap_or(f32::NAN);
            let z = query_param(path, "z").and_then(|v| v.parse::<f32>().ok()).unwrap_or(f32::NAN);
            let seq = {
                let mut bmap = blasts.lock().unwrap();
                let bs = bmap.entry(req_mode.clone()).or_insert_with(BlastState::new);
                bs.record(room, sender, x, y, z)
            };
            let json = format!("{{\"seq\":{seq}}}\n");
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: {conn_hdr}\r\nCache-Control: no-store\r\n\r\n",
                json.len()
            );
            if stream.write_all(hdr.as_bytes()).is_err() || stream.write_all(json.as_bytes()).is_err() {
                break;
            }
        } else if method == "GET" && route == "/blasts" {
            let room = query_param(path, "room").and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
            let since = query_param(path, "since").and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
            let json = {
                let mut bmap = blasts.lock().unwrap();
                let bs = bmap.entry(req_mode.clone()).or_insert_with(BlastState::new);
                bs.since_json(room, since)
            };
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: {conn_hdr}\r\nCache-Control: no-store\r\n\r\n",
                json.len()
            );
            if stream.write_all(hdr.as_bytes()).is_err() || stream.write_all(json.as_bytes()).is_err() {
                break;
            }
        } else if method == "GET" && (route == "/" || route == "/health") {
            let count = {
                let mut map = peers.lock().unwrap();
                map.retain(|_, p| p.last_seen.elapsed() < Duration::from_secs(5));
                map.len()
            };
            let msg = format!("Bosco Tech FPV [{}] Multiplayer Relay OK — {count} pilots online\n", *default_mode);
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: {conn_hdr}\r\nCache-Control: no-store\r\n\r\n",
                msg.len()
            );
            if stream.write_all(hdr.as_bytes()).is_err() || stream.write_all(msg.as_bytes()).is_err() {
                break;
            }
        } else {
            let msg = b"Not Found\n";
            let hdr = format!(
                "HTTP/1.1 404 Not Found\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: {conn_hdr}\r\n\r\n",
                msg.len()
            );
            if stream.write_all(hdr.as_bytes()).is_err() || stream.write_all(msg).is_err() {
                break;
            }
        }

        if !keep_alive {
            break;
        }
    }
}

fn main() {
    let bind_addr = std::env::var("MP_BIND").unwrap_or_else(|_| "0.0.0.0:7777".to_string());
    let mode = Arc::new(std::env::var("MP_MODE").unwrap_or_else(|_| "ALL".to_string()));
    let listener = TcpListener::bind(&bind_addr).expect("bind TCP socket");
    println!("Bosco Tech FPV [{}] HTTP/TCP multiplayer relay listening on {bind_addr}", *mode);

    let peers: Arc<Mutex<HashMap<u32, Peer>>> = Arc::new(Mutex::new(HashMap::new()));
    let votes: Arc<Mutex<HashMap<String, VoteState>>> = Arc::new(Mutex::new(HashMap::new()));
    let blasts: Arc<Mutex<HashMap<String, BlastState>>> = Arc::new(Mutex::new(HashMap::new()));

    for incoming in listener.incoming() {
        if let Ok(stream) = incoming {
            let peers = Arc::clone(&peers);
            let votes = Arc::clone(&votes);
            let blasts = Arc::clone(&blasts);
            let mode = Arc::clone(&mode);
            std::thread::spawn(move || handle_client(stream, peers, votes, blasts, mode));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needed_votes_enforces_51_percent_and_solo_control() {
        assert_eq!(needed_votes(0), 1);
        assert_eq!(needed_votes(1), 1);
        assert_eq!(needed_votes(2), 2);
        assert_eq!(needed_votes(3), 2);
        assert_eq!(needed_votes(4), 3);
        assert_eq!(needed_votes(5), 3);
        assert_eq!(needed_votes(10), 6);
    }

    #[test]
    fn vote_state_solo_full_control_and_majority_roll() {
        let mut v = VoteState::new();
        assert_eq!(v.candidates.len(), 3);
        assert!(v.set_solo("Paris", 1));
        assert_eq!(v.current, "Paris");
        assert!(!v.set_solo("Disney", 2));
        assert_eq!(v.current, "Paris");

        let target = v.candidates[1].clone();
        assert!(!v.cast(10, 1, 3), "1/3 = 33% must not change");
        assert!(v.cast(11, 1, 3), "2/3 = 66% >= 51% changes map");
        assert_eq!(v.current, target);
    }

    #[test]
    fn prune_voters_clears_stale_votes_and_isolates_modes() {
        let mut v = VoteState::new();
        assert!(!v.cast(1, 0, 2));
        assert_eq!(v.counts(), [1, 0, 0]);
        let empty: HashMap<u32, Peer> = HashMap::new();
        v.prune_voters(&empty, "RACING");
        assert_eq!(v.counts(), [0, 0, 0], "stale votes cleared when room empties");

        let mut peers = HashMap::new();
        peers.insert(1, Peer { room: 1, mode: "RACING".to_string(), pkt: [0u8; PKT_LEN], last_seen: Instant::now() });
        peers.insert(2, Peer { room: 2, mode: "KAMIKAZE".to_string(), pkt: [0u8; PKT_LEN], last_seen: Instant::now() });
        assert_eq!(count_mode_peers(&peers, "RACING"), 1);
        assert_eq!(count_mode_peers(&peers, "KAMIKAZE"), 1);
        assert!(!v.cast(2, 0, 2));
        v.prune_voters(&peers, "RACING");
        assert_eq!(v.counts(), [0, 0, 0], "votes from other modes pruned");
        assert_eq!(norm_mode(Some("kamikaze"), "RACING"), "KAMIKAZE");
        assert_eq!(norm_mode(Some("bogus"), "RACING"), "RACING");
    }

    #[test]
    fn blast_state_records_filters_and_clears() {
        let mut b = BlastState::new();
        let s1 = b.record(100, 7, 1.5, 2.5, -3.5);
        let _s2 = b.record(200, 8, 9.0, 9.0, 9.0);
        let s3 = b.record(100, 9, 4.0, 5.0, 6.0);
        let j = b.since_json(100, s1);
        assert!(j.contains(&format!("\"seq\":{s3}")));
        assert!(j.contains("\"id\":9"));
        assert!(!j.contains("\"id\":7"), "already seen seq filtered out");
        assert!(!j.contains("\"id\":8"), "other room filtered out");
        b.clear();
        let j2 = b.since_json(100, 0);
        assert!(j2.contains("\"blasts\":[]"));
    }
}
