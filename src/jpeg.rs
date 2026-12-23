//! Reads baseline JPEG, for the pictures in assets/previews/ (macroquad only
//! knows PNG, five times the size). Anything else or damaged is None.

const ZIGZAG: [u8; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28,
    35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

/// How many codes there are of each length, and what they stand for.
#[derive(Clone, Default)]
struct Codes {
    n: [u8; 16],
    of: Vec<u8>,
}

struct Bits<'a> {
    b: &'a [u8],
    at: usize,
    byte: u8,
    left: u8,
}

impl Bits<'_> {
    fn bit(&mut self) -> Option<i32> {
        if self.left == 0 {
            self.byte = *self.b.get(self.at)?;
            self.at += 1;
            if self.byte == 0xff {
                // a zero is stuffed behind it, or a marker begins
                if *self.b.get(self.at)? != 0 {
                    return None;
                }
                self.at += 1;
            }
            self.left = 8;
        }
        self.left -= 1;
        Some((self.byte >> self.left & 1) as i32)
    }

    fn code(&mut self, c: &Codes) -> Option<u8> {
        let (mut code, mut first, mut skip) = (0i32, 0i32, 0i32);
        for n in c.n {
            code |= self.bit()?;
            if code - first < n as i32 {
                return c.of.get((skip + code - first) as usize).copied();
            }
            skip += n as i32;
            first = (first + n as i32) << 1;
            code <<= 1;
        }
        None
    }

    /// A number of `n` bits; the lower half of them is negative.
    fn value(&mut self, n: u8) -> Option<i32> {
        let mut v = 0;
        for _ in 0..n {
            v = v << 1 | self.bit()?;
        }
        Some(if n > 0 && v < 1 << (n - 1) { v - (1 << n) + 1 } else { v })
    }

    /// Past the marker between two independent parts.
    fn restart(&mut self) -> Option<()> {
        self.left = 0;
        let m = self.b.get(self.at..self.at + 2)?;
        self.at += 2;
        (m[0] == 0xff && (0xd0..=0xd7).contains(&m[1])).then_some(())
    }
}

/// Brightness or one of the two colours.
struct Plane {
    id: u8,
    /// blocks of it in a unit
    h: usize,
    v: usize,
    quant: usize,
    dc: usize,
    ac: usize,
    last: i32,
    stride: usize,
    px: Vec<u8>,
    done: bool,
}

/// Pixels of the finest plane for one of the coarsest.
fn most(planes: &[Plane]) -> (usize, usize) {
    planes.iter().fold((1, 1), |m, p| (m.0.max(p.h), m.1.max(p.v)))
}

/// The blocks of the planes in `scan`.
fn read_scan(bits: &mut Bits, planes: &mut [Plane], scan: &[usize], (w, h): (usize, usize), every: usize, quant: &[[f32; 64]; 4], codes: &[Codes]) -> Option<()> {
    let (hm, vm) = most(planes);
    // a plane on its own comes block by block, without those past the edge
    let alone = scan.len() == 1;
    let (nx, ny) = if alone {
        let p = &planes[scan[0]];
        ((w * p.h).div_ceil(8 * hm), (h * p.v).div_ceil(8 * vm))
    } else {
        (w.div_ceil(8 * hm), h.div_ceil(8 * vm))
    };
    let wave: [[f32; 8]; 8] = std::array::from_fn(|x| {
        std::array::from_fn(|u| {
            let k = if u == 0 { std::f32::consts::FRAC_1_SQRT_2 } else { 1.0 };
            0.5 * k * ((2 * x + 1) as f32 * u as f32 * std::f32::consts::PI / 16.0).cos()
        })
    });
    for unit in 0..nx * ny {
        if every > 0 && unit > 0 && unit % every == 0 {
            bits.restart()?;
            planes.iter_mut().for_each(|p| p.last = 0);
        }
        for &i in scan {
            let p = &mut planes[i];
            let (ph, pv) = if alone { (1, 1) } else { (p.h, p.v) };
            for k in 0..ph * pv {
                let q = &quant[p.quant];
                let mut f = [0f32; 64];
                let n = bits.code(&codes[p.dc])?;
                p.last = p.last.wrapping_add(bits.value(n.min(15))?);
                f[0] = p.last as f32 * q[0];
                let mut i = 1;
                while i < 64 {
                    let c = bits.code(&codes[p.ac])?;
                    let (zeros, n) = ((c >> 4) as usize, c & 15);
                    if n == 0 && zeros < 15 {
                        break;
                    }
                    i += zeros;
                    let z = *ZIGZAG.get(i)? as usize;
                    f[z] = bits.value(n)? as f32 * q[z];
                    i += 1;
                }
                let (x0, y0) = ((unit % nx * ph + k % ph) * 8, (unit / nx * pv + k / ph) * 8);
                // rows, then columns
                let mut t = [0f32; 64];
                for (r, f) in f.chunks_exact(8).enumerate().filter(|r| r.1.iter().any(|v| *v != 0.0)) {
                    for x in 0..8 {
                        t[r * 8 + x] = (0..8).map(|u| f[u] * wave[x][u]).sum();
                    }
                }
                for y in 0..8 {
                    for x in 0..8 {
                        let v: f32 = (0..8).map(|u| t[u * 8 + x] * wave[y][u]).sum();
                        p.px[(y0 + y) * p.stride + x0 + x] = (v + 128.5) as u8;
                    }
                }
            }
        }
    }
    Some(())
}

/// Width, height and RGBA rows from the top.
pub fn decode(b: &[u8]) -> Option<(usize, usize, Vec<u8>)> {
    let mut quant = [[0f32; 64]; 4];
    let mut codes = vec![Codes::default(); 8];
    let mut planes: Vec<Plane> = Vec::new();
    let (mut w, mut h, mut every) = (0, 0, 0);
    if b.get(..2)? != [0xff, 0xd8] {
        return None;
    }
    let mut at = 2;
    loop {
        let head = b.get(at..at + 4)?;
        let (mark, len) = (head[1], u16::from_be_bytes([head[2], head[3]]) as usize);
        if head[0] != 0xff {
            return None;
        }
        let mut s = b.get(at + 4..at + 2 + len)?;
        at += 2 + len;
        match mark {
            0xdb => {
                while let Some((&k, rest)) = s.split_first() {
                    let wide = (k >> 4) as usize + 1;
                    let v = rest.get(..64 * wide)?;
                    let q = quant.get_mut((k & 15) as usize)?;
                    for (i, z) in ZIGZAG.into_iter().enumerate() {
                        q[z as usize] = v[i * wide..(i + 1) * wide].iter().fold(0, |a, &x| a << 8 | x as u32) as f32;
                    }
                    s = &rest[64 * wide..];
                }
            }
            0xc4 => {
                while let Some((&k, rest)) = s.split_first() {
                    let n: [u8; 16] = rest.get(..16)?.try_into().ok()?;
                    let sum = n.iter().map(|&n| n as usize).sum::<usize>();
                    let c = codes.get_mut(((k >> 4 & 15) * 4 + (k & 15)) as usize)?;
                    *c = Codes { n, of: rest.get(16..16 + sum)?.to_vec() };
                    s = &rest[16 + sum..];
                }
            }
            0xdd => every = u16::from_be_bytes(s.get(..2)?.try_into().ok()?) as usize,
            0xc0 | 0xc1 => {
                let n = *s.get(5)? as usize;
                (h, w) = (u16::from_be_bytes([s[1], s[2]]) as usize, u16::from_be_bytes([s[3], s[4]]) as usize);
                if s[0] != 8 || w == 0 || h == 0 || w * h > 1 << 24 || !matches!(n, 1 | 3) || !planes.is_empty() {
                    return None;
                }
                for c in s.get(6..6 + 3 * n)?.chunks_exact(3) {
                    let (ch, cv) = if n == 1 { (1, 1) } else { ((c[1] >> 4) as usize, (c[1] & 15) as usize) };
                    if !matches!((ch, cv), (1 | 2, 1 | 2)) || c[2] > 3 {
                        return None;
                    }
                    planes.push(Plane { id: c[0], h: ch, v: cv, quant: c[2] as usize, dc: 0, ac: 0, last: 0, stride: 0, px: Vec::new(), done: false });
                }
                let (hm, vm) = most(&planes);
                for p in &mut planes {
                    p.stride = w.div_ceil(8 * hm) * p.h * 8;
                    p.px = vec![0; p.stride * h.div_ceil(8 * vm) * p.v * 8];
                }
            }
            // progressive and the like
            0xc2..=0xcf => return None,
            0xda => {
                // all planes at once, or one after the other
                let n = *s.first()? as usize;
                let mut scan = Vec::new();
                for c in s.get(1..1 + 2 * n)?.chunks_exact(2) {
                    let i = planes.iter().position(|p| p.id == c[0] && !p.done)?;
                    if c[1] >> 4 > 3 || c[1] & 15 > 3 {
                        return None;
                    }
                    let p = &mut planes[i];
                    (p.dc, p.ac, p.done) = ((c[1] >> 4) as usize, 4 + (c[1] & 15) as usize, true);
                    scan.push(i);
                }
                if scan.is_empty() || n > 1 && n != planes.len() {
                    return None;
                }
                let mut bits = Bits { b, at, byte: 0, left: 0 };
                read_scan(&mut bits, &mut planes, &scan, (w, h), every, &quant, &codes)?;
                if planes.iter().all(|p| p.done) {
                    break;
                }
                at = bits.at;
            }
            _ => {}
        }
    }
    let (hm, vm) = most(&planes);
    // the colours are often half as fine: blended between their pixels
    let full = |p: &Plane| {
        if (p.h, p.v) == (hm, vm) {
            return (0..h).flat_map(|y| &p.px[y * p.stride..y * p.stride + w]).map(|&v| v as f32).collect::<Vec<f32>>();
        }
        let steps = |n: usize, k: usize, max: usize| -> Vec<(usize, usize, f32)> {
            let last = (n * k).div_ceil(max) - 1;
            let at = |i: usize| ((i as f32 + 0.5) * k as f32 / max as f32 - 0.5).clamp(0.0, last as f32);
            (0..n).map(|i| (at(i) as usize, (at(i) as usize + 1).min(last), at(i).fract())).collect()
        };
        let (xs, ys) = (steps(w, p.h, hm), steps(h, p.v, vm));
        let mut out = Vec::with_capacity(w * h);
        for (a, b, v) in ys {
            let (a, b) = (&p.px[a * p.stride..], &p.px[b * p.stride..]);
            for &(l, r, u) in &xs {
                let mix = |row: &[u8]| row[l] as f32 * (1.0 - u) + row[r] as f32 * u;
                out.push(mix(a) * (1.0 - v) + mix(b) * v);
            }
        }
        out
    };
    let px: Vec<Vec<f32>> = planes.iter().map(full).collect();
    let mut out = Vec::with_capacity(w * h * 4);
    for i in 0..w * h {
        let y = px[0][i] + 0.5;
        let (cb, cr) = if px.len() == 3 { (px[1][i] - 128.0, px[2][i] - 128.0) } else { (0.0, 0.0) };
        out.extend([(y + 1.402 * cr) as u8, (y - 0.344_136 * cb - 0.714_136 * cr) as u8, (y + 1.772 * cb) as u8, 255]);
    }
    Some((w, h, out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jpeg_encoder::{ColorType, Encoder, SamplingFactor};

    /// Soft colours, like in a photo.
    fn picture(w: usize, h: usize) -> Vec<u8> {
        let wave = |a: usize, k: f32| (127.0 + 100.0 * (a as f32 * k).sin()) as u8;
        (0..w * h).flat_map(|i| [wave(i % w, 0.05), wave(i / w, 0.07), wave(i % w + i / w, 0.04), 255]).collect()
    }

    fn packed(w: usize, h: usize, s: SamplingFactor, restart: u16, planes: bool) -> Vec<u8> {
        let mut out = Vec::new();
        let mut e = Encoder::new(&mut out, 92);
        e.set_sampling_factor(s);
        // then it writes one plane after the other
        e.set_optimized_huffman_tables(planes);
        if restart > 0 {
            e.set_restart_interval(restart);
        }
        e.encode(&picture(w, h), w as u16, h as u16, ColorType::Rgba).unwrap();
        out
    }

    #[test]
    fn pictures_come_back_as_they_were() {
        for s in [SamplingFactor::F_1_1, SamplingFactor::F_2_1, SamplingFactor::F_2_2] {
            for (w, h, restart, planes) in [(480, 270, 0, true), (480, 270, 0, false), (33, 17, 0, true), (33, 17, 0, false), (8, 8, 0, true), (100, 41, 3, true), (100, 41, 3, false)] {
                let (gw, gh, got) = decode(&packed(w, h, s, restart, planes)).expect("decodes");
                assert_eq!((gw, gh, got.len()), (w, h, w * h * 4));
                let off = got.iter().zip(picture(w, h)).map(|(a, b)| a.abs_diff(b) as u64).sum::<u64>() as f64 / got.len() as f64;
                assert!(off < 2.5, "{w}x{h}: {off:.2} off");
            }
        }
    }

    #[test]
    fn damaged_files_are_no_picture_and_no_panic() {
        let good = packed(64, 48, SamplingFactor::F_2_2, 0, true);
        assert!((0..good.len() - 2).step_by(7).all(|n| decode(&good[..n]).is_none()));
        assert!(decode(b"").is_none() && decode(b"\x89PNG\r\n\x1a\n").is_none());
        let mut seed = 5u32;
        for _ in 0..1500 {
            let mut bad = good.clone();
            for _ in 0..3 {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let i = (seed >> 8) as usize % bad.len();
                bad[i] = seed as u8;
            }
            let _ = decode(&bad);
        }
    }
}
