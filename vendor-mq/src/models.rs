//! 3D shapes and models, loading 3d models from files, drawing 3D primitives.

use crate::{color::Color, get_context};

use crate::{quad_gl::DrawMode, texture::Texture2D};
use glam::{vec2, vec3, vec4, Quat, Vec2, Vec3, Vec4};

#[repr(C)]
#[derive(Clone, Debug, Copy)]
pub struct Vertex {
    pub position: Vec3,
    pub uv: Vec2,
    pub color: [u8; 4],
    /// Normal is not used by macroquad and is completely optional.
    /// Might be usefull for custom shaders.
    /// While normal is not used by macroquad, it is completely safe to use it
    /// to pass arbitary user data, hence Vec4.
    pub normal: Vec4,
}

impl Vertex {
    pub fn new(x: f32, y: f32, z: f32, u: f32, v: f32, color: Color) -> Vertex {
        Vertex {
            position: vec3(x, y, z),
            uv: vec2(u, v),
            color: color.into(),
            normal: vec4(0.0, 0.0, 0.0, 0.0),
        }
    }

    pub fn new2(position: Vec3, uv: Vec2, color: Color) -> Vertex {
        Vertex {
            position,
            uv,
            color: color.into(),
            normal: vec4(0.0, 0.0, 0.0, 0.0),
        }
    }
}

/// A `Vertex` in 24 bytes. What the last four mean is up to the vertex shader
/// (see `load_material_small`).
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct SmallVertex {
    pub position: Vec3,
    pub uv: Vec2,
    pub color: [u8; 4],
    pub normal: [u8; 4],
}

pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u16>,
    pub texture: Option<Texture2D>,
}

// Per-frame draw-workload counters for the BOSCO_STATS dev hook (issue #217):
// draw_mesh is the single funnel every 3D mesh passes through after frustum
// culling, so counting here gives a deterministic structural proxy for frame
// cost that does not depend on wall-clock noise under llvmpipe.
pub static DRAW_CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static DRAW_VERTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static DRAW_IDX: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn draw_mesh(mesh: &Mesh) {
    draw_triangles(&mesh.vertices, &mesh.indices, mesh.texture.as_ref());
}

/// `draw_mesh` for borrowed vertices, so small shapes need no allocation.
pub fn draw_triangles(vertices: &[Vertex], indices: &[u16], texture: Option<&Texture2D>) {
    DRAW_CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    DRAW_VERTS.fetch_add(vertices.len() as u64, std::sync::atomic::Ordering::Relaxed);
    DRAW_IDX.fetch_add(indices.len() as u64, std::sync::atomic::Ordering::Relaxed);

    let context = get_context();

    context.gl.texture(texture);
    context.gl.draw_mode(DrawMode::Triangles);
    context.gl.geometry(vertices, indices);
}

/// Buffers of dropped meshes. They are deleted after the next flush, when no
/// queued draw call can still point at them.
static DROPPED_BUFFERS: std::sync::Mutex<Vec<miniquad::BufferId>> = std::sync::Mutex::new(Vec::new());

pub(crate) fn take_dropped_buffers() -> Vec<miniquad::BufferId> {
    std::mem::take(&mut *DROPPED_BUFFERS.lock().unwrap())
}

/// Consecutive triangles of a `StaticMesh` and the box around them.
struct MeshPart {
    min: Vec3,
    max: Vec3,
    start: i32,
    count: i32,
    /// every vertex colour has full alpha
    opaque: bool,
}

/// A mesh uploaded to the GPU once and drawn from there every frame, for
/// geometry that does not change. Draws the same triangles in the same order
/// as `draw_mesh` would, minus the parts the caller reports as out of view.
pub struct StaticMesh {
    vertex_buffer: miniquad::BufferId,
    index_buffer: miniquad::BufferId,
    texture: Option<Texture2D>,
    vertices: usize,
    parts: Vec<MeshPart>,
}

impl StaticMesh {
    /// Indices per cullable part: 64 triangles.
    const PART: usize = 192;

    pub fn new(mesh: &Mesh) -> StaticMesh {
        let ctx = crate::get_quad_context();
        let vertex_buffer = ctx.new_buffer(
            miniquad::BufferType::VertexBuffer,
            miniquad::BufferUsage::Immutable,
            miniquad::BufferSource::slice(&mesh.vertices[..]),
        );
        let index_buffer = ctx.new_buffer(
            miniquad::BufferType::IndexBuffer,
            miniquad::BufferUsage::Immutable,
            miniquad::BufferSource::slice(&mesh.indices[..]),
        );
        let mut start = 0;
        let parts = mesh
            .indices
            .chunks(Self::PART)
            .map(|ix| {
                let (mut min, mut max) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
                for &i in ix {
                    let p = mesh.vertices[i as usize].position;
                    min = min.min(p);
                    max = max.max(p);
                }
                let opaque = ix.iter().all(|&i| mesh.vertices[i as usize].color[3] == 255);
                let part = MeshPart { min, max, start, count: ix.len() as i32, opaque };
                start += ix.len() as i32;
                part
            })
            .collect();
        StaticMesh {
            vertex_buffer,
            index_buffer,
            texture: mesh.texture.clone(),
            vertices: mesh.vertices.len(),
            parts,
        }
    }

    pub fn vertex_count(&self) -> usize {
        self.vertices
    }

    /// Draw the whole mesh.
    pub fn draw(&self) {
        self.draw_visible(|_, _| true);
    }

    /// Draw the parts whose bounding box (min, max) passes `sees`.
    pub fn draw_visible(&self, sees: impl Fn(Vec3, Vec3) -> bool) {
        self.draw_parts(self.parts.iter().filter(|p| sees(p.min, p.max)));
    }

    /// `draw_visible` for only the opaque or only the see-through parts.
    pub fn draw_part(&self, opaque: bool, sees: impl Fn(Vec3, Vec3) -> bool) {
        self.draw_parts(self.parts.iter().filter(|p| p.opaque == opaque && sees(p.min, p.max)));
    }

    /// `draw_visible` in blocks of 8 parts, the nearest block first.
    pub fn draw_near_first(&self, eye: Vec3, sees: impl Fn(Vec3, Vec3) -> bool) {
        let mut blocks: Vec<(f32, &[MeshPart])> = self
            .parts
            .chunks(8)
            .map(|b| (b.iter().map(|p| eye.distance_squared(eye.clamp(p.min, p.max))).fold(f32::MAX, f32::min), b))
            .collect();
        blocks.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, b) in blocks {
            self.draw_parts(b.iter().filter(|p| sees(p.min, p.max)));
        }
    }

    fn draw_parts<'a>(&self, parts: impl Iterator<Item = &'a MeshPart>) {
        // hidden gaps up to this many indices are drawn anyway: cheaper
        // than one more draw call
        const GAP: i32 = 1536;
        let mut ranges: Vec<(i32, i32)> = Vec::new();
        let mut drawn = 0;
        for p in parts {
            match ranges.last_mut() {
                Some((start, count)) if p.start - (*start + *count) <= GAP => {
                    *count = p.start + p.count - *start;
                }
                _ => ranges.push((p.start, p.count)),
            }
        }
        for r in &ranges {
            drawn += r.1 as u64;
        }
        if ranges.is_empty() {
            return;
        }
        DRAW_CALLS.fetch_add(ranges.len() as u64, std::sync::atomic::Ordering::Relaxed);
        DRAW_IDX.fetch_add(drawn, std::sync::atomic::Ordering::Relaxed);

        let context = get_context();
        context.gl.texture(self.texture.as_ref());
        context.gl.draw_mode(DrawMode::Triangles);
        context
            .gl
            .retained_geometry(self.vertex_buffer, self.index_buffer, ranges.into_iter());
    }
}

impl Drop for StaticMesh {
    fn drop(&mut self) {
        if let Ok(mut dropped) = DROPPED_BUFFERS.lock() {
            dropped.push(self.vertex_buffer);
            dropped.push(self.index_buffer);
        }
    }
}

/// Vertices uploaded once, drawn with an index list chosen every frame (one
/// draw call for any subset, in any order).
pub struct StaticVertices {
    vertex_buffer: miniquad::BufferId,
    texture: Option<Texture2D>,
}

impl StaticVertices {
    pub fn new(vertices: &[Vertex], texture: Option<Texture2D>) -> StaticVertices {
        StaticVertices {
            texture,
            vertex_buffer: crate::get_quad_context().new_buffer(
                miniquad::BufferType::VertexBuffer,
                miniquad::BufferUsage::Immutable,
                miniquad::BufferSource::slice(vertices),
            ),
        }
    }

    pub fn draw(&self, indices: &[u32]) {
        if indices.is_empty() {
            return;
        }
        DRAW_CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        DRAW_IDX.fetch_add(indices.len() as u64, std::sync::atomic::Ordering::Relaxed);
        let context = get_context();
        context.gl.texture(self.texture.as_ref());
        context.gl.draw_mode(DrawMode::Triangles);
        context.gl.retained_vertices(self.vertex_buffer, indices);
    }
}

impl Drop for StaticVertices {
    fn drop(&mut self) {
        if let Ok(mut dropped) = DROPPED_BUFFERS.lock() {
            dropped.push(self.vertex_buffer);
        }
    }
}

/// Vertices and indices uploaded once; every draw picks index ranges.
pub struct StaticRanges {
    vertex_buffer: miniquad::BufferId,
    index_buffer: miniquad::BufferId,
    texture: Option<Texture2D>,
    count: i32,
}

impl StaticRanges {
    pub fn new(vertices: &[Vertex], indices: &[u32], texture: Option<Texture2D>) -> StaticRanges {
        Self::with(vertices, indices, texture)
    }

    /// For up to 65536 vertices and a material of `load_material_small`.
    pub fn small(vertices: &[SmallVertex], indices: &[u16], texture: Option<Texture2D>) -> StaticRanges {
        Self::with(vertices, indices, texture)
    }

    fn with<V, I>(vertices: &[V], indices: &[I], texture: Option<Texture2D>) -> StaticRanges {
        let ctx = crate::get_quad_context();
        StaticRanges {
            vertex_buffer: ctx.new_buffer(
                miniquad::BufferType::VertexBuffer,
                miniquad::BufferUsage::Immutable,
                miniquad::BufferSource::slice(vertices),
            ),
            index_buffer: ctx.new_buffer(
                miniquad::BufferType::IndexBuffer,
                miniquad::BufferUsage::Immutable,
                miniquad::BufferSource::slice(indices),
            ),
            texture,
            count: indices.len() as i32,
        }
    }

    /// The same with this texture.
    pub fn textured(mut self, texture: Texture2D) -> StaticRanges {
        self.texture = Some(texture);
        self
    }

    pub fn draw_all(&self) {
        self.draw(&[(0, self.count)]);
    }

    /// Draw `(first index, index count)` ranges in the given order.
    pub fn draw(&self, ranges: &[(i32, i32)]) {
        let used = || ranges.iter().copied().filter(|r| r.1 > 0);
        DRAW_CALLS.fetch_add(used().count() as u64, std::sync::atomic::Ordering::Relaxed);
        DRAW_IDX.fetch_add(used().map(|r| r.1 as u64).sum(), std::sync::atomic::Ordering::Relaxed);
        let context = get_context();
        context.gl.texture(self.texture.as_ref());
        context.gl.draw_mode(DrawMode::Triangles);
        context
            .gl
            .retained_geometry(self.vertex_buffer, self.index_buffer, used());
    }
}

impl Drop for StaticRanges {
    fn drop(&mut self) {
        if let Ok(mut dropped) = DROPPED_BUFFERS.lock() {
            dropped.push(self.vertex_buffer);
            dropped.push(self.index_buffer);
        }
    }
}

fn draw_quad(vertices: [Vertex; 4]) {
    let context = get_context();
    let indices = [0, 1, 2, 0, 2, 3];
    context.gl.draw_mode(DrawMode::Triangles);
    context.gl.geometry(&vertices, &indices);
}

pub fn draw_line_3d(start: Vec3, end: Vec3, color: Color) {
    let context = get_context();
    let uv = vec2(0., 0.);
    let indices = [0, 1];

    let line = [Vertex::new2(start, uv, color), Vertex::new2(end, uv, color)];

    context.gl.texture(None);
    context.gl.draw_mode(DrawMode::Lines);
    context.gl.geometry(&line, &indices);
}

/// Draw a grid centered at (0, 0, 0)
pub fn draw_grid(slices: u32, spacing: f32, axes_color: Color, other_color: Color) {
    draw_grid_ex(
        slices,
        spacing,
        axes_color,
        other_color,
        vec3(0., 0., 0.),
        Quat::IDENTITY,
    );
}

/// Draw a rotated grid centered at a specified point
pub fn draw_grid_ex(
    slices: u32,
    spacing: f32,
    axes_color: Color,
    other_color: Color,
    center: Vec3,
    rotation: Quat,
) {
    let half_slices = (slices as i32) / 2;
    for i in -half_slices..half_slices + 1 {
        let color = if i == 0 { axes_color } else { other_color };

        let start = vec3(i as f32 * spacing, 0., -half_slices as f32 * spacing);
        let end = vec3(i as f32 * spacing, 0., half_slices as f32 * spacing);

        draw_line_3d(
            rotation.mul_vec3(start) + center,
            rotation.mul_vec3(end) + center,
            color,
        );

        let start = vec3(-half_slices as f32 * spacing, 0., i as f32 * spacing);
        let end = vec3(half_slices as f32 * spacing, 0., i as f32 * spacing);

        draw_line_3d(
            rotation.mul_vec3(start) + center,
            rotation.mul_vec3(end) + center,
            color,
        );
    }
}

pub fn draw_plane(center: Vec3, size: Vec2, texture: Option<&Texture2D>, color: Color) {
    let v1 = Vertex::new2(center + vec3(-size.x, 0., -size.y), vec2(0., 0.), color);
    let v2 = Vertex::new2(center + vec3(-size.x, 0., size.y), vec2(0., 1.), color);
    let v3 = Vertex::new2(center + vec3(size.x, 0., size.y), vec2(1., 1.), color);
    let v4 = Vertex::new2(center + vec3(size.x, 0., -size.y), vec2(1., 0.), color);

    {
        let context = get_context();
        context.gl.texture(texture);
    }
    draw_quad([v1, v2, v3, v4]);
}

/// Draw an affine (2D) parallelogram at given position, as two triangles.
///
/// The drawn parallelogram will have the vertices: `offset`, `offset + e1`, `offset + e2` and `offset + e1 + e2`
///
/// # Arguments
///
/// * `offset` - Offset of the first point from the origin
/// * `e1`, `e2` - Base vectors for the parallelogram
/// * `texture` - Optional [Texture2D] to apply, which will be streched on the entire shape (todo!
/// support custom uv values per vertex)
/// * `color` - The [Color] to draw the parallelogram
///
/// # Examples
///
/// Draw an axis aligned rectangle
/// ```no_run
/// # use macroquad::prelude::*;
/// draw_affine_parallelogram(Vec3::ZERO, 3. * Vec3::X, 5. * Vec3::Z, None, RED);
/// ```
pub fn draw_affine_parallelogram(
    offset: Vec3,
    e1: Vec3,
    e2: Vec3,
    texture: Option<&Texture2D>,
    color: Color,
) {
    let v1 = Vertex::new2(offset, vec2(0., 0.), color);
    let v2 = Vertex::new2(offset + e1, vec2(0., 1.), color);
    let v3 = Vertex::new2(offset + e1 + e2, vec2(1., 1.), color);
    let v4 = Vertex::new2(offset + e2, vec2(1., 0.), color);

    {
        let context = get_context();
        context.gl.texture(texture);
    }
    draw_quad([v1, v2, v3, v4]);
}

/// Draw an affine (3D) parallelepiped at given position, using six parallelograms.
///
/// The drawn parallelepiped will be built from the followwing parallelograms:
///
/// * `offset, offset + e1, offset + e2`
/// * `offset, offset + e2, offset + e3`
/// * `offset, offset + e1, offset + e3`
/// * `offset, offset + e1 + e2, offset + e1 + e3`
/// * `offset, offset + e2 + e1, offset + e2 + e3`
/// * `offset, offset + e3 + e1, offset + e3 + e2`
///
/// # Arguments
///
/// * `offset` - Offset of the first point from the origin
/// * `e1`, `e2`, `e3` - Base vectors for the parallelepiped
/// * `texture` - Optional [Texture2D] to apply, which will repeat on each face (todo!
/// support custom uv values per vertex, multiple textures?)
/// * `color` - The [Color] to draw the parallelepiped (todo! support color per face?)
///
/// # Examples
///
/// Draw an axis aligned cube
/// ```no_run
/// # use macroquad::prelude::*;
/// draw_affine_parallelepiped(Vec3::ZERO, 3. * Vec3::X, 2. * Vec3::Y, 5. * Vec3::Z, None, RED);
/// ```
pub fn draw_affine_parallelepiped(
    offset: Vec3,
    e1: Vec3,
    e2: Vec3,
    e3: Vec3,
    texture: Option<&Texture2D>,
    color: Color,
) {
    draw_affine_parallelogram(offset, e1, e2, texture, color);
    draw_affine_parallelogram(offset, e1, e3, texture, color);
    draw_affine_parallelogram(offset, e2, e3, texture, color);

    draw_affine_parallelogram(offset + e1, e2, e3, texture, color);
    draw_affine_parallelogram(offset + e2, e1, e3, texture, color);
    draw_affine_parallelogram(offset + e3, e1, e2, texture, color);
}

/// Indices of the six faces `cube_vertices` returns.
pub const CUBE_INDICES: [u16; 36] = [
    0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7, 8, 9, 10, 8, 10, 11, 12, 13, 14, 12, 14, 15, 16, 17, 18, 16, 18,
    19, 20, 21, 22, 20, 22, 23,
];

pub fn draw_cube(position: Vec3, size: Vec3, texture: Option<&Texture2D>, color: Color) {
    let context = get_context();
    context.gl.texture(texture);
    context.gl.draw_mode(DrawMode::Triangles);
    context
        .gl
        .geometry(&cube_vertices(position, size, color), &CUBE_INDICES);
}

/// The 24 vertices `draw_cube` draws, four per face.
pub fn cube_vertices(position: Vec3, size: Vec3, color: Color) -> [Vertex; 24] {

    let (x, y, z) = (position.x, position.y, position.z);
    let (width, height, length) = (size.x, size.y, size.z);

    // Front face
    let bl_pos = vec3(x - width / 2., y - height / 2., z + length / 2.);
    let bl_uv = vec2(0., 0.);
    let br_pos = vec3(x + width / 2., y - height / 2., z + length / 2.);
    let br_uv = vec2(1., 0.);

    let tr_pos = vec3(x + width / 2., y + height / 2., z + length / 2.);
    let tr_uv = vec2(1., 1.);

    let tl_pos = vec3(x - width / 2., y + height / 2., z + length / 2.);
    let tl_uv = vec2(0., 1.);

    let front = [
        Vertex::new2(bl_pos, bl_uv, color),
        Vertex::new2(br_pos, br_uv, color),
        Vertex::new2(tr_pos, tr_uv, color),
        Vertex::new2(tl_pos, tl_uv, color),
    ];

    // Back face
    let bl_pos = vec3(x - width / 2., y - height / 2., z - length / 2.);
    let bl_uv = vec2(0., 0.);
    let br_pos = vec3(x + width / 2., y - height / 2., z - length / 2.);
    let br_uv = vec2(1., 0.);

    let tr_pos = vec3(x + width / 2., y + height / 2., z - length / 2.);
    let tr_uv = vec2(1., 1.);

    let tl_pos = vec3(x - width / 2., y + height / 2., z - length / 2.);
    let tl_uv = vec2(0., 1.);

    let back = [
        Vertex::new2(bl_pos, bl_uv, color),
        Vertex::new2(br_pos, br_uv, color),
        Vertex::new2(tr_pos, tr_uv, color),
        Vertex::new2(tl_pos, tl_uv, color),
    ];

    // Top face
    let bl_pos = vec3(x - width / 2., y + height / 2., z - length / 2.);
    let bl_uv = vec2(0., 1.);
    let br_pos = vec3(x - width / 2., y + height / 2., z + length / 2.);
    let br_uv = vec2(0., 0.);

    let tr_pos = vec3(x + width / 2., y + height / 2., z + length / 2.);
    let tr_uv = vec2(1., 0.);

    let tl_pos = vec3(x + width / 2., y + height / 2., z - length / 2.);
    let tl_uv = vec2(1., 1.);

    let top = [
        Vertex::new2(bl_pos, bl_uv, color),
        Vertex::new2(br_pos, br_uv, color),
        Vertex::new2(tr_pos, tr_uv, color),
        Vertex::new2(tl_pos, tl_uv, color),
    ];

    // Bottom face
    let bl_pos = vec3(x - width / 2., y - height / 2., z - length / 2.);
    let bl_uv = vec2(0., 1.);
    let br_pos = vec3(x - width / 2., y - height / 2., z + length / 2.);
    let br_uv = vec2(0., 0.);

    let tr_pos = vec3(x + width / 2., y - height / 2., z + length / 2.);
    let tr_uv = vec2(1., 0.);

    let tl_pos = vec3(x + width / 2., y - height / 2., z - length / 2.);
    let tl_uv = vec2(1., 1.);

    let bottom = [
        Vertex::new2(bl_pos, bl_uv, color),
        Vertex::new2(br_pos, br_uv, color),
        Vertex::new2(tr_pos, tr_uv, color),
        Vertex::new2(tl_pos, tl_uv, color),
    ];

    // Right face
    let bl_pos = vec3(x + width / 2., y - height / 2., z - length / 2.);
    let bl_uv = vec2(0., 1.);
    let br_pos = vec3(x + width / 2., y + height / 2., z - length / 2.);
    let br_uv = vec2(0., 0.);

    let tr_pos = vec3(x + width / 2., y + height / 2., z + length / 2.);
    let tr_uv = vec2(1., 0.);

    let tl_pos = vec3(x + width / 2., y - height / 2., z + length / 2.);
    let tl_uv = vec2(1., 1.);

    let right = [
        Vertex::new2(bl_pos, bl_uv, color),
        Vertex::new2(br_pos, br_uv, color),
        Vertex::new2(tr_pos, tr_uv, color),
        Vertex::new2(tl_pos, tl_uv, color),
    ];

    // Left face
    let bl_pos = vec3(x - width / 2., y - height / 2., z - length / 2.);
    let bl_uv = vec2(0., 1.);
    let br_pos = vec3(x - width / 2., y + height / 2., z - length / 2.);
    let br_uv = vec2(0., 0.);

    let tr_pos = vec3(x - width / 2., y + height / 2., z + length / 2.);
    let tr_uv = vec2(1., 0.);

    let tl_pos = vec3(x - width / 2., y - height / 2., z + length / 2.);
    let tl_uv = vec2(1., 1.);

    let left = [
        Vertex::new2(bl_pos, bl_uv, color),
        Vertex::new2(br_pos, br_uv, color),
        Vertex::new2(tr_pos, tr_uv, color),
        Vertex::new2(tl_pos, tl_uv, color),
    ];

    let mut out = [front[0]; 24];
    for (dst, face) in out.chunks_exact_mut(4).zip([front, back, top, bottom, right, left]) {
        dst.copy_from_slice(&face);
    }
    out
}


pub fn draw_cube_wires(position: Vec3, size: Vec3, color: Color) {
    let (x, y, z) = (position.x, position.y, position.z);
    let (width, height, length) = (size.x, size.y, size.z);

    // Front Face

    // Bottom Line
    draw_line_3d(
        vec3(x - width / 2., y - height / 2., z + length / 2.),
        vec3(x + width / 2., y - height / 2., z + length / 2.),
        color,
    );

    // Left Line
    draw_line_3d(
        vec3(x + width / 2., y - height / 2., z + length / 2.),
        vec3(x + width / 2., y + height / 2., z + length / 2.),
        color,
    );

    // Top Line
    draw_line_3d(
        vec3(x + width / 2., y + height / 2., z + length / 2.),
        vec3(x - width / 2., y + height / 2., z + length / 2.),
        color,
    );

    // Right Line
    draw_line_3d(
        vec3(x - width / 2., y + height / 2., z + length / 2.),
        vec3(x - width / 2., y - height / 2., z + length / 2.),
        color,
    );

    // Back Face
    // Bottom Line
    draw_line_3d(
        vec3(x - width / 2., y - height / 2., z - length / 2.),
        vec3(x + width / 2., y - height / 2., z - length / 2.),
        color,
    );

    // Left Line
    draw_line_3d(
        vec3(x + width / 2., y - height / 2., z - length / 2.),
        vec3(x + width / 2., y + height / 2., z - length / 2.),
        color,
    );

    // Top Line
    draw_line_3d(
        vec3(x + width / 2., y + height / 2., z - length / 2.),
        vec3(x - width / 2., y + height / 2., z - length / 2.),
        color,
    );

    // Right Line
    draw_line_3d(
        vec3(x - width / 2., y + height / 2., z - length / 2.),
        vec3(x - width / 2., y - height / 2., z - length / 2.),
        color,
    );

    // Top Face
    // Left Line
    draw_line_3d(
        vec3(x - width / 2., y + height / 2., z + length / 2.),
        vec3(x - width / 2., y + height / 2., z - length / 2.),
        color,
    );

    // Right Line
    draw_line_3d(
        vec3(x + width / 2., y + height / 2., z + length / 2.),
        vec3(x + width / 2., y + height / 2., z - length / 2.),
        color,
    );

    // Bottom Face
    // Left Line
    draw_line_3d(
        vec3(x - width / 2., y - height / 2., z + length / 2.),
        vec3(x - width / 2., y - height / 2., z - length / 2.),
        color,
    );

    // Right Line
    draw_line_3d(
        vec3(x + width / 2., y - height / 2., z + length / 2.),
        vec3(x + width / 2., y - height / 2., z - length / 2.),
        color,
    );
}

#[derive(Debug, Clone)]
pub struct DrawSphereParams {
    pub rings: usize,
    pub slices: usize,
    pub draw_mode: DrawMode,
}

impl Default for DrawSphereParams {
    fn default() -> DrawSphereParams {
        DrawSphereParams {
            rings: 16,
            slices: 16,
            draw_mode: DrawMode::Triangles,
        }
    }
}

pub fn draw_sphere(center: Vec3, radius: f32, texture: Option<&Texture2D>, color: Color) {
    draw_sphere_ex(center, radius, texture, color, Default::default());
}

pub fn draw_sphere_wires(center: Vec3, radius: f32, texture: Option<&Texture2D>, color: Color) {
    let params = DrawSphereParams {
        draw_mode: DrawMode::Lines,
        ..Default::default()
    };
    draw_sphere_ex(center, radius, texture, color, params);
}

pub fn draw_sphere_ex(
    center: Vec3,
    radius: f32,
    texture: Option<&Texture2D>,
    color: Color,
    params: DrawSphereParams,
) {
    let context = get_context();

    let rings = params.rings;
    let slices = params.slices;

    let scale = vec3(radius, radius, radius);

    context.gl.texture(texture);
    context.gl.draw_mode(params.draw_mode);

    for i in 0..rings + 1 {
        for j in 0..slices {
            use std::f32::consts::PI;

            let pi34 = PI / 2. * 3.;
            let pi2 = PI * 2.;
            let i = i as f32;
            let j = j as f32;
            let rings: f32 = rings as _;
            let slices: f32 = slices as _;

            let v1 = vec3(
                (pi34 + (PI / (rings + 1.)) * i).cos() * (j * pi2 / slices).sin(),
                (pi34 + (PI / (rings + 1.)) * i).sin(),
                (pi34 + (PI / (rings + 1.)) * i).cos() * (j * pi2 / slices).cos(),
            );
            let uv1 = vec2(i / rings, j / slices);
            let v2 = vec3(
                (pi34 + (PI / (rings + 1.)) * (i + 1.)).cos() * ((j + 1.) * pi2 / slices).sin(),
                (pi34 + (PI / (rings + 1.)) * (i + 1.)).sin(),
                (pi34 + (PI / (rings + 1.)) * (i + 1.)).cos() * ((j + 1.) * pi2 / slices).cos(),
            );
            let uv2 = vec2((i + 1.) / rings, (j + 1.) / slices);
            let v3 = vec3(
                (pi34 + (PI / (rings + 1.)) * (i + 1.)).cos() * (j * pi2 / slices).sin(),
                (pi34 + (PI / (rings + 1.)) * (i + 1.)).sin(),
                (pi34 + (PI / (rings + 1.)) * (i + 1.)).cos() * (j * pi2 / slices).cos(),
            );
            let uv3 = vec2((i + 1.) / rings, j / slices);

            context.gl.geometry(
                &[
                    Vertex::new2(v1 * scale + center, uv1, color),
                    Vertex::new2(v2 * scale + center, uv2, color),
                    Vertex::new2(v3 * scale + center, uv3, color),
                ],
                &[0, 1, 2],
            );

            let v1 = vec3(
                (pi34 + (PI / (rings + 1.)) * i).cos() * (j * pi2 / slices).sin(),
                (pi34 + (PI / (rings + 1.)) * i).sin(),
                (pi34 + (PI / (rings + 1.)) * i).cos() * (j * pi2 / slices).cos(),
            );
            let uv1 = vec2(i / rings, j / slices);
            let v2 = vec3(
                (pi34 + (PI / (rings + 1.)) * (i)).cos() * ((j + 1.) * pi2 / slices).sin(),
                (pi34 + (PI / (rings + 1.)) * (i)).sin(),
                (pi34 + (PI / (rings + 1.)) * (i)).cos() * ((j + 1.) * pi2 / slices).cos(),
            );
            let uv2 = vec2(i / rings, (j + 1.) / slices);
            let v3 = vec3(
                (pi34 + (PI / (rings + 1.)) * (i + 1.)).cos() * ((j + 1.) * pi2 / slices).sin(),
                (pi34 + (PI / (rings + 1.)) * (i + 1.)).sin(),
                (pi34 + (PI / (rings + 1.)) * (i + 1.)).cos() * ((j + 1.) * pi2 / slices).cos(),
            );
            let uv3 = vec2((i + 1.) / rings, (j + 1.) / slices);

            context.gl.geometry(
                &[
                    Vertex::new2(v1 * scale + center, uv1, color),
                    Vertex::new2(v2 * scale + center, uv2, color),
                    Vertex::new2(v3 * scale + center, uv3, color),
                ],
                &[0, 1, 2],
            );
        }
    }
}

#[derive(Debug, Clone)]
pub struct DrawCylinderParams {
    pub sides: usize,
    pub draw_mode: DrawMode,
}

impl Default for DrawCylinderParams {
    fn default() -> DrawCylinderParams {
        DrawCylinderParams {
            sides: 16,
            draw_mode: DrawMode::Triangles,
        }
    }
}

pub fn draw_cylinder(
    position: Vec3,
    radius_top: f32,
    radius_bottom: f32,
    height: f32,
    texture: Option<&Texture2D>,
    color: Color,
) {
    draw_cylinder_ex(
        position,
        radius_top,
        radius_bottom,
        height,
        texture,
        color,
        Default::default(),
    );
}

pub fn draw_cylinder_wires(
    position: Vec3,
    radius_top: f32,
    radius_bottom: f32,
    height: f32,
    texture: Option<&Texture2D>,
    color: Color,
) {
    let params = DrawCylinderParams {
        draw_mode: DrawMode::Lines,
        ..Default::default()
    };
    draw_cylinder_ex(
        position,
        radius_top,
        radius_bottom,
        height,
        texture,
        color,
        params,
    );
}

//Note: can also be used to draw a cone by setting radius_top or radius_bottom to 0
pub fn draw_cylinder_ex(
    position: Vec3,
    radius_top: f32,
    radius_bottom: f32,
    height: f32,
    texture: Option<&Texture2D>,
    color: Color,
    params: DrawCylinderParams,
) {
    let context = get_context();

    let sides = params.sides;

    context.gl.texture(texture);
    context.gl.draw_mode(params.draw_mode);

    use std::f32::consts::PI;
    let angle_step = PI * 2.0 / sides as f32;
    // one direction per edge, shared by the body and both caps
    let rim: Vec<(f32, f32)> = (0..sides + 2)
        .map(|i| (i as f32 * angle_step).sin_cos())
        .collect();
    let at = |i: usize, radius: f32, y: f32| vec3(rim[i].0 * radius, y, rim[i].1 * radius);

    let mut vertices: Vec<Vertex> = Vec::with_capacity((sides + 1) * 12);
    let mut triangle = |v1: Vec3, v2: Vec3, v3: Vec3| {
        vertices.extend([
            Vertex::new2(v1 + position, vec2(0.0, 0.0), color),
            Vertex::new2(v2 + position, vec2(1.0, 0.0), color),
            Vertex::new2(v3 + position, vec2(1.0, 1.0), color),
        ]);
    };
    //draw body
    for i in 0..sides + 1 {
        triangle(
            at(i, radius_bottom, 0.0),
            at(i + 1, radius_bottom, 0.0),
            at(i + 1, radius_top, height),
        );
        triangle(
            at(i, radius_top, height),
            at(i, radius_bottom, 0.0),
            at(i + 1, radius_top, height),
        );
    }
    //draw cap
    for i in 0..sides + 1 {
        triangle(vec3(0.0, height, 0.0), at(i, radius_top, height), at(i + 1, radius_top, height));
    }
    //draw base
    for i in 0..sides + 1 {
        triangle(vec3(0.0, 0.0, 0.0), at(i, radius_bottom, 0.0), at(i + 1, radius_bottom, 0.0));
    }
    // whole triangles that u16 indices can reach
    for chunk in vertices.chunks(65532) {
        let indices: Vec<u16> = (0..chunk.len() as u16).collect();
        context.gl.geometry(chunk, &indices);
    }
}
