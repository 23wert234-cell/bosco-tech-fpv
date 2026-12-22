use std::collections::HashMap;
use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

const MAGIC: [u8; 4] = *b"BTMP";
const PKT_LEN: usize = 44; // 4 magic + 4 id + 4 world_hash + 32 (8 f32s: px,py,pz,qx,qy,qz,qw,rpm)

struct Peer {
    id: u32,
    world: u32,
    pkt: [u8; PKT_LEN],
    last_seen: Instant,
}

fn main() {
    let bind_addr = std::env::var("MP_BIND").unwrap_or_else(|_| "0.0.0.0:7777".to_string());
    let sock = UdpSocket::bind(&bind_addr).expect("bind UDP socket");
    sock.set_nonblocking(true).expect("set nonblocking");
    println!("Bosco Tech FPV multiplayer relay listening on {bind_addr}");

    let mut peers: HashMap<SocketAddr, Peer> = HashMap::new();
    let mut buf = [0u8; 256];
    let mut last_prune = Instant::now();

    loop {
        while let Ok((n, src)) = sock.recv_from(&mut buf) {
            if n == PKT_LEN && buf[..4] == MAGIC {
                let id = u32::from_le_bytes(buf[4..8].try_into().unwrap());
                let world = u32::from_le_bytes(buf[8..12].try_into().unwrap());
                let mut pkt = [0u8; PKT_LEN];
                pkt.copy_from_slice(&buf[..PKT_LEN]);
                peers.insert(
                    src,
                    Peer {
                        id,
                        world,
                        pkt,
                        last_seen: Instant::now(),
                    },
                );
                // Relay all other active peers in the same world back to `src`
                for (&other_addr, other) in &peers {
                    if other_addr != src && other.world == world {
                        let _ = sock.send_to(&other.pkt, src);
                    }
                }
            }
        }
        if last_prune.elapsed() >= Duration::from_secs(2) {
            peers.retain(|_, p| p.last_seen.elapsed() < Duration::from_secs(5));
            last_prune = Instant::now();
        }
        std::thread::sleep(Duration::from_millis(4));
    }
}
