//! Render thread: a `RenderingBackend` that records commands on the game
//! thread and plays them back on a second thread owning the GL context.
//!
//! The game thread runs the simulation and builds the frame; the render thread
//! does every GL call and the buffer swap. Commands run in exactly the order
//! they were recorded, so the picture is the one a single thread would draw.
//! At most one finished frame waits behind the one being drawn.

use super::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

/// The window system's half of the context, handed over by the main loop.
pub(crate) struct Surface {
    /// bind (true) or release (false) the context on the calling thread
    pub make_current: Box<dyn Fn(bool)>,
    pub swap: Box<dyn Fn()>,
}
// Only ever used by one thread at a time: the main loop releases the context
// before it hands the surface over, and joins the render thread at exit.
unsafe impl Send for Surface {}

enum Cmd {
    Pipeline(Pipeline),
    /// ranges into `Batch::buffers` and `Batch::textures`
    Bindings { vertex: (u32, u32), index: BufferId, textures: (u32, u32) },
    Uniforms { at: usize, size: usize },
    Stream { buffer: BufferId, at: usize, size: usize, element_size: usize },
    StreamShared(BufferId, Arc<dyn StreamData>),
    Viewport(i32, i32, i32, i32),
    Scissor(i32, i32, i32, i32),
    Clear(Option<(f32, f32, f32, f32)>, Option<f32>, Option<i32>),
    /// carries the window size the game thread saw
    BeginPass(Option<RenderPass>, PassAction, (f32, f32)),
    EndPass,
    Commit,
    Draw(i32, i32, i32),
    /// ranges into `Batch::ranges`
    DrawRanges(u32, u32),
    Call(GlCall),
}

/// Recorded commands plus the data they point into.
#[derive(Default)]
struct Batch {
    cmds: Vec<Cmd>,
    /// uniform and vertex bytes; u64 so every offset is aligned for f32
    data: Vec<u64>,
    buffers: Vec<BufferId>,
    textures: Vec<TextureId>,
    ranges: Vec<(i32, i32)>,
}

impl Batch {
    /// Copy `size` bytes in, returning their offset in words.
    ///
    /// # Safety
    /// `ptr` must be valid for reading `size` bytes.
    unsafe fn store(&mut self, ptr: *const u8, size: usize) -> usize {
        let at = self.data.len();
        let words = size.div_ceil(8);
        self.data.reserve(words);
        if size > 0 {
            let dst = self.data.as_mut_ptr().add(at);
            *dst.add(words - 1) = 0;
            std::ptr::copy_nonoverlapping(ptr, dst as *mut u8, size);
            self.data.set_len(at + words);
        }
        at
    }

    fn play(&mut self, ctx: &mut GlContext) {
        for cmd in self.cmds.drain(..) {
            match cmd {
                Cmd::Pipeline(p) => ctx.apply_pipeline(&p),
                Cmd::Bindings { vertex, index, textures } => ctx.apply_bindings_from_slice(
                    &self.buffers[vertex.0 as usize..vertex.1 as usize],
                    index,
                    &self.textures[textures.0 as usize..textures.1 as usize],
                ),
                Cmd::Uniforms { at, size } => {
                    ctx.apply_uniforms_from_bytes(self.data[at..].as_ptr() as *const u8, size)
                }
                Cmd::Stream { buffer, at, size, element_size } => {
                    let ptr = self.data[at..].as_ptr() as *const u8;
                    ctx.buffer_stream(buffer, unsafe { BufferSource::pointer(ptr, size, element_size) })
                }
                Cmd::StreamShared(buffer, data) => ctx.buffer_stream(buffer, data.source()),
                Cmd::Viewport(x, y, w, h) => ctx.apply_viewport(x, y, w, h),
                Cmd::Scissor(x, y, w, h) => ctx.apply_scissor_rect(x, y, w, h),
                Cmd::Clear(color, depth, stencil) => ctx.clear(color, depth, stencil),
                Cmd::BeginPass(pass, action, screen) => {
                    ctx.screen_size = Some(screen);
                    ctx.begin_pass(pass, action)
                }
                Cmd::EndPass => ctx.end_render_pass(),
                Cmd::Commit => ctx.commit_frame(),
                Cmd::Draw(base, elements, instances) => ctx.draw(base, elements, instances),
                Cmd::DrawRanges(a, b) => ctx.draw_ranges(&self.ranges[a as usize..b as usize]),
                Cmd::Call(f) => f(ctx),
            }
        }
        self.data.clear();
        self.buffers.clear();
        self.textures.clear();
        self.ranges.clear();
    }
}

/// A borrowed closure lent to the render thread while the game thread waits.
struct SyncCall(*mut (dyn FnMut(&mut GlContext) + 'static));
unsafe impl Send for SyncCall {}

enum Msg {
    Batch(Batch),
    Sync(SyncCall, Sender<()>),
    Swap,
    Quit,
}

/// What the main loop keeps to end frames and shut down.
struct Handle {
    tx: Sender<Msg>,
    swapped: Receiver<()>,
    /// swaps sent and not yet reported done
    in_flight: usize,
    thread: JoinHandle<()>,
}

static SURFACE: Mutex<Option<Surface>> = Mutex::new(None);
static HANDLE: Mutex<Option<Handle>> = Mutex::new(None);

/// Called by the main loop, with the context released, before the game's
/// backend is created: that backend will then live on a render thread.
pub(crate) fn offer_surface(surface: Surface) {
    *SURFACE.lock().unwrap() = Some(surface);
}

const DEAD: &str = "the render thread stopped unexpectedly";

/// Queue the buffer swap, then wait until the frame before it is on screen.
pub(crate) fn swap() {
    let mut handle = HANDLE.lock().unwrap();
    let h = handle.as_mut().expect("no rendering backend was created");
    h.tx.send(Msg::Swap).expect(DEAD);
    h.in_flight += 1;
    while h.in_flight > 1 {
        h.swapped.recv().expect(DEAD);
        h.in_flight -= 1;
    }
}

/// Finish the queued work, release the context and end the render thread.
pub(crate) fn shutdown() {
    if let Some(h) = HANDLE.lock().unwrap().take() {
        let _ = h.tx.send(Msg::Quit);
        let _ = h.thread.join();
    }
}

fn render_loop(surface: Surface, rx: Receiver<Msg>, recycle: Sender<Batch>, swapped: Sender<()>, info: Sender<ContextInfo>) {
    (surface.make_current)(true);
    let mut ctx = GlContext::new();
    let _ = info.send(ctx.info());
    while let Ok(msg) = rx.recv() {
        match msg {
            Msg::Batch(mut batch) => {
                batch.play(&mut ctx);
                let _ = recycle.send(batch);
            }
            Msg::Sync(call, done) => {
                // the caller is blocked on `done`, so the closure is alive
                unsafe { (*call.0)(&mut ctx) };
                let _ = done.send(());
            }
            Msg::Swap => {
                (surface.swap)();
                let _ = swapped.send(());
            }
            Msg::Quit => break,
        }
    }
    (surface.make_current)(false);
}

/// The backend the game talks to. Resource ids are plain counters in
/// `GlContext`, so they are handed out here without waiting for the render
/// thread; the sizes games ask for are mirrored too.
pub(crate) struct ThreadedContext {
    tx: Sender<Msg>,
    recycled: Receiver<Batch>,
    batch: RefCell<Batch>,
    info: ContextInfo,
    textures: Vec<TextureParams>,
    passes: Vec<Vec<TextureId>>,
    pipelines: usize,
    buffers: usize,
    buffer_sizes: HashMap<usize, usize>,
}

/// Hand the work over once this many commands are recorded, so drawing starts
/// while the rest of the frame is still being built.
const BATCH_CMDS: usize = 256;

impl ThreadedContext {
    /// `None` when no surface is on offer: draw on the calling thread.
    pub fn new() -> Option<ThreadedContext> {
        let surface = SURFACE.lock().unwrap().take()?;
        let (tx, rx) = channel();
        let (recycle, recycled) = channel();
        let (swap_tx, swapped) = channel();
        let (info_tx, info_rx) = channel();
        let thread = std::thread::Builder::new()
            .name("render".into())
            .spawn(move || render_loop(surface, rx, recycle, swap_tx, info_tx))
            .expect("could not start the render thread");
        let info = info_rx.recv().expect(DEAD);
        *HANDLE.lock().unwrap() = Some(Handle { tx: tx.clone(), swapped, in_flight: 0, thread });
        Some(ThreadedContext {
            tx,
            recycled,
            batch: RefCell::default(),
            info,
            textures: Vec::new(),
            passes: Vec::new(),
            pipelines: 0,
            buffers: 0,
            buffer_sizes: HashMap::new(),
        })
    }

    fn push(&self, cmd: Cmd) {
        let full = {
            let mut batch = self.batch.borrow_mut();
            batch.cmds.push(cmd);
            batch.cmds.len() >= BATCH_CMDS
        };
        if full {
            self.flush();
        }
    }

    fn call(&self, f: impl FnOnce(&mut GlContext) + Send + 'static) {
        self.push(Cmd::Call(Box::new(f)));
    }

    fn flush(&self) {
        let mut batch = self.batch.borrow_mut();
        if !batch.cmds.is_empty() {
            let next = self.recycled.try_recv().unwrap_or_default();
            // after shutdown there is nothing left to draw on
            let _ = self.tx.send(Msg::Batch(std::mem::replace(&mut *batch, next)));
        }
    }

    /// Run `f` on the render thread after everything recorded so far, and wait.
    fn sync(&self, f: &mut dyn FnMut(&mut GlContext)) {
        self.flush();
        let (done, wait) = channel();
        // Lifetime erased: this function does not return (or unwind) before
        // the render thread has run the closure or dropped `done`.
        let f: *mut (dyn FnMut(&mut GlContext) + 'static) =
            unsafe { std::mem::transmute(f as *mut dyn FnMut(&mut GlContext)) };
        self.tx.send(Msg::Sync(SyncCall(f), done)).expect(DEAD);
        wait.recv().expect(DEAD);
    }
}

fn slice_arg(data: BufferSource) -> (*const u8, usize, usize) {
    match data {
        BufferSource::Slice(a) => (a.ptr as *const u8, a.size, a.element_size),
        _ => panic!("buffer updates expect BufferSource::slice"),
    }
}

impl RenderingBackend for ThreadedContext {
    fn info(&self) -> ContextInfo {
        self.info.clone()
    }
    fn run_gl(&mut self, f: GlCall) {
        self.push(Cmd::Call(Box::new(move |ctx| ctx.run_gl(f))));
    }
    fn finish_gl(&mut self) {
        self.sync(&mut |_| {});
    }
    fn new_shader(&mut self, shader: ShaderSource, meta: ShaderMeta) -> Result<ShaderId, ShaderError> {
        let (mut args, mut out) = (Some((shader, meta)), None);
        self.sync(&mut |ctx| {
            let (shader, meta) = args.take().unwrap();
            out = Some(ctx.new_shader(shader, meta));
        });
        out.unwrap()
    }
    fn new_texture(&mut self, access: TextureAccess, data: TextureSource, params: TextureParams) -> TextureId {
        let id = TextureId(TextureIdInner::Managed(self.textures.len()));
        self.textures.push(params);
        match data {
            TextureSource::Empty => self.call(move |ctx| {
                assert!(ctx.new_texture(access, TextureSource::Empty, params) == id);
            }),
            TextureSource::Bytes(bytes) => {
                let bytes = bytes.to_vec();
                self.call(move |ctx| {
                    assert!(ctx.new_texture(access, TextureSource::Bytes(&bytes), params) == id);
                })
            }
            TextureSource::Array(faces) => {
                self.sync(&mut |ctx| assert!(ctx.new_texture(access, TextureSource::Array(faces), params) == id))
            }
        }
        id
    }
    fn texture_params(&self, texture: TextureId) -> TextureParams {
        match texture.0 {
            TextureIdInner::Managed(i) => self.textures[i],
            TextureIdInner::Raw(_) => TextureParams::default(),
        }
    }
    unsafe fn texture_raw_id(&self, texture: TextureId) -> RawId {
        let mut out = None;
        self.sync(&mut |ctx| out = Some(unsafe { ctx.texture_raw_id(texture) }));
        out.unwrap()
    }
    fn texture_gl_name(&self, texture: TextureId) -> u32 {
        let mut out = 0;
        self.sync(&mut |ctx| out = ctx.texture_gl_name(texture));
        out
    }
    fn texture_set_min_filter(&mut self, texture: TextureId, filter: FilterMode, mipmap_filter: MipmapFilterMode) {
        self.call(move |ctx| ctx.texture_set_min_filter(texture, filter, mipmap_filter));
    }
    fn texture_set_mag_filter(&mut self, texture: TextureId, filter: FilterMode) {
        self.call(move |ctx| ctx.texture_set_mag_filter(texture, filter));
    }
    fn texture_set_wrap(&mut self, texture: TextureId, wrap_x: TextureWrap, wrap_y: TextureWrap) {
        self.call(move |ctx| ctx.texture_set_wrap(texture, wrap_x, wrap_y));
    }
    fn texture_generate_mipmaps(&mut self, texture: TextureId) {
        self.call(move |ctx| ctx.texture_generate_mipmaps(texture));
    }
    fn texture_resize(&mut self, texture: TextureId, width: u32, height: u32, bytes: Option<&[u8]>) {
        if let TextureIdInner::Managed(i) = texture.0 {
            self.textures[i].width = width;
            self.textures[i].height = height;
        }
        let bytes = bytes.map(|b| b.to_vec());
        self.call(move |ctx| ctx.texture_resize(texture, width, height, bytes.as_deref()));
    }
    fn texture_read_pixels(&mut self, texture: TextureId, bytes: &mut [u8]) {
        self.sync(&mut |ctx| ctx.texture_read_pixels(texture, bytes));
    }
    fn texture_update_part(&mut self, texture: TextureId, x: i32, y: i32, width: i32, height: i32, bytes: &[u8]) {
        let bytes = bytes.to_vec();
        self.call(move |ctx| ctx.texture_update_part(texture, x, y, width, height, &bytes));
    }
    fn new_render_pass_mrt(
        &mut self,
        color_img: &[TextureId],
        resolve_img: Option<&[TextureId]>,
        depth_img: Option<TextureId>,
    ) -> RenderPass {
        let id = RenderPass(self.passes.len());
        // bosco: the size of a depth-only pass is that of its depth
        self.passes.push(if color_img.is_empty() { depth_img.into_iter().collect() } else { color_img.to_vec() });
        let (color, resolve) = (color_img.to_vec(), resolve_img.map(|r| r.to_vec()));
        self.call(move |ctx| {
            assert!(ctx.new_render_pass_mrt(&color, resolve.as_deref(), depth_img) == id);
        });
        id
    }
    fn render_pass_color_attachments(&self, render_pass: RenderPass) -> &[TextureId] {
        &self.passes[render_pass.0]
    }
    fn delete_render_pass(&mut self, render_pass: RenderPass) {
        self.call(move |ctx| ctx.delete_render_pass(render_pass));
    }
    fn new_pipeline(
        &mut self,
        buffer_layout: &[BufferLayout],
        attributes: &[VertexAttribute],
        shader: ShaderId,
        params: PipelineParams,
    ) -> Pipeline {
        let id = Pipeline(self.pipelines);
        self.pipelines += 1;
        let (layout, attributes) = (buffer_layout.to_vec(), attributes.to_vec());
        self.call(move |ctx| assert!(ctx.new_pipeline(&layout, &attributes, shader, params) == id));
        id
    }
    fn apply_pipeline(&mut self, pipeline: &Pipeline) {
        self.push(Cmd::Pipeline(*pipeline));
    }
    fn delete_pipeline(&mut self, pipeline: Pipeline) {
        self.call(move |ctx| ctx.delete_pipeline(pipeline));
    }
    fn new_buffer(&mut self, type_: BufferType, usage: BufferUsage, data: BufferSource) -> BufferId {
        let id = BufferId(self.buffers);
        self.buffers += 1;
        let size = match data {
            BufferSource::Empty { size, element_size } => {
                self.call(move |ctx| {
                    assert!(ctx.new_buffer(type_, usage, BufferSource::Empty { size, element_size }) == id);
                });
                size
            }
            BufferSource::Slice(a) => {
                let (size, element_size) = (a.size, a.element_size);
                let bytes = unsafe { std::slice::from_raw_parts(a.ptr as *const u8, size) }.to_vec();
                self.call(move |ctx| {
                    let data = unsafe { BufferSource::pointer(bytes.as_ptr(), size, element_size) };
                    assert!(ctx.new_buffer(type_, usage, data) == id);
                });
                size
            }
        };
        self.buffer_sizes.insert(id.0, size);
        id
    }
    fn buffer_update(&mut self, buffer: BufferId, data: BufferSource) {
        let (ptr, size, element_size) = slice_arg(data);
        let bytes = unsafe { std::slice::from_raw_parts(ptr, size) }.to_vec();
        self.call(move |ctx| {
            ctx.buffer_update(buffer, unsafe { BufferSource::pointer(bytes.as_ptr(), size, element_size) })
        });
    }
    fn buffer_stream(&mut self, buffer: BufferId, data: BufferSource) {
        let (ptr, size, element_size) = slice_arg(data);
        let at = unsafe { self.batch.borrow_mut().store(ptr, size) };
        self.push(Cmd::Stream { buffer, at, size, element_size });
    }
    fn buffer_stream_shared(&mut self, buffer: BufferId, data: Arc<dyn StreamData>) {
        self.push(Cmd::StreamShared(buffer, data));
    }
    fn buffer_size(&mut self, buffer: BufferId) -> usize {
        self.buffer_sizes[&buffer.0]
    }
    fn delete_buffer(&mut self, buffer: BufferId) {
        self.buffer_sizes.remove(&buffer.0);
        self.call(move |ctx| ctx.delete_buffer(buffer));
    }
    fn delete_texture(&mut self, texture: TextureId) {
        self.call(move |ctx| ctx.delete_texture(texture));
    }
    fn delete_shader(&mut self, program: ShaderId) {
        self.call(move |ctx| ctx.delete_shader(program));
    }
    fn apply_viewport(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.push(Cmd::Viewport(x, y, w, h));
    }
    fn apply_scissor_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.push(Cmd::Scissor(x, y, w, h));
    }
    fn apply_bindings_from_slice(&mut self, vertex_buffers: &[BufferId], index_buffer: BufferId, textures: &[TextureId]) {
        let cmd = {
            let batch = &mut *self.batch.borrow_mut();
            let (v, t) = (batch.buffers.len() as u32, batch.textures.len() as u32);
            batch.buffers.extend_from_slice(vertex_buffers);
            batch.textures.extend_from_slice(textures);
            Cmd::Bindings {
                vertex: (v, batch.buffers.len() as u32),
                index: index_buffer,
                textures: (t, batch.textures.len() as u32),
            }
        };
        self.push(cmd);
    }
    fn apply_uniforms_from_bytes(&mut self, uniform_ptr: *const u8, size: usize) {
        let at = unsafe { self.batch.borrow_mut().store(uniform_ptr, size) };
        self.push(Cmd::Uniforms { at, size });
    }
    fn clear(&mut self, color: Option<(f32, f32, f32, f32)>, depth: Option<f32>, stencil: Option<i32>) {
        self.push(Cmd::Clear(color, depth, stencil));
    }
    fn begin_default_pass(&mut self, action: PassAction) {
        self.begin_pass(None, action);
    }
    fn begin_pass(&mut self, pass: Option<RenderPass>, action: PassAction) {
        self.push(Cmd::BeginPass(pass, action, crate::window::screen_size()));
    }
    fn end_render_pass(&mut self) {
        self.push(Cmd::EndPass);
        self.flush();
    }
    fn commit_frame(&mut self) {
        self.push(Cmd::Commit);
        self.flush();
    }
    fn draw(&self, base_element: i32, num_elements: i32, num_instances: i32) {
        self.push(Cmd::Draw(base_element, num_elements, num_instances));
    }
    fn draw_ranges(&self, ranges: &[(i32, i32)]) {
        let cmd = {
            let all = &mut self.batch.borrow_mut().ranges;
            let from = all.len() as u32;
            all.extend_from_slice(ranges);
            Cmd::DrawRanges(from, all.len() as u32)
        };
        self.push(cmd);
    }
}
