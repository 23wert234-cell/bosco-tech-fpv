//! Studio pictures of every aircraft, rendered without a menu or a map:
//! `BOSCO_RENDER_DRONES=<dir>` writes one JPEG per class, an overview and a
//! sheet of frame styles and colours, then the game exits
//! (`tools/render_drones.sh`).
#![allow(unsafe_op_in_unsafe_fn)]
use super::*;
use macroquad::miniquad::{gl, BlendFactor, BlendState, BlendValue, Comparison, Equation, PipelineParams, RenderingBackend, UniformType};

const W: usize = 1600;
const H: usize = 900;
/// pictures are drawn this many times larger and averaged down
const SS: usize = 3;

/// One aircraft as separate meshes in body space (metres, real size).
fn aircraft(class: usize, b: DroneBuild) -> Vec<Mesh> {
    // cameras look ahead on planes and up a little on multirotors
    let tilt = if is_wing(class) { 3.0 } else { 25.0 };
    let mut all = vec![
        airframe::body_mesh(class, b, tilt).unwrap_or_else(|| build_quad_mesh_custom(b, tilt)),
        airframe::props_mesh(class, 0.0, 0.0, b).unwrap_or_else(|| build_props_custom(0.4, 0.0, b)),
    ];
    let k = DRONE_SPECS[class].vis_scale;
    all.iter_mut().flat_map(|m| &mut m.vertices).for_each(|v| v.position *= k);
    // a tail-dragger sits on its tail wheel
    if class == 12 {
        let r = Quat::from_rotation_x(13.9f32.to_radians());
        for v in all.iter_mut().flat_map(|m| &mut m.vertices) {
            v.position = r * v.position;
        }
    }
    all.into_iter().map(with_normals).collect()
}

/// All quads on one floor at true scale, seen from the nose: the big ones
/// behind, the small ones in front, each row from left to right.
fn side_by_side(b: DroneBuild) -> Vec<Mesh> {
    let (mut all, mut z) = (Vec::new(), 0.0f32);
    for row in [&QUADS[16..], &QUADS[12..16], &QUADS[7..12], &QUADS[..7]] {
        let models: Vec<_> = row.iter().map(|&c| aircraft(c, b)).collect();
        let ends = |m: &[Mesh]| m.iter().flat_map(|m| &m.vertices).fold((Vec3::MAX, Vec3::MIN), |(a, b), v| (a.min(v.position), b.max(v.position)));
        let size: Vec<_> = models.iter().map(|m| ends(m)).collect();
        let deep = size.iter().map(|(a, b)| b.z - a.z).fold(0.0, f32::max);
        let wide: f32 = size.iter().map(|(a, b)| b.x - a.x).sum();
        // rows of the same width; the camera looks along +Z, its right is -X
        let gap = (1.75f32 - wide).max(0.0) / row.len() as f32;
        let mut x = (wide + gap * (row.len() - 1) as f32) * 0.5;
        for (mut m, (lo, hi)) in models.into_iter().zip(size) {
            let to = vec3(x - hi.x, -lo.y, z - deep * 0.5 - (lo.z + hi.z) * 0.5);
            m.iter_mut().flat_map(|m| &mut m.vertices).for_each(|v| v.position += to);
            x -= hi.x - lo.x + gap;
            all.append(&mut m);
        }
        z -= deep + 0.07;
    }
    all
}

/// The game's meshes come without normals. Models share vertices exactly
/// where they are smooth, so the faces around a vertex give its normal;
/// the procedural meshes list every face once per side and get flat ones.
fn with_normals(mut m: Mesh) -> Mesh {
    let mut sum = vec![Vec3::ZERO; m.vertices.len()];
    for t in m.indices.chunks_exact(3) {
        let p = [0, 1, 2].map(|i| m.vertices[t[i] as usize].position);
        let n = (p[1] - p[0]).cross(p[2] - p[0]);
        t.iter().for_each(|&i| sum[i as usize] += n);
    }
    let known = sum.iter().filter(|n| n.length_squared() > 1e-24).count();
    if known * 10 > sum.len() * 9 {
        for (v, n) in m.vertices.iter_mut().zip(sum) {
            v.normal = n.try_normalize().unwrap_or(Vec3::Y).extend(1.0);
        }
        return m;
    }
    let mut out = Mesh { vertices: Vec::with_capacity(m.indices.len()), indices: Vec::new(), texture: None };
    // the procedural meshes list every face twice, once per side
    let mut seen = std::collections::HashSet::new();
    for t in m.indices.chunks_exact(3) {
        let mut key = [t[0], t[1], t[2]];
        key.sort_unstable();
        if !seen.insert(key) || out.vertices.len() + 3 > u16::MAX as usize {
            continue;
        }
        let v = [0, 1, 2].map(|i| m.vertices[t[i] as usize]);
        let n = (v[1].position - v[0].position).cross(v[2].position - v[0].position).normalize_or_zero();
        for mut v in v {
            v.normal = n.extend(1.0);
            out.indices.push(out.vertices.len() as u16);
            out.vertices.push(v);
        }
    }
    out
}

const VS: &str = "#version 100
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
varying highp vec3 pos;
varying highp vec4 nrm;
varying lowp vec4 col;
varying highp vec2 uv;
uniform mat4 Model;
uniform mat4 Projection;
void main() {
    pos = position;
    nrm = normal;
    col = color0 / 255.0;
    uv = texcoord;
    gl_Position = Projection * Model * vec4(position, 1.0);
}";

/// Softbox above, cool fill from the side, rim light and a clear-coat glint
/// on top of the shading the meshes already carry.
const FS: &str = "#version 100
precision highp float;
varying highp vec3 pos;
varying highp vec4 nrm;
varying lowp vec4 col;
varying highp vec2 uv;
uniform vec3 CamPos;
void main() {
    vec3 v = normalize(CamPos - pos);
    vec3 n = normalize(nrm.xyz);
    // faces of unknown winding are lit from the side one sees
    if (nrm.w > 0.5 && dot(n, v) < 0.0) n = -n;
    vec3 key = normalize(vec3(0.55, 0.75, -0.45));
    float d = max(dot(n, key), 0.0);
    float fill = max(dot(n, normalize(vec3(-0.8, 0.25, -0.5))), 0.0);
    float bounce = max(-n.y, 0.0);
    vec3 c = col.rgb * (0.92 + 0.40 * d + 0.20 * fill * vec3(0.9, 0.97, 1.1) + 0.30 * bounce);
    float fres = 0.055 + 0.5 * pow(1.0 - max(dot(n, v), 0.0), 5.0);
    vec3 r = reflect(-v, n);
    float box = smoothstep(0.55, 0.98, r.y) * 0.8 + smoothstep(0.90, 0.99, dot(r, key)) * 2.2;
    c += vec3(1.0, 0.99, 0.97) * fres * box;
    c += 0.16 * pow(max(dot(n, normalize(key + v)), 0.0), 48.0);
    // roll off the highlights so white parts keep their shape
    vec3 over = max(c - 0.68, 0.0);
    c = min(c, 0.68) + 0.32 * (1.0 - exp(-over * 1.9));
    gl_FragColor = vec4(c, col.a);
}";

/// Vertex colour times texture, for the backdrop's shadow.
const FS_FLAT: &str = "#version 100
precision highp float;
varying highp vec3 pos;
varying highp vec4 nrm;
varying lowp vec4 col;
varying highp vec2 uv;
uniform sampler2D Texture;
void main() { gl_FragColor = col * texture2D(Texture, uv); }";

struct Studio {
    lit: Material,
    flat: Material,
}

impl Studio {
    fn new() -> Option<Studio> {
        let make = |fragment, depth_write| {
            let params = MaterialParams {
                pipeline_params: PipelineParams {
                    depth_write,
                    depth_test: Comparison::LessOrEqual,
                    color_blend: Some(BlendState::new(Equation::Add, BlendFactor::Value(BlendValue::SourceAlpha), BlendFactor::OneMinusValue(BlendValue::SourceAlpha))),
                    ..Default::default()
                },
                uniforms: vec![UniformDesc::new("CamPos", UniformType::Float3)],
                ..Default::default()
            };
            load_material(ShaderSource::Glsl { vertex: VS, fragment }, params).map_err(|e| eprintln!("gallery: material failed ({e:?})")).ok()
        };
        Some(Studio { lit: make(FS, true)?, flat: make(FS_FLAT, false)? })
    }

    /// One picture, w x h pixels, rows top down, RGBA.
    async fn shoot(&self, meshes: &[Mesh], yaw_deg: f32, pitch_deg: f32, w: usize, h: usize) -> Image {
        let pts = || meshes.iter().flat_map(|m| &m.vertices).map(|v| v.position);
        let (lo, hi) = pts().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(p), b.max(p)));
        let ground = lo.y - 0.004 * (hi - lo).length();
        let (yaw, pitch) = (yaw_deg.to_radians(), pitch_deg.to_radians());
        // from the nose (-Z) round to the right
        let from = vec3(yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos());
        let f = -from;
        let (r, fovy) = (f.cross(Vec3::Y).normalize(), 22f32.to_radians());
        let u = r.cross(f);
        // step back until everything fits, with the picture centred on it
        let (ty, aspect) = ((fovy * 0.5).tan(), w as f32 / h as f32);
        let (mut c, mut dist) = ((lo + hi) * 0.5, 1.0f32);
        for _ in 0..6 {
            dist = pts().map(|p| p - c).map(|p| (p.dot(r).abs() / (ty * aspect * 0.90)).max(p.dot(u).abs() / (ty * 0.84)) - p.dot(f)).fold(0.0, f32::max);
            let (a, b) = pts().map(|p| p - c).map(|p| vec2(p.dot(r), p.dot(u)) / (dist + p.dot(f))).fold((Vec2::MAX, Vec2::MIN), |(a, b), q| (a.min(q), b.max(q)));
            let mid = (a + b) * 0.5 * dist;
            c += r * mid.x + u * mid.y;
        }
        let rt = render_target_ex((w * SS) as u32, (h * SS) as u32, RenderTargetParams { sample_count: 1, depth: true });
        let eye = c + from * dist;
        set_camera(&Camera3D { position: eye, target: c, up: Vec3::Y, fovy, aspect: Some(aspect), z_near: dist * 0.05, z_far: dist * 10.0, render_target: Some(rt.clone()), ..Default::default() });
        clear_background(Color::new(0.8, 0.8, 0.8, 1.0));
        gl_use_material(&self.flat);
        // backdrop: a card behind everything, light at the horizon
        let far = eye + f * dist * 8.0;
        let (bx, by) = (r * dist * 8.0 * ty * aspect * 1.2, u * dist * 8.0 * ty * 1.2);
        let shades = [0.50f32, 0.66, 0.80, 0.86, 0.78];
        let mut card = Mesh { vertices: Vec::new(), indices: Vec::new(), texture: None };
        for (i, s) in shades.into_iter().enumerate() {
            let y = 1.0 - i as f32 * 0.5;
            for (x, k) in [(-1.0, 0.86), (0.0, 1.0), (1.0, 0.86)] {
                card.vertices.push(Vertex::new2(far + bx * x + by * y, Vec2::ZERO, Color::new(s * k * 0.97, s * k * 0.985, s * k, 1.0)));
            }
        }
        for i in 0..4u16 {
            for j in 0..2u16 {
                let a = i * 3 + j;
                card.indices.extend([a, a + 1, a + 4, a, a + 4, a + 3]);
            }
        }
        draw_mesh(&card);
        let (tex, at, half) = shadow(meshes, ground, lo, hi);
        let corner = |x: f32, z: f32| Vertex::new2(vec3(at.x + x * half, ground, at.y + z * half), vec2(x, z) * 0.5 + 0.5, WHITE);
        draw_mesh(&Mesh { vertices: vec![corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)], indices: vec![0, 1, 2, 0, 2, 3], texture: Some(tex) });
        self.lit.set_uniform("CamPos", [eye.x, eye.y, eye.z]);
        gl_use_material(&self.lit);
        for m in meshes {
            draw_mesh(m);
        }
        gl_use_default_material();
        let img = read(&rt, SS).await;
        set_default_camera();
        img
    }
}

/// Soft shadow on the ground: the outline seen from above, blurred, darker
/// where the aircraft is close to the ground. Texture, centre, half size.
fn shadow(meshes: &[Mesh], ground: f32, lo: Vec3, hi: Vec3) -> (Texture2D, Vec2, f32) {
    const N: usize = 384;
    let at = vec2(lo.x + hi.x, lo.z + hi.z) * 0.5;
    let half = (hi.x - lo.x).max(hi.z - lo.z) * 0.75;
    let to = |p: Vec3| (vec2(p.x, p.z) - at) / half * (N as f32 * 0.5) + N as f32 * 0.5;
    let (mut wide, mut near) = (vec![0f32; N * N], vec![0f32; N * N]);
    let reach = (hi.y - lo.y).max(0.02) * 0.35;
    for m in meshes {
        for t in m.indices.chunks_exact(3) {
            let p = [0, 1, 2].map(|i| m.vertices[t[i] as usize].position);
            let q = p.map(to);
            let close = (-(p.iter().map(|p| p.y).fold(f32::MAX, f32::min) - ground) / reach).exp();
            // samples no further apart than a pixel
            let n = ((q[1] - q[0]).length().max((q[2] - q[0]).length()).ceil() as usize + 1).min(400);
            for i in 0..=n {
                for j in 0..=n - i {
                    let s = q[0] + (q[1] - q[0]) * (i as f32 / n as f32) + (q[2] - q[0]) * (j as f32 / n as f32);
                    let k = (s.y.clamp(0.0, N as f32 - 1.0)) as usize * N + (s.x.clamp(0.0, N as f32 - 1.0)) as usize;
                    wide[k] = 1.0;
                    near[k] = near[k].max(close);
                }
            }
        }
    }
    for _ in 0..3 {
        blur(&mut wide, N, 13);
        blur(&mut near, N, 4);
    }
    let mut img = Image::gen_image_color(N as u16, N as u16, Color::new(0.0, 0.0, 0.0, 0.0));
    for (i, px) in img.bytes.chunks_exact_mut(4).enumerate() {
        let a = 1.0 - (1.0 - 0.34 * wide[i]) * (1.0 - 0.62 * near[i]);
        px.copy_from_slice(&[14, 16, 22, (a * 255.0) as u8]);
    }
    let tex = Texture2D::from_image(&img);
    tex.set_filter(FilterMode::Linear);
    (tex, at, half)
}

/// Box blur, both ways.
fn blur(a: &mut [f32], n: usize, r: usize) {
    for pass in 0..2 {
        let src = a.to_vec();
        let get = |line: usize, k: usize| if pass == 0 { src[line * n + k] } else { src[k * n + line] };
        for line in 0..n {
            let mut sum = 0.0;
            for k in 0..n + r {
                sum += if k < n { get(line, k) } else { 0.0 };
                if k > 2 * r {
                    sum -= get(line, k - 2 * r - 1);
                }
                if k >= r {
                    a[if pass == 0 { line * n + k - r } else { (k - r) * n + line }] = sum / (2 * r + 1) as f32;
                }
            }
        }
    }
}

/// Read a render target on the render thread and average `ss` x `ss` pixels.
async fn read(rt: &RenderTarget, ss: usize) -> Image {
    let (tx, rx) = std::sync::mpsc::channel();
    let (id, w, h) = (rt.texture.raw_miniquad_id(), rt.texture.width() as usize, rt.texture.height() as usize);
    let mut g = unsafe { get_internal_gl() };
    g.flush();
    g.quad_context.run_gl(Box::new(move |ctx| {
        let tex = ctx.texture_gl_name(id);
        let mut px = vec![0u8; w * h * 4];
        unsafe {
            let (mut fbo, mut bound) = (0, 0);
            // GL_FRAMEBUFFER_BINDING
            gl::glGetIntegerv(0x8CA6, &mut bound);
            gl::glGenFramebuffers(1, &mut fbo);
            gl::glBindFramebuffer(gl::GL_FRAMEBUFFER, fbo);
            gl::glFramebufferTexture2D(gl::GL_FRAMEBUFFER, gl::GL_COLOR_ATTACHMENT0, gl::GL_TEXTURE_2D, tex, 0);
            gl::glReadPixels(0, 0, w as i32, h as i32, gl::GL_RGBA, gl::GL_UNSIGNED_BYTE, px.as_mut_ptr() as *mut _);
            gl::glBindFramebuffer(gl::GL_FRAMEBUFFER, bound as u32);
            gl::glDeleteFramebuffers(1, &fbo);
        }
        let _ = tx.send(px);
    }));
    let px = loop {
        match rx.try_recv() {
            Ok(p) => break p,
            Err(_) => next_frame().await,
        }
    };
    let (ow, oh) = (w / ss, h / ss);
    let mut out = vec![255u8; ow * oh * 4];
    for y in 0..oh {
        for x in 0..ow {
            for c in 0..3 {
                let sum: u32 = (0..ss * ss).map(|k| px[((h - 1 - y * ss - k / ss) * w + x * ss + k % ss) * 4 + c] as u32).sum();
                out[(y * ow + x) * 4 + c] = (sum / (ss * ss) as u32) as u8;
            }
        }
    }
    Image { bytes: out, width: ow as u16, height: oh as u16 }
}

/// Labelled pictures on one page, `cols` in a row.
async fn sheet(title: &str, tiles: &[(Image, String)], cols: usize) -> Image {
    let (tw, th) = (tiles[0].0.width as f32, tiles[0].0.height as f32);
    let (gap, label, head) = (12.0, 34.0, 74.0);
    let rows = tiles.len().div_ceil(cols);
    let (w, h) = (gap + cols as f32 * (tw + gap), head + rows as f32 * (th + label + gap));
    let rt = render_target_ex(w as u32, h as u32, RenderTargetParams { sample_count: 1, depth: false });
    set_camera(&Camera2D { render_target: Some(rt.clone()), ..Camera2D::from_display_rect(Rect::new(0.0, 0.0, w, h)) });
    clear_background(Color::new(0.075, 0.085, 0.105, 1.0));
    draw_text(title, gap + 4.0, 48.0, 44.0, WHITE);
    for (i, (img, name)) in tiles.iter().enumerate() {
        // a short last row stands in the middle
        let left = tiles.len() - i / cols * cols;
        let shift = cols.saturating_sub(left) as f32 * (tw + gap) * 0.5;
        let (x, y) = (gap + shift + (i % cols) as f32 * (tw + gap), head + (i / cols) as f32 * (th + label + gap));
        draw_texture(&Texture2D::from_image(img), x, y, WHITE);
        draw_rectangle(x, y + th, tw, label, Color::new(0.13, 0.145, 0.175, 1.0));
        draw_text(name, x + 10.0, y + th + 23.0, 24.0, Color::new(0.93, 0.95, 0.98, 1.0));
    }
    let img = read(&rt, 1).await;
    set_default_camera();
    img
}

fn save(dir: &std::path::Path, name: &str, img: &Image) {
    let path = dir.join(format!("{name}.jpg"));
    // small enough for the README
    for q in [92, 86, 80, 72, 60] {
        let mut jpeg = Vec::new();
        let mut enc = jpeg_encoder::Encoder::new(&mut jpeg, q);
        enc.set_optimized_huffman_tables(true);
        if enc.encode(&img.bytes, img.width, img.height, jpeg_encoder::ColorType::Rgba).is_err() {
            return eprintln!("gallery: cannot encode {name}");
        }
        if jpeg.len() < 240_000 || q == 60 {
            match std::fs::write(&path, &jpeg) {
                Ok(()) => eprintln!("gallery: {} {} KB", path.display(), jpeg.len() / 1000),
                Err(e) => eprintln!("gallery: {}: {e}", path.display()),
            }
            return;
        }
    }
}

/// `5" REALISTIC (720g)` -> `05_5in_realistic`
fn file_name(class: usize) -> String {
    let name = DRONE_SPECS[class].name.split(" (").next().unwrap_or("").replace('"', "in").to_lowercase();
    let words: Vec<&str> = name.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect();
    format!("{class:02}_{}", words.join("_"))
}

/// Halve a picture for the overview.
fn small(img: &Image, k: usize) -> Image {
    let (w, h) = (img.width as usize / k, img.height as usize / k);
    let at = |x: usize, y: usize, c: usize| img.bytes[(y * img.width as usize + x) * 4 + c] as usize;
    let bytes = (0..w * h * 4).map(|i| (0..k * k).map(|j| at(i / 4 % w * k + j % k, i / 4 / w * k + j / k, i % 4)).sum::<usize>() / (k * k)).map(|v| v as u8).collect();
    Image { bytes, width: w as u16, height: h as u16 }
}

pub async fn run(dir: &str) {
    let dir = std::path::Path::new(dir);
    if let Err(e) = std::fs::create_dir_all(dir) {
        return eprintln!("gallery: {}: {e}", dir.display());
    }
    let Some(studio) = Studio::new() else { return };
    let base = DroneBuild::default();
    let mut tiles = Vec::new();
    for (class, spec) in CLASS_ORDER.map(|c| (c, &DRONE_SPECS[c])) {
        let img = studio.shoot(&aircraft(class, base), 38.0, 24.0, W, H).await;
        save(dir, &file_name(class), &img);
        tiles.push((small(&img, 4), spec.name.to_string()));
    }
    save(dir, "all", &sheet("BOSCO TECH FPV  -  AIRCRAFT", &tiles, 4).await);
    save(dir, "sizes", &studio.shoot(&side_by_side(base), 0.0, 58.0, 1920, 1080).await);
    // frame styles, then colour schemes on both kinds of aircraft
    let look = |f: usize, a: usize, p: usize, l: usize| DroneBuild { frame_col: f, accent_col: a, prop_col: p, led_col: l, ..base };
    let schemes = [look(1, 1, 3, 1), look(2, 3, 0, 3), look(3, 4, 1, 2), look(5, 2, 2, 0)];
    let mut shots: Vec<(usize, DroneBuild, String)> = (0..FRAME_STYLE_NAMES.len()).map(|s| (5, DroneBuild { frame_style: s, ..base }, FRAME_STYLE_NAMES[s].to_string())).collect();
    for wing in [false, true] {
        for (i, b) in schemes.into_iter().enumerate() {
            let class = if wing { (FIRST_WING + i).min(WING_END - 1) } else { 5 };
            shots.push((class, b, format!("{} / {}", FRAME_COL_NAMES[b.frame_col], ACCENT_COL_NAMES[b.accent_col])));
        }
    }
    let mut tiles = Vec::new();
    for (class, b, name) in shots {
        tiles.push((studio.shoot(&aircraft(class, b), 38.0, 28.0, 400, 280).await, name));
    }
    save(dir, "styles", &sheet("FRAME STYLES AND COLOURS", &tiles, 4).await);
    eprintln!("gallery: done");
}
/// For `shaders::check`.
#[cfg(not(target_arch = "wasm32"))]
pub fn check() {
    Studio::new();
}

