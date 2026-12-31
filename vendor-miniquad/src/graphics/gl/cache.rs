use crate::graphics::*;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct VertexAttributeInternal {
    pub attr_loc: GLuint,
    pub size: i32,
    pub type_: GLuint,
    pub offset: i64,
    pub stride: i32,
    pub buffer_index: usize,
    pub divisor: i32,
    pub gl_pass_as_float: bool,
}

#[derive(Default, Copy, Clone)]
pub struct CachedAttribute {
    pub attribute: VertexAttributeInternal,
    pub gl_vbuf: GLuint,
}

#[derive(Clone, Copy)]
pub struct CachedTexture {
    // GL_TEXTURE_2D or GL_TEXTURE_CUBEMAP
    pub target: GLuint,
    pub texture: GLuint,
}

pub struct GlCache {
    pub stored_index_buffer: GLuint,
    pub stored_index_type: Option<u32>,
    pub stored_vertex_buffer: GLuint,
    pub stored_target: GLuint,
    pub stored_texture: GLuint,
    pub index_buffer: GLuint,
    pub index_type: Option<u32>,
    pub vertex_buffer: GLuint,
    pub textures: [CachedTexture; MAX_SHADERSTAGE_IMAGES],
    pub cur_pipeline: Option<Pipeline>,
    pub cur_pass: Option<RenderPass>,
    pub color_blend: Option<BlendState>,
    pub alpha_blend: Option<BlendState>,
    pub stencil: Option<StencilState>,
    pub color_write: ColorMask,
    pub cull_face: CullFace,
    pub attributes: [Option<CachedAttribute>; MAX_VERTEX_ATTRIBUTES],
    /// The vertex array that `index_buffer` and `attributes` tell about, and
    /// the one in use.
    pub main_array: GLuint,
    pub array: GLuint,
}

impl GlCache {
    pub fn bind_array(&mut self, array: GLuint) {
        if self.array != array {
            self.array = array;
            unsafe { glBindVertexArray(array) };
        }
    }

    pub fn main_array(&mut self) {
        self.bind_array(self.main_array);
    }

    pub fn bind_buffer(&mut self, target: GLenum, buffer: GLuint, index_type: Option<u32>) {
        if target == GL_ARRAY_BUFFER {
            if self.vertex_buffer != buffer {
                self.vertex_buffer = buffer;
                unsafe {
                    glBindBuffer(target, buffer);
                }
            }
        } else {
            self.main_array();
            if self.index_buffer != buffer {
                self.index_buffer = buffer;
                unsafe {
                    glBindBuffer(target, buffer);
                }
            }
            self.index_type = index_type;
        }
    }

    pub fn store_buffer_binding(&mut self, target: GLenum) {
        if target == GL_ARRAY_BUFFER {
            self.stored_vertex_buffer = self.vertex_buffer;
        } else {
            self.stored_index_buffer = self.index_buffer;
            self.stored_index_type = self.index_type;
        }
    }

    pub fn restore_buffer_binding(&mut self, target: GLenum) {
        if target == GL_ARRAY_BUFFER {
            if self.stored_vertex_buffer != 0 {
                self.bind_buffer(target, self.stored_vertex_buffer, None);
                self.stored_vertex_buffer = 0;
            }
        } else if self.stored_index_buffer != 0 {
            self.bind_buffer(target, self.stored_index_buffer, self.stored_index_type);
            self.stored_index_buffer = 0;
        }
    }

    pub fn bind_texture(&mut self, slot_index: usize, target: GLuint, texture: GLuint) {
        unsafe {
            glActiveTexture(GL_TEXTURE0 + slot_index as GLuint);
            if self.textures[slot_index].target != target
                || self.textures[slot_index].texture != texture
            {
                let target = if target == 0 { GL_TEXTURE_2D } else { target };
                glBindTexture(target, texture);
                self.textures[slot_index] = CachedTexture { target, texture };
            }
        }
    }

    pub fn store_texture_binding(&mut self, slot_index: usize) {
        self.stored_target = self.textures[slot_index].target;
        self.stored_texture = self.textures[slot_index].texture;
    }

    pub fn restore_texture_binding(&mut self, slot_index: usize) {
        self.bind_texture(slot_index, self.stored_target, self.stored_texture);
    }

    /// Deleting a texture unbinds it.
    pub fn forget_texture(&mut self, texture: GLuint) {
        for t in self.textures.iter_mut().filter(|t| t.texture == texture) {
            *t = CachedTexture { target: 0, texture: 0 };
        }
    }

    /// Somebody else talked to the driver: puts back what this cache knows of,
    /// or a state that every pipeline sets anew.
    pub fn put_back(&mut self) {
        unsafe {
            glBindVertexArray(self.main_array);
            self.array = self.main_array;
            glBindBuffer(GL_ARRAY_BUFFER, self.vertex_buffer);
            glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, self.index_buffer);
            for (n, t) in self.textures.iter().enumerate().filter(|(_, t)| t.texture != 0) {
                glActiveTexture(GL_TEXTURE0 + n as GLuint);
                glBindTexture(if t.target == 0 { GL_TEXTURE_2D } else { t.target }, t.texture);
            }
            glActiveTexture(GL_TEXTURE0);
            glDisable(GL_BLEND);
            glDisable(GL_STENCIL_TEST);
            glDisable(GL_CULL_FACE);
            glColorMask(1, 1, 1, 1);
        }
        (self.color_blend, self.alpha_blend, self.stencil) = (None, None, None);
        (self.cull_face, self.color_write) = (CullFace::Nothing, (true, true, true, true));
        // (its program may not be the one in use any more)
        self.cur_pipeline = None;
    }

    /// What the driver has, compared with what this cache believes.
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    pub fn compare(&self, program: GLuint, images: &[bool], indices: Option<GLuint>) {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| eprintln!("comparing the gl cache with the driver"));
        let get = |what: GLenum| {
            let mut v = 0;
            unsafe { glGetIntegerv(what, &mut v) };
            v as GLuint
        };
        let tell = |what: &str, is: GLuint, should: GLuint| {
            if is != should {
                CACHE_WRONG.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                eprintln!("gl cache: {what} is {is}, should be {should}");
            }
        };
        tell("program", get(0x8B8D), program);
        tell("vertex array", get(0x85B5), self.array);
        if let Some(i) = indices {
            tell("index buffer", get(0x8895), i);
        }
        tell("blending", get(GL_BLEND), self.color_blend.is_some() as GLuint);
        tell("culling", get(GL_CULL_FACE), (self.cull_face != CullFace::Nothing) as GLuint);
        tell("error", unsafe { glGetError() }, 0);
        let active = get(0x84E0);
        for (n, t) in self.textures.iter().enumerate().filter(|(n, t)| images.get(*n) == Some(&true) && (t.target == GL_TEXTURE_2D || t.target == 0)) {
            unsafe { glActiveTexture(GL_TEXTURE0 + n as GLuint) };
            tell(&format!("texture {n}"), get(0x8069), t.texture);
        }
        unsafe { glActiveTexture(active) };
    }

    pub fn clear_buffer_bindings(&mut self) {
        self.bind_buffer(GL_ARRAY_BUFFER, 0, None);
        self.vertex_buffer = 0;

        self.bind_buffer(GL_ELEMENT_ARRAY_BUFFER, 0, None);
        self.index_buffer = 0;
    }

    pub fn clear_texture_bindings(&mut self) {
        for ix in 0..MAX_SHADERSTAGE_IMAGES {
            if self.textures[ix].texture != 0 {
                self.bind_texture(ix, self.textures[ix].target, 0);
                self.textures[ix] = CachedTexture {
                    target: 0,
                    texture: 0,
                };
            }
        }
    }

    pub fn clear_vertex_attributes(&mut self) {
        self.main_array();
        for attr_index in 0..MAX_VERTEX_ATTRIBUTES {
            let cached_attr = &mut self.attributes[attr_index];

            if cached_attr.is_some() {
                unsafe { glDisableVertexAttribArray(attr_index as GLuint) };
            }
            *cached_attr = None;
        }
    }
}
