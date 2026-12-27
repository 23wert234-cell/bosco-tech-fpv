//! Pictures of the maps for the menus and the votes. They are the game's own:
//! `tools/render_maps.sh` makes assets/previews/<world>.jpg. Each is loaded
//! when it is first shown, off this thread (in the browser as a download).
use super::*;
#[cfg(target_arch = "wasm32")]
use crate::platform::std;
use ::std::cell::{Cell, RefCell};
use ::std::collections::HashMap;

/// their size, and the largest they are shown at
const W: f32 = 480.0;
const H: f32 = 270.0;
const EDGE: Color = Color::new(0.45, 1.0, 0.6, 0.55);

/// Maps that were taken out, with the number they had: the numbers of the
/// others (`TRYP_WIDX`) stay as they are, and older servers may still be on one.
const REMOVED: [(usize, &str); 4] = [(8, "Bardwell"), (15, "61RA"), (17, "Disney"), (18, "Festival")];

/// Row in worlds.json of the world with this number or name; the first if it
/// is gone.
pub fn row(which: &str) -> usize {
    match which.parse::<usize>() {
        Ok(n) if REMOVED.iter().any(|r| r.0 == n) => 0,
        Ok(n) => n - REMOVED.iter().filter(|r| r.0 < n).count(),
        Err(_) => {
            let which = if old_here(which) { which } else { local::name_typed(which) };
            world_list().iter().position(|w| w.world == which).unwrap_or(0)
        }
    }
}

/// `TRYP_OLD_MAPS=1`: maps that were made anew as they were before.
pub fn old_wanted() -> bool {
    #[cfg(target_arch = "wasm32")]
    return false;
    #[cfg(not(target_arch = "wasm32"))]
    std::env::var_os("TRYP_OLD_MAPS").is_some()
}

/// Is this the old version of a map, wanted and still in the game?
fn old_here(world: &str) -> bool {
    #[cfg(target_arch = "wasm32")]
    let here = |_: &str| false;
    #[cfg(not(target_arch = "wasm32"))]
    let here = |world: &str| old_worlds().iter().any(|o| o.world == world);
    old_wanted() && here(world)
}

/// What to tell who meets this map on an older server.
pub fn gone(world: &str) -> Option<String> {
    // the map was made anew, the server still has the old one
    if local::name_now(world) != world && !old_here(world) {
        return Some(format!("THIS SERVER IS TOO OLD FOR {}", pretty_world(world)));
    }
    REMOVED.iter().any(|r| r.1 == world).then(|| format!("{} IS NO LONGER IN THE GAME", world.to_uppercase()))
}

enum Pic {
    Coming(Load),
    /// and since when
    Here(Texture2D, f64),
    Missing,
}

thread_local! {
    static PICS: RefCell<HashMap<String, Pic>> = RefCell::default();
    static LAST: Cell<f64> = const { Cell::new(0.0) };
}

/// Names come from servers too: no other files than ours.
fn path(world: &str) -> Option<String> {
    let plain = !world.is_empty() && world.len() < 40 && world.bytes().all(|c| c.is_ascii_alphanumeric());
    plain.then(|| format!("assets/previews/{world}.jpg"))
}

pub fn read(path: &str) -> Option<Image> {
    let (w, h, bytes) = jpeg::decode(&std::fs::read(path).ok()?)?;
    Some(Image { width: w.try_into().ok()?, height: h.try_into().ok()?, bytes })
}

#[cfg(not(target_arch = "wasm32"))]
struct Load(std::sync::mpsc::Receiver<Option<Image>>);

#[cfg(not(target_arch = "wasm32"))]
impl Load {
    fn new(path: String) -> Load {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || tx.send(read(&path)));
        Load(rx)
    }

    /// None until it is over.
    fn done(&self) -> Option<Option<Image>> {
        match self.0.try_recv() {
            Ok(img) => Some(img),
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
            Err(_) => Some(None),
        }
    }
}

#[cfg(target_arch = "wasm32")]
struct Load(String);

#[cfg(target_arch = "wasm32")]
impl Load {
    fn new(path: String) -> Load {
        Load(path)
    }

    fn done(&self) -> Option<Option<Image>> {
        platform::fetched(&self.0).then(|| read(&self.0))
    }
}

/// A map's picture in this frame, with its name if there is room for it.
pub fn draw(world: &str, r: Rect, name: bool) {
    draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.10, 0.13, 0.17, 1.0));
    let missing = PICS.with_borrow_mut(|pics| {
        let pic = pics.entry(world.to_string()).or_insert_with(|| path(world).map_or(Pic::Missing, |p| Pic::Coming(Load::new(p))));
        // one at a time, some frames apart
        let now = get_time();
        if let Pic::Coming(load) = pic {
            if let Some(img) = (now - LAST.get() > 0.03).then(|| load.done()).flatten() {
                LAST.set(now);
                *pic = img.map_or(Pic::Missing, |img| {
                    let t = Texture2D::from_image(&img);
                    // small ones are a quarter of the size
                    t.set_trilinear_mipmaps();
                    Pic::Here(t, now)
                });
            }
        }
        if let Pic::Here(t, since) = pic {
            let a = ((now - *since) as f32 / 0.15).min(1.0);
            draw_texture_ex(t, r.x, r.y, Color::new(1.0, 1.0, 1.0, a), DrawTextureParams { dest_size: Some(r.size()), ..Default::default() });
        }
        matches!(pic, Pic::Missing)
    });
    if missing {
        let (t, size) = (if gone(world).is_some() { "NOT IN THE GAME" } else { "NO PICTURE YET" }, if r.w < 200.0 { 13 } else { 18 });
        let tw = measure_text(t, None, size, 1.0).width;
        draw_text(t, r.x + (r.w - tw) * 0.5, r.y + r.h * 0.5, size as f32, Color::new(0.55, 0.65, 0.72, 1.0));
    }
    if name {
        draw_rectangle(r.x, r.y + r.h - 26.0, r.w, 26.0, Color::new(0.03, 0.04, 0.06, 0.72));
        draw_text(&pretty_world(world), r.x + 10.0, r.y + r.h - 8.0, 20.0, WHITE);
    }
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.5, EDGE);
}

/// The largest picture with its corner at `x`, `y` in the window, if it is
/// large enough to show something.
fn fit(x: f32, y: f32, sw: f32, sh: f32) -> Option<Rect> {
    let w = W.min(sw - 16.0 - x).min((sh - 44.0 - y) * W / H).floor();
    (w >= 160.0).then(|| Rect::new(x, y, w, (w * H / W).round()))
}

/// Its place on a page of the menu; `wide` is where the texts of the rows end.
fn place(sub: usize, rows: usize, wide: f32, sw: f32, sh: f32) -> Option<Rect> {
    let mid = sw / 2.0;
    match sub {
        1 => fit(mid + 210.0, 308.0, sw, sh),
        // below the TOP 5 beside the courses
        2 => fit(mid + 210.0, 456.0, sw, sh),
        // beside the rows, or below them over the hint
        _ => fit((wide + 24.0).max(mid + 210.0), 308.0, sw, sh).filter(|r| r.w >= 300.0).or_else(|| {
            let y = 330.0 + (rows as f32 - 1.0) * MENU_ROW_H + 22.0;
            fit(mid - 120.0, y, sw, sh.min(330.0 + 9.0 * MENU_ROW_H + 38.0))
        }),
    }
}

/// The picture on a page of the menu, for the highlighted map.
pub fn draw_menu(sub: usize, world: &str, items: &[String]) {
    let (sw, sh) = (screen_width(), screen_height());
    let wide = if matches!(sub, 15 | crate::minigames::MENU) { items.iter().map(|t| measure_text(&format!("> {t}"), None, 26, 1.0).width).fold(0.0, f32::max) } else { 0.0 };
    if let Some(r) = place(sub, items.len(), sw / 2.0 - 120.0 + wide, sw, sh) {
        draw(world, r, true);
    }
}

/// Height the `n` pictures of a vote take in a panel `w` wide, if `free`
/// allows it.
pub fn vote_height(w: f32, n: usize, free: f32) -> f32 {
    let h = vote_width(w, n) * H / W + 10.0;
    if h <= free { h } else { 0.0 }
}

fn vote_width(w: f32, n: usize) -> f32 {
    ((w - 2.0 * 16.0 - (n as f32 - 1.0) * 10.0) / n as f32).floor()
}

/// One of `n` pictures in a row across a panel.
pub fn vote_rect(i: usize, n: usize, x: f32, y: f32, w: f32) -> Rect {
    let tw = vote_width(w, n);
    Rect::new(x + 16.0 + i as f32 * (tw + 10.0), y, tw, (tw * H / W).round())
}

/// What can be voted for, in one row across a panel.
pub fn draw_vote<S: AsRef<str>>(maps: &[S], mine: Option<usize>, x: f32, y: f32, w: f32) {
    for (i, m) in maps.iter().enumerate() {
        let r = vote_rect(i, maps.len(), x, y, w);
        draw(m.as_ref(), r, false);
        draw_rectangle(r.x, r.y, 24.0, 20.0, Color::new(0.03, 0.04, 0.06, 0.8));
        draw_text(&format!("{}", i + 1), r.x + 8.0, r.y + 15.0, 17.0, WHITE);
        if mine == Some(i) {
            draw_rectangle_lines(r.x - 1.0, r.y - 1.0, r.w + 2.0, r.h + 2.0, 5.0, Color::new(0.45, 1.0, 0.6, 1.0));
        }
    }
}

/// `TRYP_MAP_PIC=<file>`: writes the frame just drawn, without HUD, as such a
/// picture and quits.
#[cfg(not(target_arch = "wasm32"))]
pub fn shoot(file: String) {
    capture::read_window(move |img| {
        let (sw, sh, w, h) = (img.width as usize, img.height as usize, W as usize, H as usize);
        // mean of the pixels that fall into one; rows come from the bottom
        let mut px = Vec::with_capacity(w * h * 3);
        for y in 0..h {
            for x in 0..w {
                let (xs, ys) = (x * sw / w..(x + 1) * sw / w, y * sh / h..(y + 1) * sh / h);
                let n = (xs.len() * ys.len()).max(1);
                for c in 0..3 {
                    let sum: usize = ys.clone().flat_map(|y| xs.clone().map(move |x| (y, x))).map(|(y, x)| img.bytes[((sh - 1 - y) * sw + x) * 4 + c] as usize).sum();
                    px.push((sum / n) as u8);
                }
            }
        }
        // all of them together stay under a megabyte
        for q in [91, 88, 84, 78, 70] {
            let mut out = Vec::new();
            let mut e = jpeg_encoder::Encoder::new(&mut out, q);
            e.set_sampling_factor(jpeg_encoder::SamplingFactor::F_2_2);
            e.set_optimized_huffman_tables(true);
            let ok = e.encode(&px, w as u16, h as u16, jpeg_encoder::ColorType::Rgb).is_ok();
            if ok && (out.len() < 38_000 || q == 70) {
                let ok = std::fs::write(&file, &out).is_ok();
                eprintln!("map picture: {file} {} bytes, quality {q}", out.len());
                std::process::exit(if ok { 0 } else { 1 });
            }
        }
        std::process::exit(1);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_map_has_a_small_picture() {
        let worlds: Vec<WorldEntry> = serde_json::from_str(WORLDS_JSON).unwrap();
        let mut sum = 0;
        for w in &worlds {
            let p = path(&w.world).expect("a plain name");
            // a new map may come without one
            let Ok(b) = std::fs::read(&p) else {
                println!("{p} is missing: tools/render_maps.sh {}", w.world);
                continue;
            };
            sum += b.len();
            let img = read(&p).expect("can be read");
            assert_eq!((img.width as f32, img.height as f32), (W, H), "{p}");
        }
        assert!(sum > 0 && sum < 1_100_000, "{sum} bytes");
    }

    #[test]
    fn removed_maps_leave_a_gap() {
        let worlds: Vec<WorldEntry> = serde_json::from_str(WORLDS_JSON).unwrap();
        let name = |n: usize| worlds[row(&n.to_string())].world.as_str();
        let numbers = [(0, "QuarryWorks"), (7, "DryDock"), (9, "DryKiln"), (14, "RedLode"), (16, "ParisSeine"), (19, "PrairieRanch"), (22, "BlockWorld"), (25, "Petra")];
        assert!(numbers.iter().all(|&(n, w)| name(n) == w && worlds[row(w)].world == w));
        for (n, w) in REMOVED {
            assert_eq!(name(n), "QuarryWorks");
            assert!(gone(w).is_some() && !crate::local::MAPS.contains(&w) && worlds.iter().all(|e| e.world != w));
            assert!(!std::path::Path::new(&path(w).unwrap()).exists());
        }
        for w in crate::local::MAPS {
            assert!(gone(w).is_none() && worlds.iter().any(|e| e.world == w), "{w}");
        }
        assert_eq!(worlds.len(), crate::local::MAPS.len());
    }

    #[test]
    fn only_our_files_are_opened() {
        assert_eq!(path("Petra").as_deref(), Some("assets/previews/Petra.jpg"));
        assert!(["", "../x", "a/b", "a.b", "a b"].iter().all(|w| path(w).is_none()));
        assert!(read("assets/previews/nothing.jpg").is_none());
    }

    #[test]
    fn pictures_stay_in_the_window_and_off_the_rows() {
        for (sw, sh) in [(1280.0, 720.0), (1920.0, 1080.0), (1120.0, 630.0), (800.0, 600.0), (640.0, 480.0), (3840.0, 2160.0)] {
            for sub in [1, 2, 15] {
                let wide = sw / 2.0 + 360.0;
                let Some(r) = place(sub, 5, wide, sw, sh) else { continue };
                assert!(r.right() <= sw - 16.0 && r.bottom() <= sh - 40.0, "{sub} {sw}x{sh}: {r:?}");
                // rows are clicked up to 210 px right of the middle
                let below = r.y >= 330.0 + 4.0 * MENU_ROW_H + 12.0;
                assert!(r.x >= sw / 2.0 + 210.0 || sub == 15 && below, "{sub} {sw}x{sh}: {r:?}");
                assert!(sub != 15 || r.x > wide || below);
                assert!(sub != 2 || r.y > 442.0, "TOP 5");
            }
        }
        let big = |sub| place(sub, 5, 1000.0, 1280.0, 720.0).unwrap().w;
        assert!(big(1) > 400.0 && big(2) > 380.0 && big(15) > 230.0, "{} {} {}", big(1), big(2), big(15));
    }
}
