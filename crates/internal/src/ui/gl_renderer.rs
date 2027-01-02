use std::ffi::{c_char, c_double, c_float, c_int, c_uchar, c_uint, c_void};

use imgui::internal::RawWrapper;
use imgui::{DrawCmd, DrawData, DrawIdx, DrawVert, FontAtlasTexture};

const GL_UNSIGNED_BYTE: c_uint = 0x1401;
const GL_UNSIGNED_SHORT: c_uint = 0x1403;
const GL_UNSIGNED_INT: c_uint = 0x1405;
const GL_FLOAT: c_uint = 0x1406;
const GL_TRIANGLES: c_uint = 0x0004;
const GL_RGBA: c_uint = 0x1908;
const GL_TEXTURE_2D: c_uint = 0x0DE1;
const GL_TEXTURE_MIN_FILTER: c_uint = 0x2801;
const GL_TEXTURE_MAG_FILTER: c_uint = 0x2800;
const GL_TEXTURE_BINDING_2D: c_uint = 0x8069;
const GL_LINEAR: c_int = 0x2601;
const GL_BLEND: c_uint = 0x0BE2;
const GL_SRC_ALPHA: c_uint = 0x0302;
const GL_ONE_MINUS_SRC_ALPHA: c_uint = 0x0303;
const GL_CULL_FACE: c_uint = 0x0B44;
const GL_DEPTH_TEST: c_uint = 0x0B71;
const GL_LIGHTING: c_uint = 0x0B50;
const GL_SCISSOR_TEST: c_uint = 0x0C11;
const GL_STENCIL_TEST: c_uint = 0x0B90;
const GL_ALPHA_TEST: c_uint = 0x0BC0;
const GL_FOG: c_uint = 0x0B60;
const GL_VERTEX_ARRAY: c_uint = 0x8074;
const GL_COLOR_ARRAY: c_uint = 0x8076;
const GL_TEXTURE_COORD_ARRAY: c_uint = 0x8078;
const GL_PROJECTION: c_uint = 0x1701;
const GL_MODELVIEW: c_uint = 0x1700;
const GL_TEXTURE: c_uint = 0x1702;
const GL_ALL_ATTRIB_BITS: c_uint = 0x000F_FFFF;
const GL_CLIENT_ALL_ATTRIB_BITS: c_uint = 0xFFFF_FFFF;
const GL_CLIENT_PIXEL_STORE_BIT: c_uint = 0x0000_0001;
const GL_UNPACK_ROW_LENGTH: c_uint = 0x0CF2;
const GL_UNPACK_ALIGNMENT: c_uint = 0x0CF5;
const GL_FRONT_AND_BACK: c_uint = 0x0408;
const GL_FILL: c_uint = 0x1B02;
const GL_SMOOTH: c_uint = 0x1D01;
const GL_TEXTURE_ENV: c_uint = 0x2300;
const GL_TEXTURE_ENV_MODE: c_uint = 0x2200;
const GL_MODULATE: c_int = 0x2100;
const GL_MATRIX_MODE: c_uint = 0x0BA0;

#[cfg(target_os = "windows")]
#[link(name = "opengl32")]
unsafe extern "system" {
    fn glPushAttrib(mask: c_uint);
    fn glPopAttrib();
    fn glPushClientAttrib(mask: c_uint);
    fn glPopClientAttrib();
    fn glMatrixMode(mode: c_uint);
    fn glPushMatrix();
    fn glPopMatrix();
    fn glLoadIdentity();
    fn glOrtho(
        left: c_double,
        right: c_double,
        bottom: c_double,
        top: c_double,
        z_near: c_double,
        z_far: c_double,
    );
    fn glViewport(x: c_int, y: c_int, width: c_int, height: c_int);
    fn glScissor(x: c_int, y: c_int, width: c_int, height: c_int);
    fn glEnable(cap: c_uint);
    fn glDisable(cap: c_uint);
    fn glEnableClientState(array: c_uint);
    fn glDisableClientState(array: c_uint);
    fn glBlendFunc(sfactor: c_uint, dfactor: c_uint);
    fn glGenTextures(n: c_int, textures: *mut c_uint);
    fn glDeleteTextures(n: c_int, textures: *const c_uint);
    fn glBindTexture(target: c_uint, texture: c_uint);
    fn glTexParameteri(target: c_uint, pname: c_uint, param: c_int);
    fn glTexImage2D(
        target: c_uint,
        level: c_int,
        internal_format: c_int,
        width: c_int,
        height: c_int,
        border: c_int,
        format: c_uint,
        ty: c_uint,
        pixels: *const c_void,
    );
    fn glGetIntegerv(pname: c_uint, data: *mut c_int);
    fn glVertexPointer(size: c_int, ty: c_uint, stride: c_int, ptr: *const c_void);
    fn glTexCoordPointer(size: c_int, ty: c_uint, stride: c_int, ptr: *const c_void);
    fn glColorPointer(size: c_int, ty: c_uint, stride: c_int, ptr: *const c_void);
    fn glDrawElements(mode: c_uint, count: c_int, ty: c_uint, indices: *const c_void);
    fn glColor4f(r: c_float, g: c_float, b: c_float, a: c_float);
    fn glPixelStorei(pname: c_uint, param: c_int);
    fn glPolygonMode(face: c_uint, mode: c_uint);
    fn glShadeModel(mode: c_uint);
    fn glTexEnvi(target: c_uint, pname: c_uint, param: c_int);
}

#[cfg(target_os = "linux")]
#[link(name = "GL")]
unsafe extern "C" {
    fn glPushAttrib(mask: c_uint);
    fn glPopAttrib();
    fn glPushClientAttrib(mask: c_uint);
    fn glPopClientAttrib();
    fn glMatrixMode(mode: c_uint);
    fn glPushMatrix();
    fn glPopMatrix();
    fn glLoadIdentity();
    fn glOrtho(
        left: c_double,
        right: c_double,
        bottom: c_double,
        top: c_double,
        z_near: c_double,
        z_far: c_double,
    );
    fn glViewport(x: c_int, y: c_int, width: c_int, height: c_int);
    fn glScissor(x: c_int, y: c_int, width: c_int, height: c_int);
    fn glEnable(cap: c_uint);
    fn glDisable(cap: c_uint);
    fn glEnableClientState(array: c_uint);
    fn glDisableClientState(array: c_uint);
    fn glBlendFunc(sfactor: c_uint, dfactor: c_uint);
    fn glGenTextures(n: c_int, textures: *mut c_uint);
    fn glDeleteTextures(n: c_int, textures: *const c_uint);
    fn glBindTexture(target: c_uint, texture: c_uint);
    fn glTexParameteri(target: c_uint, pname: c_uint, param: c_int);
    fn glTexImage2D(
        target: c_uint,
        level: c_int,
        internal_format: c_int,
        width: c_int,
        height: c_int,
        border: c_int,
        format: c_uint,
        ty: c_uint,
        pixels: *const c_void,
    );
    fn glGetIntegerv(pname: c_uint, data: *mut c_int);
    fn glVertexPointer(size: c_int, ty: c_uint, stride: c_int, ptr: *const c_void);
    fn glTexCoordPointer(size: c_int, ty: c_uint, stride: c_int, ptr: *const c_void);
    fn glColorPointer(size: c_int, ty: c_uint, stride: c_int, ptr: *const c_void);
    fn glDrawElements(mode: c_uint, count: c_int, ty: c_uint, indices: *const c_void);
    fn glColor4f(r: c_float, g: c_float, b: c_float, a: c_float);
    fn glPixelStorei(pname: c_uint, param: c_int);
    fn glPolygonMode(face: c_uint, mode: c_uint);
    fn glShadeModel(mode: c_uint);
    fn glTexEnvi(target: c_uint, pname: c_uint, param: c_int);
}

#[allow(dead_code)]
fn _unused_types(_: *const c_char, _: *const c_uchar) {}

/// Pure fixed-function OpenGL 1.1 renderer for `imgui::DrawData`.
/// Compatible with GoldSrc (CS 1.6) compatibility contexts on both Windows and Linux.
pub struct GlRenderer {
    font_texture: c_uint,
    icon_texture: c_uint,
    extra_textures: Vec<c_uint>,
}

impl GlRenderer {
    pub fn new() -> Self {
        Self {
            font_texture: 0,
            icon_texture: 0,
            extra_textures: Vec::new(),
        }
    }

    pub fn upload_font_atlas(&mut self, atlas: FontAtlasTexture<'_>) -> imgui::TextureId {
        let tex = Self::upload_rgba_into(
            &mut self.font_texture,
            atlas.width,
            atlas.height,
            atlas.data,
        );
        imgui::TextureId::new(tex as usize)
    }

    pub fn upload_icon_atlas(&mut self, width: u32, height: u32, rgba: &[u8]) -> imgui::TextureId {
        let tex = Self::upload_rgba_into(&mut self.icon_texture, width, height, rgba);
        imgui::TextureId::new(tex as usize)
    }

    /// Uploads a standalone RGBA texture managed by this renderer and freed on `destroy`/`Drop`.
    pub fn upload_rgba_texture(
        &mut self,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) -> imgui::TextureId {
        let mut slot: c_uint = 0;
        let tex = Self::upload_rgba_into(&mut slot, width, height, rgba);
        if tex != 0 {
            self.extra_textures.push(tex);
        }
        imgui::TextureId::new(tex as usize)
    }

    fn upload_rgba_into(slot: &mut c_uint, width: u32, height: u32, rgba: &[u8]) -> c_uint {
        let mut last_tex: c_int = 0;
        let mut tex: c_uint = *slot;
        unsafe {
            glGetIntegerv(GL_TEXTURE_BINDING_2D, &mut last_tex);
            if tex == 0 {
                glGenTextures(1, &mut tex);
                *slot = tex;
            }
            glBindTexture(GL_TEXTURE_2D, tex);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
            glPushClientAttrib(GL_CLIENT_PIXEL_STORE_BIT);
            glPixelStorei(GL_UNPACK_ROW_LENGTH, 0);
            glPixelStorei(GL_UNPACK_ALIGNMENT, 4);
            glTexImage2D(
                GL_TEXTURE_2D,
                0,
                GL_RGBA as c_int,
                width as c_int,
                height as c_int,
                0,
                GL_RGBA,
                GL_UNSIGNED_BYTE,
                rgba.as_ptr().cast::<c_void>(),
            );
            glPopClientAttrib();
            glBindTexture(GL_TEXTURE_2D, last_tex as c_uint);
        }
        tex
    }

    pub fn render(&self, draw_data: &DrawData) {
        if draw_data.total_vtx_count == 0 || draw_data.total_idx_count == 0 {
            return;
        }

        let fb_width = draw_data.display_size[0] * draw_data.framebuffer_scale[0];
        let fb_height = draw_data.display_size[1] * draw_data.framebuffer_scale[1];
        if fb_width <= 0.0 || fb_height <= 0.0 {
            return;
        }

        let idx_type = if size_of::<DrawIdx>() == 2 {
            GL_UNSIGNED_SHORT
        } else {
            GL_UNSIGNED_INT
        };

        let clip_off = draw_data.display_pos;
        let clip_scale = draw_data.framebuffer_scale;

        unsafe {
            let mut last_tex: c_int = 0;
            let mut last_matrix_mode: c_int = 0;
            glGetIntegerv(GL_TEXTURE_BINDING_2D, &mut last_tex);
            glGetIntegerv(GL_MATRIX_MODE, &mut last_matrix_mode);

            glPushAttrib(GL_ALL_ATTRIB_BITS);
            glPushClientAttrib(GL_CLIENT_ALL_ATTRIB_BITS);

            glEnable(GL_BLEND);
            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
            glDisable(GL_CULL_FACE);
            glDisable(GL_DEPTH_TEST);
            glDisable(GL_STENCIL_TEST);
            glDisable(GL_ALPHA_TEST);
            glDisable(GL_LIGHTING);
            glDisable(GL_FOG);
            glEnable(GL_SCISSOR_TEST);
            glEnable(GL_TEXTURE_2D);
            glPolygonMode(GL_FRONT_AND_BACK, GL_FILL);
            glShadeModel(GL_SMOOTH);
            glTexEnvi(GL_TEXTURE_ENV, GL_TEXTURE_ENV_MODE, GL_MODULATE);
            glColor4f(1.0, 1.0, 1.0, 1.0);

            glEnableClientState(GL_VERTEX_ARRAY);
            glEnableClientState(GL_TEXTURE_COORD_ARRAY);
            glEnableClientState(GL_COLOR_ARRAY);

            glViewport(0, 0, fb_width as c_int, fb_height as c_int);

            glMatrixMode(GL_TEXTURE);
            glPushMatrix();
            glLoadIdentity();

            glMatrixMode(GL_PROJECTION);
            glPushMatrix();
            glLoadIdentity();
            glOrtho(
                draw_data.display_pos[0] as c_double,
                (draw_data.display_pos[0] + draw_data.display_size[0]) as c_double,
                (draw_data.display_pos[1] + draw_data.display_size[1]) as c_double,
                draw_data.display_pos[1] as c_double,
                -1.0,
                1.0,
            );

            glMatrixMode(GL_MODELVIEW);
            glPushMatrix();
            glLoadIdentity();

            let stride = size_of::<DrawVert>() as c_int;
            for draw_list in draw_data.draw_lists() {
                let vtx_buffer = draw_list.vtx_buffer();
                let idx_buffer = draw_list.idx_buffer();
                if vtx_buffer.is_empty() || idx_buffer.is_empty() {
                    continue;
                }

                let base_ptr = vtx_buffer.as_ptr().cast::<u8>();
                let pos_ptr = base_ptr.add(std::mem::offset_of!(DrawVert, pos));
                let uv_ptr = base_ptr.add(std::mem::offset_of!(DrawVert, uv));
                let col_ptr = base_ptr.add(std::mem::offset_of!(DrawVert, col));

                glVertexPointer(2, GL_FLOAT, stride, pos_ptr.cast::<c_void>());
                glTexCoordPointer(2, GL_FLOAT, stride, uv_ptr.cast::<c_void>());
                glColorPointer(4, GL_UNSIGNED_BYTE, stride, col_ptr.cast::<c_void>());

                for cmd in draw_list.commands() {
                    match cmd {
                        DrawCmd::Elements { count, cmd_params } => {
                            let clip_min = [
                                (cmd_params.clip_rect[0] - clip_off[0]) * clip_scale[0],
                                (cmd_params.clip_rect[1] - clip_off[1]) * clip_scale[1],
                            ];
                            let clip_max = [
                                (cmd_params.clip_rect[2] - clip_off[0]) * clip_scale[0],
                                (cmd_params.clip_rect[3] - clip_off[1]) * clip_scale[1],
                            ];
                            if clip_max[0] <= clip_min[0] || clip_max[1] <= clip_min[1] {
                                continue;
                            }

                            glScissor(
                                clip_min[0] as c_int,
                                (fb_height - clip_max[1]) as c_int,
                                (clip_max[0] - clip_min[0]) as c_int,
                                (clip_max[1] - clip_min[1]) as c_int,
                            );

                            let tex_id = cmd_params.texture_id.id() as c_uint;
                            glBindTexture(GL_TEXTURE_2D, tex_id);

                            let idx_ptr = idx_buffer.as_ptr().add(cmd_params.idx_offset);
                            glDrawElements(
                                GL_TRIANGLES,
                                count as c_int,
                                idx_type,
                                idx_ptr.cast::<c_void>(),
                            );
                        }
                        DrawCmd::ResetRenderState => {
                            glEnable(GL_BLEND);
                            glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                            glDisable(GL_CULL_FACE);
                            glDisable(GL_DEPTH_TEST);
                            glEnable(GL_SCISSOR_TEST);
                            glEnable(GL_TEXTURE_2D);
                        }
                        DrawCmd::RawCallback { callback, raw_cmd } => {
                            callback(draw_list.raw(), raw_cmd);
                        }
                    }
                }
            }

            glMatrixMode(GL_MODELVIEW);
            glPopMatrix();
            glMatrixMode(GL_PROJECTION);
            glPopMatrix();
            glMatrixMode(GL_TEXTURE);
            glPopMatrix();

            glDisableClientState(GL_VERTEX_ARRAY);
            glDisableClientState(GL_TEXTURE_COORD_ARRAY);
            glDisableClientState(GL_COLOR_ARRAY);

            glPopClientAttrib();
            glPopAttrib();

            glMatrixMode(last_matrix_mode as c_uint);
            glBindTexture(GL_TEXTURE_2D, last_tex as c_uint);
        }
    }

    pub fn destroy(&mut self) {
        if self.font_texture != 0 {
            let tex = self.font_texture;
            unsafe {
                glDeleteTextures(1, &tex);
            }
            self.font_texture = 0;
        }
        if self.icon_texture != 0 {
            let tex = self.icon_texture;
            unsafe {
                glDeleteTextures(1, &tex);
            }
            self.icon_texture = 0;
        }
        for tex in self.extra_textures.drain(..) {
            if tex != 0 {
                unsafe {
                    glDeleteTextures(1, &tex);
                }
            }
        }
    }
}

impl Default for GlRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for GlRenderer {
    fn drop(&mut self) {
        self.destroy();
    }
}
