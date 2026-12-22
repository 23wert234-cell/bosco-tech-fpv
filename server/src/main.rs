use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const MAGIC: [u8; 4] = *b"BTMP";
const PKT_LEN: usize = 44; // 4 magic + 4 id + 4 room_hash + 32 (8 f32s: px,py,pz,qx,qy,qz,qw,rpm)

struct Peer {
    room: u32,
    pkt: [u8; PKT_LEN],
    last_seen: Instant,
}

fn handle_client(mut stream: TcpStream, peers: Arc<Mutex<HashMap<u32, Peer>>>, mode: Arc<String>) {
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

    for incoming in listener.incoming() {
        if let Ok(stream) = incoming {
            let peers = Arc::clone(&peers);
            let mode = Arc::clone(&mode);
            std::thread::spawn(move || handle_client(stream, peers, mode));
        }
    }
}
