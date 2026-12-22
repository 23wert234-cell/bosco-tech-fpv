use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const MAGIC: [u8; 4] = *b"BTMP";
const PKT_LEN: usize = 44; // 4 magic + 4 id + 4 room_hash + 32 (8 f32s: px,py,pz,qx,qy,qz,qw,rpm)

const MAPS: [&str; 22] = [
    "QuarryValley", "AlpineRide", "DesertLostTemple", "WinterMood", "SanCarlo",
    "Forges", "Stadium", "Alizol", "Bardwell", "CementFactory",
    "Luminy", "MegaBando", "Paris", "Disney", "Festival",
    "Rudersdorf", "ChinaRace", "61RA", "IronMine", "OderTwins",
    "SpecialBeef", "Fjordland",
];

struct Peer {
    room: u32,
    pkt: [u8; PKT_LEN],
    last_seen: Instant,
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
        while picked.len() < 3 && guard < 100 {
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

    fn counts(&self) -> [usize; 3] {
        let mut c = [0usize; 3];
        for &v in self.votes.values() {
            if v < 3 {
                c[v] += 1;
            }
        }
        c
    }

    fn cast(&mut self, voter: u32, choice: usize) {
        if choice < 3 {
            self.votes.insert(voter, choice);
        }
    }

    fn roll_winner(&mut self) {
        let c = self.counts();
        let best = if c[1] > c[0] && c[1] >= c[2] {
            1
        } else if c[2] > c[0] && c[2] > c[1] {
            2
        } else {
            0
        };
        if c[best] > 0 {
            self.current = self.candidates[best].clone();
        }
        self.pick_three();
    }

    fn to_json(&self, mode: &str) -> String {
        let c = self.counts();
        format!(
            "{{\"mode\":\"{mode}\",\"current\":\"{}\",\"candidates\":[\"{}\",\"{}\",\"{}\"],\"votes\":[{},{},{}]}}\n",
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
    vote: Arc<Mutex<VoteState>>,
    mode: Arc<String>,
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

        let mut content_len = 0usize;
        let mut keep_alive = true;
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
                } else if k == "connection" && v.eq_ignore_ascii_case("close") {
                    keep_alive = false;
                }
            }
        }

        let mut body = vec![0u8; content_len.min(1024)];
        if content_len > 0 && content_len <= 1024 {
            if reader.read_exact(&mut body).is_err() {
                break;
            }
        }

        let conn_hdr = if keep_alive { "keep-alive" } else { "close" };

        if method == "POST" && path == "/sync" && body.len() == PKT_LEN && body[..4] == MAGIC {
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
                        pkt,
                        last_seen: Instant::now(),
                    },
                );
                for (&other_id, other) in map.iter() {
                    if other_id != id && other.room == room {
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
        } else if method == "POST" && path.starts_with("/vote") {
            let voter = query_param(path, "id").and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
            let choice = query_param(path, "choice").and_then(|v| v.parse::<usize>().ok());
            let json = {
                let mut v = vote.lock().unwrap();
                if let Some(ch) = choice {
                    v.cast(voter, ch);
                }
                v.to_json(&mode)
            };
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: {conn_hdr}\r\nCache-Control: no-store\r\n\r\n",
                json.len()
            );
            if stream.write_all(hdr.as_bytes()).is_err() || stream.write_all(json.as_bytes()).is_err() {
                break;
            }
        } else if method == "GET" && path == "/vote/roll" {
            let json = {
                let mut v = vote.lock().unwrap();
                v.roll_winner();
                v.to_json(&mode)
            };
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: {conn_hdr}\r\nCache-Control: no-store\r\n\r\n",
                json.len()
            );
            if stream.write_all(hdr.as_bytes()).is_err() || stream.write_all(json.as_bytes()).is_err() {
                break;
            }
        } else if method == "GET" && path.starts_with("/vote") {
            let json = vote.lock().unwrap().to_json(&mode);
            let hdr = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: {conn_hdr}\r\nCache-Control: no-store\r\n\r\n",
                json.len()
            );
            if stream.write_all(hdr.as_bytes()).is_err() || stream.write_all(json.as_bytes()).is_err() {
                break;
            }
        } else if method == "GET" && (path == "/" || path == "/health") {
            let count = {
                let mut map = peers.lock().unwrap();
                map.retain(|_, p| p.last_seen.elapsed() < Duration::from_secs(5));
                map.len()
            };
            let msg = format!("Bosco Tech FPV [{mode}] Multiplayer Relay OK — {count} pilots online\n");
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
    let vote: Arc<Mutex<VoteState>> = Arc::new(Mutex::new(VoteState::new()));

    for incoming in listener.incoming() {
        if let Ok(stream) = incoming {
            let peers = Arc::clone(&peers);
            let vote = Arc::clone(&vote);
            let mode = Arc::clone(&mode);
            std::thread::spawn(move || handle_client(stream, peers, vote, mode));
        }
    }
}
