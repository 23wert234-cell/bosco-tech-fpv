//! Legacy module, code should be either removed or moved to different modules

use miniquad::*;

pub use miniquad::{FilterMode, TextureId as MiniquadTexture, UniformDesc};

use crate::{color::Color, logging::warn, telemetry, texture::Texture2D, tobytes::ToBytes, Error};

pub(crate) use crate::models::Vertex;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DrawMode {
    Triangles,
    Lines,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlPipeline(usize);

/// Where a draw call takes its geometry from.
#[derive(Clone, Copy, PartialEq)]
enum DrawSource {
    /// vertices and indices streamed this frame
    Stream,
    /// retained buffers; `indices_start`/`indices_count` address `retained_ranges`
    Retained(BufferId, BufferId),
    /// retained vertices, indices streamed this frame
    RetainedVertices(BufferId),
}

/// The uniform bytes of a material as they were when something was queued: in
/// which flush, and from where on in `QuadGl::uniforms`.
#[derive(Clone, Copy, PartialEq)]
struct Held {
    flush: u64,
    at: usize,
}

struct DrawCall {
    source: DrawSource,
    vertices_count: usize,
    indices_count: usize,
    vertices_start: usize,
    indices_start: usize,

    clip: Option<(i32, i32, i32, i32)>,
    viewport: Option<(i32, i32, i32, i32)>,
    texture: Option<miniquad::TextureId>,

    model: glam::Mat4,

    draw_mode: DrawMode,
    pipeline: GlPipeline,
    /// where they are in `QuadGl::uniforms`
    uniforms: Option<Held>,
    render_pass: Option<RenderPass>,
    capture: bool,
}

impl DrawCall {
    const fn new(
        texture: Option<miniquad::TextureId>,
        model: glam::Mat4,
        draw_mode: DrawMode,
        pipeline: GlPipeline,
        uniforms: Option<Held>,
        render_pass: Option<RenderPass>,
    ) -> DrawCall {
        DrawCall {
            source: DrawSource::Stream,
            vertices_start: 0,
            indices_start: 0,
            vertices_count: 0,
            indices_count: 0,
            viewport: None,
            clip: None,
            texture,
            model,
            draw_mode,
            pipeline,
            uniforms,
            render_pass,
            capture: false,
        }
    }
}

struct MagicSnapshotter {
    pipeline: Pipeline,
    bindings: Bindings,
    pass: Option<RenderPass>,

    screen_texture: Option<miniquad::TextureId>,
}

mod snapshotter_shader {
    use miniquad::{ShaderMeta, UniformBlockLayout};

    pub const VERTEX: &str = r#"#version 100
    attribute vec2 position;
    attribute vec2 texcoord;

    varying lowp vec2 uv;

    void main() {
        gl_Position = vec4(position, 0, 1);
        uv = texcoord;
    }"#;

    pub const FRAGMENT: &str = r#"#version 100
    varying lowp vec2 uv;

    uniform sampler2D Texture;

    void main() {
        gl_FragColor = texture2D(Texture, uv);
    }"#;

    pub const METAL: &str = r#"#include <metal_stdlib>
    using namespace metal;

    struct Vertex
    {
        float2 position    [[attribute(0)]];
        float2 texcoord    [[attribute(1)]];
    };

    struct RasterizerData
    {
        float4 position [[position]];
        float2 uv [[user(locn1)]];
    };

    vertex RasterizerData vertexShader(Vertex v [[stage_in]])
    {
        RasterizerData out;

        out.position = float4(v.position, 0, 1);
        out.uv = v.texcoord;

        return out;
    }

    fragment float4 fragmentShader(RasterizerData in [[stage_in]], texture2d<float> tex [[texture(0)]], sampler texSmplr [[sampler(0)]])
    {
        return tex.sample(texSmplr, in.uv);
    }"#;

    pub fn meta() -> ShaderMeta {
        ShaderMeta {
            images: vec!["Texture".to_string()],
            uniforms: UniformBlockLayout { uniforms: vec![] },
        }
    }
}

impl MagicSnapshotter {
    fn new(ctx: &mut dyn RenderingBackend) -> MagicSnapshotter {
        let shader = ctx
            .new_shader(
                match ctx.info().backend {
                    Backend::OpenGl => ShaderSource::Glsl {
                        vertex: snapshotter_shader::VERTEX,
                        fragment: snapshotter_shader::FRAGMENT,
                    },
                    Backend::Metal => ShaderSource::Msl {
                        program: snapshotter_shader::METAL,
                    },
                },
                snapshotter_shader::meta(),
            )
            .unwrap_or_else(|e| panic!("Failed to load shader: {e}"));

        let pipeline = ctx.new_pipeline(
            &[BufferLayout::default()],
            &[
                VertexAttribute::new("position", VertexFormat::Float2),
                VertexAttribute::new("texcoord", VertexFormat::Float2),
            ],
            shader,
            PipelineParams::default(),
        );

        #[rustfmt::skip]
        let vertices: [f32; 16] = [
             -1.0, -1.0, 0., 0.,
             1.0, -1.0, 1., 0. ,
             1.0,  1.0, 1., 1. ,
            -1.0,  1.0, 0., 1. ,
        ];
        let vertex_buffer = ctx.new_buffer(
            BufferType::VertexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&vertices),
        );

        let indices: [u16; 6] = [0, 1, 2, 0, 2, 3];
        let index_buffer = ctx.new_buffer(
            BufferType::IndexBuffer,
            BufferUsage::Immutable,
            BufferSource::slice(&indices),
        );

        let bindings = Bindings {
            vertex_buffers: vec![vertex_buffer],
            index_buffer,
            images: vec![ctx.new_texture_from_rgba8(1, 1, &[0, 0, 0, 0])],
        };

        MagicSnapshotter {
            pipeline,
            bindings,
            pass: None,
            screen_texture: None,
        }
    }

    fn snapshot(&mut self, ctx: &mut dyn RenderingBackend, camera_render_pass: Option<RenderPass>) {
        if let Some(camera_render_pass) = camera_render_pass {
            let texture = ctx.render_pass_texture(camera_render_pass);
            if self.pass.is_none() {
                let miniquad::TextureParams {
                    width,
                    height,
                    format,
                    ..
                } = ctx.texture_params(texture);
                let color_img = ctx.new_render_texture(TextureParams {
                    width,
                    height,
                    format,
                    ..Default::default()
                });

                self.pass = Some(ctx.new_render_pass(color_img, None));
                self.screen_texture = Some(color_img);
            }

            if self.bindings.images.len() == 0 {
                self.bindings.images.push(texture);
            } else {
                self.bindings.images[0] = texture;
            }
            ctx.begin_pass(
                Some(self.pass.unwrap()),
                PassAction::clear_color(1.0, 0.0, 1.0, 1.),
            );
            ctx.apply_pipeline(&self.pipeline);
            ctx.apply_bindings(&self.bindings);
            ctx.draw(0, 6, 1);
            ctx.end_render_pass();
        } else {
            let (screen_width, screen_height) = miniquad::window::screen_size();
            if self.screen_texture.is_none()
                || self
                    .screen_texture
                    .map(|t| {
                        let (w, h) = ctx.texture_size(t);
                        w != screen_width as _ || h != screen_height as _
                    })
                    .unwrap_or(false)
            {
                self.screen_texture = Some(ctx.new_render_texture(TextureParams {
                    width: screen_width as _,
                    height: screen_height as _,
                    ..Default::default()
                }));
            }

            let texture = self.screen_texture.unwrap();
            Texture2D::unmanaged(texture).grab_screen();
        }
    }
}

struct GlState {
    texture: Option<miniquad::TextureId>,
    draw_mode: DrawMode,
    clip: Option<(i32, i32, i32, i32)>,
    viewport: Option<(i32, i32, i32, i32)>,
    model_stack: Vec<glam::Mat4>,
    pipeline: Option<GlPipeline>,
    depth_test_enable: bool,

    break_batching: bool,
    snapshotter: MagicSnapshotter,

    render_pass: Option<RenderPass>,
    capture: bool,
}

impl GlState {
    fn model(&self) -> glam::Mat4 {
        *self.model_stack.last().unwrap()
    }
}

#[derive(Clone, Debug)]
struct Uniform {
    name: String,
    uniform_type: UniformType,
    byte_offset: usize,
    byte_size: usize,
}

#[derive(Clone)]
struct PipelineExt {
    pipeline: miniquad::Pipeline,
    wants_screen_texture: bool,
    uniforms: Vec<Uniform>,
    uniforms_data: Vec<u8>,
    textures: Vec<String>,
    /// in the order of `textures`
    textures_data: Vec<Option<MiniquadTexture>>,
    /// the uniform set last, and which one came after each the last time:
    /// they are set in the same order every frame
    last: usize,
    after: Vec<usize>,
    /// the same bytes as in `uniforms_data`, if nothing was set since
    held: Option<Held>,
}

impl PipelineExt {
    /// Which uniform has this name; mostly the one that came next before.
    fn named(&mut self, name: &str) -> Option<usize> {
        let guess = self.after[self.last];
        let k = if self.uniforms[guess].name == name {
            guess
        } else {
            let k = self.uniforms.iter().position(|u| u.name == name)?;
            self.after[self.last] = k;
            k
        };
        self.last = k;
        Some(k)
    }

    fn set_uniform<T>(&mut self, name: &str, uniform: T) {
        let Some(k) = self.named(name) else {
            warn!("Trying to set non-existing uniform: {}", name);
            return;
        };
        let uniform_meta = &self.uniforms[k];
        let uniform_format = uniform_meta.uniform_type;
        let uniform_byte_size = uniform_format.size();
        let uniform_byte_offset = uniform_meta.byte_offset;

        if size_of::<T>() != uniform_byte_size {
            warn!(
                "Trying to set uniform {} sized {} bytes value of {} bytes",
                name,
                uniform_byte_size,
                size_of::<T>()
            );
            return;
        }
        if uniform_byte_size != uniform_meta.byte_size {
            warn!("set_uniform do not support uniform arrays");
            return;
        }
        // (plain numbers, as many bytes as the value has)
        let data = unsafe { std::slice::from_raw_parts(&uniform as *const T as *const u8, size_of::<T>()) };
        self.put(uniform_byte_offset, data);
    }

    fn put(&mut self, at: usize, data: &[u8]) {
        let old = &mut self.uniforms_data[at..at + data.len()];
        if old != data {
            old.copy_from_slice(data);
            self.held = None;
        }
    }

    fn set_uniform_array<T: ToBytes>(&mut self, name: &str, uniform: &[T]) {
        let Some(k) = self.named(name) else {
            warn!("Trying to set non-existing uniform: {}", name);
            return;
        };
        let uniform_meta = &self.uniforms[k];
        let uniform_byte_size = uniform_meta.byte_size;
        let uniform_byte_offset = uniform_meta.byte_offset;

        let data = uniform.to_bytes();
        if data.len() != uniform_byte_size {
            warn!(
                "Trying to set uniform {} sized {} bytes value of {} bytes",
                name,
                uniform_byte_size,
                size_of::<T>()
            );
            return;
        }
        self.put(uniform_byte_offset, data);
    }
}

struct PipelinesStorage {
    // (a deleted one leaves a gap for the next)
    pipelines: Vec<Option<PipelineExt>>,
}

impl PipelinesStorage {
    const TRIANGLES_PIPELINE: GlPipeline = GlPipeline(0);
    const LINES_PIPELINE: GlPipeline = GlPipeline(1);
    const TRIANGLES_DEPTH_PIPELINE: GlPipeline = GlPipeline(2);
    const LINES_DEPTH_PIPELINE: GlPipeline = GlPipeline(3);

    fn new(ctx: &mut dyn RenderingBackend) -> PipelinesStorage {
        let shader = ctx
            .new_shader(
                match ctx.info().backend {
                    Backend::OpenGl => ShaderSource::Glsl {
                        vertex: shader::VERTEX,
                        fragment: shader::FRAGMENT,
                    },
                    Backend::Metal => ShaderSource::Msl {
                        program: shader::METAL,
                    },
                },
                shader::meta(),
            )
            .unwrap_or_else(|e| panic!("Failed to load shader: {e}"));

        let params = PipelineParams {
            color_blend: Some(BlendState::new(
                Equation::Add,
                BlendFactor::Value(BlendValue::SourceAlpha),
                BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
            )),
            ..Default::default()
        };

        let mut storage = PipelinesStorage {
            pipelines: Vec::new(),
        };

        let triangles_pipeline = storage.make_pipeline(
            ctx,
            shader,
            PipelineParams {
                primitive_type: PrimitiveType::Triangles,
                ..params
            },
            false,
            vec![],
            vec![],
            false,
        );
        assert_eq!(triangles_pipeline, Self::TRIANGLES_PIPELINE);

        let lines_pipeline = storage.make_pipeline(
            ctx,
            shader,
            PipelineParams {
                primitive_type: PrimitiveType::Lines,
                ..params
            },
            false,
            vec![],
            vec![],
            false,
        );
        assert_eq!(lines_pipeline, Self::LINES_PIPELINE);

        let triangles_depth_pipeline = storage.make_pipeline(
            ctx,
            shader,
            PipelineParams {
                depth_write: true,
                depth_test: Comparison::LessOrEqual,
                primitive_type: PrimitiveType::Triangles,
                ..params
            },
            false,
            vec![],
            vec![],
            false,
        );
        assert_eq!(triangles_depth_pipeline, Self::TRIANGLES_DEPTH_PIPELINE);

        let lines_depth_pipeline = storage.make_pipeline(
            ctx,
            shader,
            PipelineParams {
                depth_write: true,
                depth_test: Comparison::LessOrEqual,
                primitive_type: PrimitiveType::Lines,
                ..params
            },
            false,
            vec![],
            vec![],
            false,
        );
        assert_eq!(lines_depth_pipeline, Self::LINES_DEPTH_PIPELINE);

        storage
    }

    fn make_pipeline(
        &mut self,
        ctx: &mut dyn RenderingBackend,
        shader: ShaderId,
        params: PipelineParams,
        wants_screen_texture: bool,
        mut uniforms: Vec<UniformDesc>,
        textures: Vec<String>,
        small_vertices: bool,
    ) -> GlPipeline {
        let pipeline = ctx.new_pipeline(
            &[BufferLayout::default()],
            &[
                VertexAttribute::new("position", VertexFormat::Float3),
                VertexAttribute::new("texcoord", VertexFormat::Float2),
                VertexAttribute::new("color0", VertexFormat::Byte4),
                VertexAttribute::new("normal", if small_vertices { VertexFormat::Byte4 } else { VertexFormat::Float4 }),
            ],
            shader,
            params,
        );

        let id = self.pipelines.iter().position(|p| p.is_none()).unwrap_or_else(|| {
            self.pipelines.push(None);
            self.pipelines.len() - 1
        });

        let mut max_offset = 0;

        for (name, kind) in shader::uniforms().into_iter().rev() {
            uniforms.insert(0, UniformDesc::new(name, kind));
        }

        let uniforms: Vec<Uniform> = uniforms
            .iter()
            .scan(0, |offset, uniform| {
                let byte_size = uniform.uniform_type.size() * uniform.array_count;
                let uniform = Uniform {
                    name: uniform.name.clone(),
                    uniform_type: uniform.uniform_type,
                    byte_size,
                    byte_offset: *offset,
                };
                *offset += byte_size;
                max_offset = *offset;

                Some(uniform)
            })
            .collect();

        self.pipelines[id] = Some(PipelineExt {
            pipeline,
            wants_screen_texture,
            last: 0,
            after: vec![0; uniforms.len()],
            held: None,
            uniforms,
            uniforms_data: vec![0; max_offset],
            textures_data: vec![None; textures.len()],
            textures,
        });

        GlPipeline(id)
    }

    const fn get(&self, draw_mode: DrawMode, depth_enabled: bool) -> GlPipeline {
        match (draw_mode, depth_enabled) {
            (DrawMode::Triangles, false) => Self::TRIANGLES_PIPELINE,
            (DrawMode::Triangles, true) => Self::TRIANGLES_DEPTH_PIPELINE,
            (DrawMode::Lines, false) => Self::LINES_PIPELINE,
            (DrawMode::Lines, true) => Self::LINES_DEPTH_PIPELINE,
        }
    }

    fn get_quad_pipeline_mut(&mut self, pip: GlPipeline) -> &mut PipelineExt {
        self.pipelines[pip.0].as_mut().unwrap()
    }

    fn delete_pipeline(&mut self, pip: GlPipeline) {
        self.pipelines[pip.0] = None;
    }
}

/// Batches on loan to the render thread. Their memory is reused as soon as
/// the upload is done. Small batches travel in small vectors, so that not
/// every vector grows to the size of the largest batch there ever was.
struct StreamPool<T> {
    /// and how many batches ago it was last needed
    lent: Vec<(std::sync::Arc<Vec<T>>, u32)>,
    /// for so many batches the vector being filled has been far too large
    roomy: u32,
}

/// After so many batches (a few seconds) unused memory is given back.
const STREAM_IDLE: u32 = 2000;

impl<T: Copy> StreamPool<T> {
    const fn new() -> Self {
        StreamPool { lent: Vec::new(), roomy: 0 }
    }

    fn too_large(room: usize, len: usize) -> bool {
        room > len * 4 + 4096
    }

    /// Hand out the contents of `batch` and leave an empty vector behind.
    fn share(&mut self, batch: &mut Vec<T>) -> std::sync::Arc<Vec<T>> {
        use std::sync::Arc;
        self.lent.retain_mut(|(a, idle)| {
            *idle += 1;
            *idle < STREAM_IDLE || Arc::get_mut(a).is_none()
        });
        let len = batch.len();
        let small = Self::too_large(batch.capacity(), len);
        // the tightest that holds a small one, the widest to go on with else
        let free = self.lent.iter_mut().enumerate()
            .filter_map(|(i, (a, _))| Arc::get_mut(a).map(|v| (i, v.capacity())))
            .filter(|&(_, room)| !small || room >= len && !Self::too_large(room, len))
            .min_by_key(|&(_, room)| if small { room } else { usize::MAX - room });
        let mut shared = free.map_or_else(Default::default, |(i, _)| self.lent.swap_remove(i).0);
        let data = Arc::get_mut(&mut shared).unwrap();
        data.clear();
        if small {
            data.reserve(len.next_power_of_two());
            data.extend_from_slice(batch);
            batch.clear();
            self.roomy += 1;
            if self.roomy >= STREAM_IDLE {
                *batch = Vec::new();
                self.roomy = 0;
            }
        } else {
            std::mem::swap(data, batch);
            self.roomy = 0;
        }
        self.lent.push((shared.clone(), 0));
        shared
    }
}

#[cfg(test)]
mod stream_pool_tests {
    use super::*;

    /// Frames of one large batch and many small ones, two frames under way.
    #[test]
    fn only_large_batches_take_large_vectors_and_they_are_given_back() {
        let (mut pool, mut batch) = (StreamPool::<u32>::new(), Vec::new());
        let mut on_the_way = std::collections::VecDeque::new();
        let mut frames = |n: usize, large: usize| {
            for k in 0..n {
                for i in 0..13 {
                    let len = if i == k % 13 { large } else { 60 + i * 40 };
                    batch.extend((0..len as u32).map(|x| x ^ i as u32));
                    let a = pool.share(&mut batch);
                    assert!(batch.is_empty() && a.len() == len && a.iter().enumerate().all(|(x, v)| *v == x as u32 ^ i as u32));
                    on_the_way.push_back(a);
                    if on_the_way.len() > 26 {
                        on_the_way.pop_front();
                    }
                }
            }
            batch.capacity() + pool.lent.iter().map(|l| l.0.capacity()).sum::<usize>()
        };
        let held = frames(400, 100_000);
        assert!(held < 100_000 * 2 * 5, "{held}");
        let held = frames(400, 500);
        assert!(held < 100_000, "{held}");
    }
}

pub struct QuadGl {
    pipelines: PipelinesStorage,
    /// by their source and what they read
    programs: std::collections::HashMap<String, miniquad::ShaderId>,

    draw_calls: Vec<DrawCall>,
    bindings: Option<Bindings>,
    stream_vertices: usize,
    stream_indices: usize,
    retained_ranges: Vec<(i32, i32)>,
    /// what the materials of the queued draws were set to
    uniforms: Vec<u8>,
    /// so many flushes so far
    flush: u64,
    draw_calls_count: usize,
    state: GlState,
    start_time: f64,

    pub(crate) white_texture: miniquad::TextureId,
    max_vertices: usize,
    max_indices: usize,

    batch_vertex_buffer: Vec<Vertex>,
    batch_index_buffer: Vec<u32>,
    vertex_pool: StreamPool<Vertex>,
    index_pool: StreamPool<u32>,
}

impl QuadGl {
    pub fn new(
        ctx: &mut dyn miniquad::RenderingBackend,
        max_vertices: usize,
        max_indices: usize,
    ) -> QuadGl {
        let white_texture = ctx.new_texture_from_rgba8(1, 1, &[255, 255, 255, 255]);

        QuadGl {
            programs: Default::default(),
            pipelines: PipelinesStorage::new(ctx),
            state: GlState {
                clip: None,
                viewport: None,
                texture: None,
                model_stack: vec![glam::Mat4::IDENTITY],
                draw_mode: DrawMode::Triangles,
                pipeline: None,
                break_batching: false,
                depth_test_enable: false,
                snapshotter: MagicSnapshotter::new(ctx),
                render_pass: None,
                capture: false,
            },
            draw_calls: Vec::with_capacity(200),
            bindings: None,
            stream_vertices: 0,
            stream_indices: 0,
            retained_ranges: Vec::new(),
            uniforms: Vec::new(),
            flush: 0,
            draw_calls_count: 0,
            start_time: miniquad::date::now(),

            white_texture,
            batch_vertex_buffer: Vec::new(),
            batch_index_buffer: Vec::new(),
            vertex_pool: StreamPool::new(),
            index_pool: StreamPool::new(),
            max_vertices,
            max_indices,
        }
    }

    pub fn make_pipeline(
        &mut self,
        ctx: &mut dyn miniquad::RenderingBackend,
        shader: miniquad::ShaderSource,
        params: PipelineParams,
        uniforms: Vec<UniformDesc>,
        textures: Vec<String>,
        small_vertices: bool,
    ) -> Result<GlPipeline, Error> {
        let mut shader_meta: ShaderMeta = shader::meta();

        for uniform in &uniforms {
            shader_meta.uniforms.uniforms.push(uniform.clone());
        }

        for texture in &textures {
            if texture == "Texture" {
                panic!(
                    "you can't use name `Texture` for your texture. This name is reserved for the texture that will be drawn with that material"
                );
            }
            if texture == "_ScreenTexture" {
                panic!(
                    "you can't use name `_ScreenTexture` for your texture in shaders. This name is reserved for screen texture"
                );
            }
            shader_meta.images.push(texture.clone());
        }

        let (vertex, source) = match shader {
            ShaderSource::Glsl { vertex, fragment } => (vertex, fragment),
            ShaderSource::Msl { program } => ("", program),
        };
        let wants_screen_texture = source.contains("_ScreenTexture");
        // the same program is compiled once, however many materials use it
        // (nothing here ever deletes one)
        let mut key = format!("{vertex}\0{source}\0{textures:?}");
        for u in &uniforms {
            key += &format!("\0{} {:?} {}", u.name, u.uniform_type, u.array_count);
        }
        let shader = match self.programs.get(&key) {
            Some(s) => *s,
            None => {
                let s = ctx.new_shader(shader, shader_meta)?;
                self.programs.insert(key, s);
                s
            }
        };
        Ok(self.pipelines.make_pipeline(
            ctx,
            shader,
            params,
            wants_screen_texture,
            uniforms,
            textures,
            small_vertices,
        ))
    }

    pub(crate) fn clear(&mut self, ctx: &mut dyn miniquad::RenderingBackend, color: Color) {
        let clear = PassAction::clear_color(color.r, color.g, color.b, color.a);

        if let Some(current_pass) = self.state.render_pass {
            ctx.begin_pass(Some(current_pass), clear);
        } else {
            ctx.begin_default_pass(clear);
        }
        ctx.end_render_pass();

        self.clear_draw_calls();
    }

    /// Reset only draw calls state
    pub fn clear_draw_calls(&mut self) {
        self.draw_calls_count = 0;
    }

    /// Reset internal state to known default
    pub fn reset(&mut self) {
        self.state.clip = None;
        self.state.texture = None;
        self.state.model_stack = vec![glam::Mat4::IDENTITY];

        self.draw_calls_count = 0;
    }

    /// Upload everything batched since the last flush into one vertex and one
    /// index buffer (32-bit indices, so batches do not need a base vertex).
    fn upload_stream(&mut self, ctx: &mut dyn miniquad::RenderingBackend) {
        let (nv, ni) = (self.batch_vertex_buffer.len(), self.batch_index_buffer.len());
        let grow = self.bindings.is_none() || nv > self.stream_vertices || ni > self.stream_indices;
        if grow {
            if let Some(old) = self.bindings.take() {
                ctx.delete_buffer(old.vertex_buffers[0]);
                ctx.delete_buffer(old.index_buffer);
            }
            self.stream_vertices = self.stream_vertices.max(nv.next_power_of_two()).max(1024);
            self.stream_indices = self.stream_indices.max(ni.next_power_of_two()).max(4096);
            self.bindings = Some(Bindings {
                vertex_buffers: vec![ctx.new_buffer(
                    BufferType::VertexBuffer,
                    BufferUsage::Stream,
                    BufferSource::empty::<Vertex>(self.stream_vertices),
                )],
                index_buffer: ctx.new_buffer(
                    BufferType::IndexBuffer,
                    BufferUsage::Stream,
                    BufferSource::empty::<u32>(self.stream_indices),
                ),
                images: vec![self.white_texture, self.white_texture],
            });
        }
        let bindings = self.bindings.as_ref().unwrap();
        if nv > 0 {
            let data = self.vertex_pool.share(&mut self.batch_vertex_buffer);
            ctx.buffer_stream_shared(bindings.vertex_buffers[0], data);
        }
        if ni > 0 {
            let data = self.index_pool.share(&mut self.batch_index_buffer);
            ctx.buffer_stream_shared(bindings.index_buffer, data);
        }
    }

    pub fn draw(&mut self, ctx: &mut dyn miniquad::RenderingBackend, projection: glam::Mat4) {
        let white_texture = self.white_texture;

        if self.draw_calls_count > 0 {
            self.upload_stream(ctx);
        }

        let (screen_width, screen_height) = miniquad::window::screen_size();
        let time = (miniquad::date::now() - self.start_time) as f32;
        let time = glam::vec4(time, time.sin(), time.cos(), 0.);

        // consecutive draw calls share one render pass: rebinding the
        // framebuffer per draw call is one of the slowest things a driver does
        let mut open_pass: Option<Option<RenderPass>> = None;
        let (mut width, mut height) = (0, 0);
        // what the GL state currently holds; nothing is said twice
        let mut applied: Option<GlPipeline> = None;
        let mut applied_uniforms: Option<(Option<Held>, glam::Mat4)> = None;
        let mut applied_buffers: Option<(BufferId, BufferId)> = None;
        let mut applied_images: Vec<miniquad::TextureId> = Vec::new();
        let mut applied_viewport = None;
        let mut applied_clip = None;

        for dc in self.draw_calls[0..self.draw_calls_count].iter_mut() {
            let pipeline = self.pipelines.get_quad_pipeline_mut(dc.pipeline);

            if pipeline.wants_screen_texture {
                if open_pass.take().is_some() {
                    ctx.end_render_pass();
                }
                self.state.snapshotter.snapshot(ctx, dc.render_pass);
                applied = None;
            }

            if open_pass != Some(dc.render_pass) {
                if open_pass.is_some() {
                    ctx.end_render_pass();
                }
                if let Some(render_pass) = dc.render_pass {
                    ctx.begin_pass(Some(render_pass), PassAction::Nothing);
                    let render_texture = ctx.render_pass_texture(render_pass);
                    (width, height) = ctx.texture_size(render_texture);
                } else {
                    ctx.begin_default_pass(PassAction::Nothing);
                    (width, height) = (screen_width as u32, screen_height as u32);
                }
                open_pass = Some(dc.render_pass);
                // the scissor test is switched on by apply_pipeline
                applied = None;
                (applied_viewport, applied_clip) = (None, None);
            }

            let bindings = self.bindings.as_mut().unwrap();
            bindings.images[0] = dc.texture.unwrap_or(white_texture);
            bindings.images[1] = self
                .state
                .snapshotter
                .screen_texture
                .unwrap_or(white_texture);
            bindings.images.truncate(2);
            bindings.images.extend(pipeline.textures_data.iter().map(|t| t.unwrap_or(white_texture)));

            let same_pipeline = applied == Some(dc.pipeline);
            if !same_pipeline {
                ctx.apply_pipeline(&pipeline.pipeline);
                applied = Some(dc.pipeline);
            }
            let viewport = dc.viewport.unwrap_or((0, 0, width as i32, height as i32));
            if applied_viewport != Some(viewport) {
                let (x, y, w, h) = viewport;
                ctx.apply_viewport(x, y, w, h);
                applied_viewport = Some(viewport);
            }
            let clip = dc.clip.map_or((0, 0, width as i32, height as i32), |(x, y, w, h)| (x, height as i32 - (y + h), w, h));
            if applied_clip != Some(clip) {
                let (x, y, w, h) = clip;
                ctx.apply_scissor_rect(x, y, w, h);
                applied_clip = Some(clip);
            }
            let buffers = match dc.source {
                DrawSource::Retained(vb, ib) => (vb, ib),
                DrawSource::RetainedVertices(vb) => (vb, bindings.index_buffer),
                _ => (bindings.vertex_buffers[0], bindings.index_buffer),
            };
            if !same_pipeline || applied_buffers != Some(buffers) || applied_images != bindings.images {
                ctx.apply_bindings_from_slice(&[buffers.0], buffers.1, &bindings.images);
                applied_buffers = Some(buffers);
                applied_images.clone_from(&bindings.images);
            }

            if let Some(held) = dc.uniforms.filter(|_| pipeline.held != dc.uniforms) {
                let n = pipeline.uniforms_data.len();
                pipeline.uniforms_data.copy_from_slice(&self.uniforms[held.at..held.at + n]);
                pipeline.held = dc.uniforms;
            }
            if !same_pipeline || applied_uniforms != Some((dc.uniforms, dc.model)) {
                // the first three of every material (see `shader::uniforms`)
                let data = &mut pipeline.uniforms_data;
                data[..64].copy_from_slice(projection.as_ref().map(f32::to_ne_bytes).as_flattened());
                data[64..128].copy_from_slice(dc.model.as_ref().map(f32::to_ne_bytes).as_flattened());
                data[128..144].copy_from_slice(time.to_array().map(f32::to_ne_bytes).as_flattened());
                ctx.apply_uniforms_from_bytes(data.as_ptr(), data.len());
                applied_uniforms = Some((dc.uniforms, dc.model));
            }
            if let DrawSource::Retained(..) = dc.source {
                ctx.draw_ranges(&self.retained_ranges[dc.indices_start..dc.indices_start + dc.indices_count]);
            } else {
                ctx.draw(dc.indices_start as i32, dc.indices_count as i32, 1);
            }

            if dc.capture && dc.source == DrawSource::Stream {
                ctx.end_render_pass();
                open_pass = None;
                applied = None;
                telemetry::track_drawcall(
                    &pipeline.pipeline,
                    bindings,
                    dc.indices_start,
                    dc.indices_count,
                );
            }

            dc.source = DrawSource::Stream;
            dc.vertices_count = 0;
            dc.indices_count = 0;
            dc.vertices_start = 0;
            dc.indices_start = 0;
        }
        if open_pass.is_some() {
            ctx.end_render_pass();
        }

        self.draw_calls_count = 0;
        self.batch_index_buffer.clear();
        self.batch_vertex_buffer.clear();
        self.retained_ranges.clear();
        self.uniforms.clear();
        self.flush += 1;
        // nothing queued can reference a dropped mesh any more
        for buffer in crate::models::take_dropped_buffers() {
            ctx.delete_buffer(buffer);
        }
    }

    pub(crate) fn capture(&mut self, capture: bool) {
        self.state.capture = capture;
    }

    pub fn get_projection_matrix(&self) -> glam::Mat4 {
        // get_projection_matrix is a way plugins used to get macroquad's current projection
        // back in the days when projection was a part of static batcher
        // now it is not, so here we go with this hack

        crate::get_context().projection_matrix()
    }

    pub const fn get_active_render_pass(&self) -> Option<RenderPass> {
        self.state.render_pass
    }

    pub const fn is_depth_test_enabled(&self) -> bool {
        self.state.depth_test_enable
    }

    pub fn render_pass(&mut self, render_pass: Option<RenderPass>) {
        self.state.render_pass = render_pass;
    }

    pub fn depth_test(&mut self, enable: bool) {
        self.state.depth_test_enable = enable;
    }

    pub fn texture(&mut self, texture: Option<&Texture2D>) {
        let ctx = crate::get_context();
        self.state.texture = texture.map(|t| ctx.raw_miniquad_id(&t.texture));
    }

    pub fn scissor(&mut self, clip: Option<(i32, i32, i32, i32)>) {
        self.state.clip = clip;
    }

    pub fn viewport(&mut self, viewport: Option<(i32, i32, i32, i32)>) {
        self.state.viewport = viewport;
    }

    pub fn get_viewport(&self) -> (i32, i32, i32, i32) {
        self.state.viewport.unwrap_or((
            0,
            0,
            crate::window::screen_width() as _,
            crate::window::screen_height() as _,
        ))
    }

    pub fn push_model_matrix(&mut self, matrix: glam::Mat4) {
        self.state.model_stack.push(self.state.model() * matrix);
    }

    pub fn pop_model_matrix(&mut self) {
        if self.state.model_stack.len() > 1 {
            self.state.model_stack.pop();
        }
    }

    pub fn pipeline(&mut self, pipeline: Option<GlPipeline>) {
        if self.state.pipeline == pipeline {
            return;
        }

        self.state.break_batching = true;
        self.state.pipeline = pipeline;
    }

    pub fn draw_mode(&mut self, mode: DrawMode) {
        self.state.draw_mode = mode;
    }

    pub fn geometry(&mut self, vertices: &[Vertex], indices: &[u16]) {
        if vertices.len() >= self.max_vertices || indices.len() >= self.max_indices {
            warn!("geometry() exceeded max drawcall size, clamping");
        }

        let vertices = &vertices[0..self.max_vertices.min(vertices.len())];
        let indices = &indices[0..self.max_indices.min(indices.len())];

        self.room_for(vertices.len(), indices.len());
        let dc = &mut self.draw_calls[self.draw_calls_count - 1];

        self.batch_vertex_buffer.extend_from_slice(vertices);
        let base = (dc.vertices_start + dc.vertices_count) as u32;
        self.batch_index_buffer
            .extend(indices.iter().map(|x| *x as u32 + base));

        dc.vertices_count += vertices.len();
        dc.indices_count += indices.len();

        dc.texture = self.state.texture;
    }

    /// `geometry` without a copy in between: `each` puts so many vertices and
    /// indices at the end of the two lists, the indices already counted from
    /// the number it is told.
    pub(crate) fn fill(&mut self, vertices: usize, indices: usize, each: impl FnOnce(&mut Vec<Vertex>, &mut Vec<u32>, u32)) {
        debug_assert!(vertices < self.max_vertices && indices < self.max_indices);
        self.room_for(vertices, indices);
        let dc = &mut self.draw_calls[self.draw_calls_count - 1];
        let (nv, ni) = (self.batch_vertex_buffer.len(), self.batch_index_buffer.len());
        self.batch_vertex_buffer.reserve(vertices);
        self.batch_index_buffer.reserve(indices);
        let base = (dc.vertices_start + dc.vertices_count) as u32;
        each(&mut self.batch_vertex_buffer, &mut self.batch_index_buffer, base);
        debug_assert!(self.batch_vertex_buffer.len() == nv + vertices && self.batch_index_buffer.len() == ni + indices);
        dc.vertices_count += vertices;
        dc.indices_count += indices;
    }

    /// The last draw call is one that can take so much more.
    fn room_for(&mut self, vertices: usize, indices: usize) {
        let pip = self.current_pipeline();

        let previous_dc_ix = if self.draw_calls_count == 0 {
            None
        } else {
            Some(self.draw_calls_count - 1)
        };
        let previous_dc = previous_dc_ix.and_then(|ix| self.draw_calls.get(ix));

        if previous_dc.map_or(true, |draw_call| {
            draw_call.source != DrawSource::Stream
                || draw_call.texture != self.state.texture
                || draw_call.clip != self.state.clip
                || draw_call.viewport != self.state.viewport
                || draw_call.model != self.state.model()
                || draw_call.pipeline != pip
                || draw_call.render_pass != self.state.render_pass
                || draw_call.draw_mode != self.state.draw_mode
                || draw_call.vertices_count >= self.max_vertices - vertices
                || draw_call.indices_count >= self.max_indices - indices
                || draw_call.capture != self.state.capture
                || self.state.break_batching
        }) {
            self.push_draw_call(DrawSource::Stream);
        };
    }

    fn current_pipeline(&self) -> GlPipeline {
        self.state.pipeline.unwrap_or(
            self.pipelines
                .get(self.state.draw_mode, self.state.depth_test_enable),
        )
    }

    /// Start a new draw call that captures the current state.
    fn push_draw_call(&mut self, source: DrawSource) -> &mut DrawCall {
        let pip = self.current_pipeline();
        let (flush, all) = (self.flush, &mut self.uniforms);
        let uniforms = self.state.pipeline.map(|pipeline| {
            let p = self.pipelines.get_quad_pipeline_mut(pipeline);
            // (often the same as for the draw before)
            let held = p.held.filter(|h| h.flush == flush).unwrap_or_else(|| {
                let at = all.len();
                all.extend_from_slice(&p.uniforms_data);
                Held { flush, at }
            });
            p.held = Some(held);
            held
        });
        let mut dc = DrawCall::new(
            self.state.texture,
            self.state.model(),
            self.state.draw_mode,
            pip,
            uniforms,
            self.state.render_pass,
        );
        dc.source = source;
        dc.clip = self.state.clip;
        dc.viewport = self.state.viewport;
        dc.capture = self.state.capture;
        dc.indices_start = self.batch_index_buffer.len();
        dc.vertices_start = self.batch_vertex_buffer.len();

        self.draw_calls.truncate(self.draw_calls_count);
        self.draw_calls.push(dc);
        self.draw_calls_count += 1;
        self.state.break_batching = false;
        self.draw_calls.last_mut().unwrap()
    }

    /// Queue index ranges `(first index, count)` of buffers that already live
    /// on the GPU, in order with everything drawn through `geometry()`.
    pub(crate) fn retained_geometry(
        &mut self,
        vertex_buffer: BufferId,
        index_buffer: BufferId,
        ranges: impl Iterator<Item = (i32, i32)>,
    ) {
        let start = self.retained_ranges.len();
        self.retained_ranges.extend(ranges);
        let count = self.retained_ranges.len() - start;
        if count == 0 {
            return;
        }
        let dc = self.push_draw_call(DrawSource::Retained(vertex_buffer, index_buffer));
        dc.indices_start = start;
        dc.indices_count = count;
    }

    /// Queue a draw of retained vertices with indices picked this frame.
    pub(crate) fn retained_vertices(&mut self, vertex_buffer: BufferId, indices: &[u32]) {
        if indices.is_empty() {
            return;
        }
        self.push_draw_call(DrawSource::RetainedVertices(vertex_buffer))
            .indices_count = indices.len();
        self.batch_index_buffer.extend_from_slice(indices);
    }

    pub fn delete_pipeline(&mut self, pipeline: GlPipeline) {
        self.pipelines.delete_pipeline(pipeline);
    }

    pub fn set_uniform<T>(&mut self, pipeline: GlPipeline, name: &str, uniform: T) {
        self.state.break_batching = true;

        self.pipelines
            .get_quad_pipeline_mut(pipeline)
            .set_uniform(name, uniform);
    }
    pub fn set_uniform_array<T: ToBytes>(
        &mut self,
        pipeline: GlPipeline,
        name: &str,
        uniform: &[T],
    ) {
        self.state.break_batching = true;

        self.pipelines
            .get_quad_pipeline_mut(pipeline)
            .set_uniform_array(name, uniform);
    }

    pub fn set_texture(&mut self, pipeline: GlPipeline, name: &str, texture: Texture2D) {
        let pipeline = self.pipelines.get_quad_pipeline_mut(pipeline);
        let k = pipeline
            .textures
            .iter()
            .position(|x| *x == name)
            .unwrap_or_else(|| {
                panic!(
                    "can't find texture with name '{}', there is only this names: {:?}",
                    name, pipeline.textures
                )
            });
        pipeline.textures_data[k] = Some(texture.raw_miniquad_id());
    }

    pub(crate) fn update_drawcall_capacity(
        &mut self,
        _ctx: &mut dyn miniquad::RenderingBackend,
        max_vertices: usize,
        max_indices: usize,
    ) {
        self.max_vertices = max_vertices;
        self.max_indices = max_indices;
        self.draw_calls_count = 0;
        self.batch_index_buffer.clear();
        self.batch_vertex_buffer.clear();
        self.retained_ranges.clear();
    }
}

mod shader {
    use miniquad::{ShaderMeta, UniformBlockLayout, UniformDesc, UniformType};

    pub const VERTEX: &str = r#"#version 100
    attribute vec3 position;
    attribute vec2 texcoord;
    attribute vec4 color0;
    attribute vec4 normal;

    varying lowp vec2 uv;
    varying lowp vec4 color;

    uniform mat4 Model;
    uniform mat4 Projection;

    void main() {
        gl_Position = Projection * Model * vec4(position, 1);
        color = color0 / 255.0;
        uv = texcoord;
    }"#;

    pub const FRAGMENT: &str = r#"#version 100
    varying lowp vec4 color;
    varying lowp vec2 uv;

    uniform sampler2D Texture;

    void main() {
        gl_FragColor = color * texture2D(Texture, uv) ;
    }"#;

    pub const METAL: &str = r#"
#include <metal_stdlib>
    using namespace metal;

    struct Uniforms
    {
        float4x4 Model;
        float4x4 Projection;
    };

    struct Vertex
    {
        float3 position    [[attribute(0)]];
        float2 texcoord    [[attribute(1)]];
        float4 color0      [[attribute(2)]];
    };

    struct RasterizerData
    {
        float4 position [[position]];
        float4 color [[user(locn0)]];
        float2 uv [[user(locn1)]];
    };

    vertex RasterizerData vertexShader(Vertex v [[stage_in]], constant Uniforms& uniforms [[buffer(0)]])
    {
        RasterizerData out;

        out.position = uniforms.Model * uniforms.Projection * float4(v.position, 1);
        out.color = v.color0 / 255.0;
        out.uv = v.texcoord;

        return out;
    }

    fragment float4 fragmentShader(RasterizerData in [[stage_in]], texture2d<float> tex [[texture(0)]], sampler texSmplr [[sampler(0)]])
    {
        return in.color * tex.sample(texSmplr, in.uv);
    }
    "#;
    pub fn uniforms() -> Vec<(&'static str, UniformType)> {
        vec![
            ("Projection", UniformType::Mat4),
            ("Model", UniformType::Mat4),
            ("_Time", UniformType::Float4),
        ]
    }

    pub fn meta() -> ShaderMeta {
        ShaderMeta {
            images: vec!["Texture".to_string(), "_ScreenTexture".to_string()],
            uniforms: UniformBlockLayout {
                uniforms: uniforms()
                    .into_iter()
                    .map(|(name, kind)| UniformDesc::new(name, kind))
                    .collect(),
            },
        }
    }
}
