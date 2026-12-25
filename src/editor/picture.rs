//! The small preview picture of a map: RGB, 64 levels each.
pub const W: usize = 128;
pub const H: usize = 72;
pub const BYTES: usize = W * H * 3;

/// Shrinks a picture (RGBA, rows from the top) to a preview.
pub fn shrink(rgba: &[u8], w: usize, h: usize) -> Vec<u8> {
    if w < W || h < H || rgba.len() < w * h * 4 {
        return Vec::new();
    }
    // the middle of it, 16:9
    let (cw, ch) = if w * 9 > h * 16 { (h * 16 / 9, h) } else { (w, w * 9 / 16) };
    let (x0, y0) = ((w - cw) / 2, (h - ch) / 2);
    let mut out = Vec::with_capacity(BYTES);
    for j in 0..H {
        for i in 0..W {
            let (xs, ys) = (x0 + i * cw / W..x0 + (i + 1) * cw / W, y0 + j * ch / H..y0 + (j + 1) * ch / H);
            let n = (xs.len() * ys.len()).max(1) as u32;
            let mut sum = [0u32; 3];
            for y in ys {
                for x in xs.clone() {
                    let p = (y * w + x) * 4;
                    (0..3).for_each(|k| sum[k] += rgba[p + k] as u32);
                }
            }
            out.extend(sum.map(|s| level((s / n) as u8)));
        }
    }
    out
}

/// The nearest of the 64 levels a file keeps.
pub fn level(v: u8) -> u8 {
    let q = v >> 2;
    q << 2 | q >> 4
}
