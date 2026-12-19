use std::ffi::{c_char, c_void, CString};
use std::sync::OnceLock;

use firstproof_engine::shader::{
    compile_to_desktop_glsl, compile_to_gles_glsl, SHADER_SAMPLER_CURVE_MASTER,
    SHADER_SAMPLER_CURVE_RGB, SHADER_SAMPLER_GAIN_MAP, SHADER_SAMPLER_LUT_3D,
    SHADER_SAMPLER_PROOF_LUT, SHADER_SAMPLER_TEXTURE, SHADER_UNIFORM_BLOCK_NAME,
};
use firstproof_engine::{
    evaluate_all_curves_lut, f32_to_f16, EditSettings, ShaderUniformsRaw, SHADER_UNIFORMS_BYTE_SIZE,
};
use glow::HasContext;

/// Active OpenGL shading language target matched to the GDK / EGL context API.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlProfile {
    Gles300,
    Desktop330,
}

impl GlProfile {
    pub fn detect(gl: &glow::Context) -> Self {
        let version = unsafe { gl.get_parameter_string(glow::VERSION) };
        if version.contains("OpenGL ES") {
            Self::Gles300
        } else {
            Self::Desktop330
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Gles300 => "GLES 3.0",
            Self::Desktop330 => "OpenGL 3.3",
        }
    }
}

/// Vertex transform parameters uploaded alongside the 368-byte fragment UBO.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RenderGeometry {
    pub fit_scale: [f32; 2],
    pub zoom_scale: f32,
    pub pan_offset: [f32; 2],
    pub flip: [f32; 2],
    pub rotation_deg: i32,
}

impl Default for RenderGeometry {
    fn default() -> Self {
        Self {
            fit_scale: [1.0, 1.0],
            zoom_scale: 1.0,
            pan_offset: [0.0, 0.0],
            flip: [0.0, 0.0],
            rotation_deg: 0,
        }
    }
}

const VERTEX_BODY: &str = r#"
in vec2 a_position;
in vec2 a_texCoord;

uniform vec2 u_fitScale;
uniform float u_zoomScale;
uniform vec2 u_panOffset;
uniform vec2 u_flip;
uniform int u_rotation;

smooth out vec2 _vs2fs_location0;

void main() {
    vec2 pos = a_position * u_fitScale * u_zoomScale + u_panOffset;
    gl_Position = vec4(pos, 0.0, 1.0);
    vec2 uv = a_texCoord;
    if (u_flip.x > 0.5) { uv.x = 1.0 - uv.x; }
    if (u_flip.y > 0.5) { uv.y = 1.0 - uv.y; }
    if (u_rotation == 90) {
        uv = vec2(uv.y, 1.0 - uv.x);
    } else if (u_rotation == 180) {
        uv = vec2(1.0 - uv.x, 1.0 - uv.y);
    } else if (u_rotation == 270) {
        uv = vec2(1.0 - uv.y, uv.x);
    }
    _vs2fs_location0 = uv;
}
"#;

#[derive(Clone, Copy, Debug)]
struct VertexUniformLocations {
    fit_scale: Option<glow::UniformLocation>,
    zoom_scale: Option<glow::UniformLocation>,
    pan_offset: Option<glow::UniformLocation>,
    flip: Option<glow::UniformLocation>,
    rotation: Option<glow::UniformLocation>,
}

/// Phase 1 Linux darkroom renderer consuming canonical Naga-transpiled GLSL and 368-byte UBOs.
pub struct GlDarkroomRenderer {
    gl: glow::Context,
    profile: GlProfile,
    program: glow::Program,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    ubo: glow::Buffer,
    image_tex: glow::Texture,
    lut3d_tex: glow::Texture,
    master_curve_tex: glow::Texture,
    rgb_curve_tex: glow::Texture,
    gain_map_tex: glow::Texture,
    proof_lut_tex: glow::Texture,
    has_display_icc_lut: bool,
    u_locs: VertexUniformLocations,
}

impl GlDarkroomRenderer {
    /// Creates the GL darkroom pipeline on an already-current GLES 3.0 or OpenGL 3.3 context.
    ///
    /// # Safety
    /// Caller must ensure `gl` is bound to a valid, current GL context on the calling thread.
    pub unsafe fn new(gl: glow::Context) -> Result<Self, String> {
        let profile = GlProfile::detect(&gl);
        let vert_src = match profile {
            GlProfile::Gles300 => format!("#version 300 es\nprecision highp float;\n{VERTEX_BODY}"),
            GlProfile::Desktop330 => format!("#version 330 core\n{VERTEX_BODY}"),
        };
        let frag_src = match profile {
            GlProfile::Gles300 => compile_to_gles_glsl().map_err(|e| e.to_string())?,
            GlProfile::Desktop330 => compile_to_desktop_glsl().map_err(|e| e.to_string())?,
        };

        let vs = compile_shader(&gl, glow::VERTEX_SHADER, &vert_src)?;
        let fs = match compile_shader(&gl, glow::FRAGMENT_SHADER, &frag_src) {
            Ok(s) => s,
            Err(e) => {
                gl.delete_shader(vs);
                return Err(e);
            }
        };

        let program = gl.create_program()?;
        gl.attach_shader(program, vs);
        gl.attach_shader(program, fs);
        gl.bind_attrib_location(program, 0, "a_position");
        gl.bind_attrib_location(program, 1, "a_texCoord");
        gl.link_program(program);
        gl.delete_shader(vs);
        gl.delete_shader(fs);

        if !gl.get_program_link_status(program) {
            let log = gl.get_program_info_log(program);
            gl.delete_program(program);
            return Err(format!("Failed to link darkroom GL program: {log}"));
        }

        gl.use_program(Some(program));

        if let Some(block_idx) = gl.get_uniform_block_index(program, SHADER_UNIFORM_BLOCK_NAME) {
            gl.uniform_block_binding(program, block_idx, 0);
        }

        let ubo = gl.create_buffer()?;
        gl.bind_buffer(glow::UNIFORM_BUFFER, Some(ubo));
        gl.buffer_data_size(
            glow::UNIFORM_BUFFER,
            SHADER_UNIFORMS_BYTE_SIZE as i32,
            glow::DYNAMIC_DRAW,
        );
        gl.bind_buffer_base(glow::UNIFORM_BUFFER, 0, Some(ubo));

        let sampler_bindings = [
            (SHADER_SAMPLER_TEXTURE, 0),
            (SHADER_SAMPLER_LUT_3D, 1),
            (SHADER_SAMPLER_CURVE_MASTER, 2),
            (SHADER_SAMPLER_CURVE_RGB, 3),
            (SHADER_SAMPLER_GAIN_MAP, 4),
            (SHADER_SAMPLER_PROOF_LUT, 5),
        ];
        for (name, unit) in sampler_bindings {
            if let Some(loc) = gl.get_uniform_location(program, name) {
                gl.uniform_1_i32(Some(&loc), unit);
            }
        }

        let u_locs = VertexUniformLocations {
            fit_scale: gl.get_uniform_location(program, "u_fitScale"),
            zoom_scale: gl.get_uniform_location(program, "u_zoomScale"),
            pan_offset: gl.get_uniform_location(program, "u_panOffset"),
            flip: gl.get_uniform_location(program, "u_flip"),
            rotation: gl.get_uniform_location(program, "u_rotation"),
        };

        let vao = gl.create_vertex_array()?;
        gl.bind_vertex_array(Some(vao));

        let quad: [f32; 16] = [
            -1.0, -1.0, 0.0, 1.0, //
            1.0, -1.0, 1.0, 1.0, //
            -1.0, 1.0, 0.0, 0.0, //
            1.0, 1.0, 1.0, 0.0, //
        ];
        let mut quad_bytes = [0u8; 64];
        for (i, val) in quad.iter().enumerate() {
            quad_bytes[i * 4..(i + 1) * 4].copy_from_slice(&val.to_le_bytes());
        }
        let vbo = gl.create_buffer()?;
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &quad_bytes, glow::STATIC_DRAW);

        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 16, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 16, 8);
        gl.bind_vertex_array(None);

        let image_tex = create_2d_texture(&gl, glow::TEXTURE0)?;
        upload_rgba8_to_tex(&gl, image_tex, glow::TEXTURE0, 1, 1, &[0, 0, 0, 255]);

        let lut3d_tex = create_3d_texture(&gl, glow::TEXTURE1)?;
        upload_identity_3d_lut(&gl, lut3d_tex, glow::TEXTURE1);

        let master_curve_tex = create_2d_texture(&gl, glow::TEXTURE2)?;
        let rgb_curve_tex = create_2d_texture(&gl, glow::TEXTURE3)?;
        let identity_curve = identity_curve_256x1();
        upload_rgba16f_to_tex(&gl, master_curve_tex, glow::TEXTURE2, 256, 1, &identity_curve);
        upload_rgba16f_to_tex(&gl, rgb_curve_tex, glow::TEXTURE3, 256, 1, &identity_curve);

        let gain_map_tex = create_2d_texture(&gl, glow::TEXTURE4)?;
        upload_rgba8_to_tex(&gl, gain_map_tex, glow::TEXTURE4, 1, 1, &[0, 0, 0, 255]);

        let proof_lut_tex = create_3d_texture(&gl, glow::TEXTURE5)?;
        upload_identity_3d_lut(&gl, proof_lut_tex, glow::TEXTURE5);

        Ok(Self {
            gl,
            profile,
            program,
            vao,
            vbo,
            ubo,
            image_tex,
            lut3d_tex,
            master_curve_tex,
            rgb_curve_tex,
            gain_map_tex,
            proof_lut_tex,
            has_display_icc_lut: false,
            u_locs,
        })
    }

    pub fn profile(&self) -> GlProfile {
        self.profile
    }

    pub fn has_display_icc_lut(&self) -> bool {
        self.has_display_icc_lut
    }

    /// Uploads a Linear Rec.2020 `RGBA16F` frame into texture unit 0 (`GL_RGBA16F`).
    pub fn upload_raw_f16(&self, width: u32, height: u32, rgba16f: &[u16]) {
        let mut bytes = Vec::with_capacity(rgba16f.len() * 2);
        for &half in rgba16f {
            bytes.extend_from_slice(&half.to_le_bytes());
        }
        unsafe {
            self.gl.active_texture(glow::TEXTURE0);
            self.gl.bind_texture(glow::TEXTURE_2D, Some(self.image_tex));
            self.gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 2);
            self.gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA16F as i32,
                width as i32,
                height as i32,
                0,
                glow::RGBA,
                glow::HALF_FLOAT,
                glow::PixelUnpackData::Slice(Some(&bytes)),
            );
        }
    }

    /// Uploads an SDR 8-bit `RGBA8` frame into texture unit 0.
    pub fn upload_rgba8(&self, width: u32, height: u32, rgba8: &[u8]) {
        unsafe {
            upload_rgba8_to_tex(&self.gl, self.image_tex, glow::TEXTURE0, width, height, rgba8);
        }
    }

    /// Evaluates master and per-channel RGB tone curve LUTs via `firstproof-engine` and uploads them as RGBA16F.
    pub fn upload_tone_curves(&self, edits: &EditSettings) {
        let lut = evaluate_all_curves_lut(&edits.curves);
        let push_f16 = |dst: &mut Vec<u8>, v: f32| {
            dst.extend_from_slice(&f32_to_f16(v.clamp(0.0, 1.0)).to_le_bytes());
        };
        let mut master_f16 = Vec::with_capacity(256 * 8);
        let mut rgb_f16 = Vec::with_capacity(256 * 8);
        let one_f16 = f32_to_f16(1.0).to_le_bytes();
        for i in 0..256 {
            let fallback = i as f32 / 255.0;
            let m = *lut.master.get(i).unwrap_or(&fallback);
            let r = *lut.red.get(i).unwrap_or(&fallback);
            let g = *lut.green.get(i).unwrap_or(&fallback);
            let b = *lut.blue.get(i).unwrap_or(&fallback);
            for c in [m, m, m] {
                push_f16(&mut master_f16, c);
            }
            master_f16.extend_from_slice(&one_f16);
            for c in [r, g, b] {
                push_f16(&mut rgb_f16, c);
            }
            rgb_f16.extend_from_slice(&one_f16);
        }

        unsafe {
            upload_rgba16f_to_tex(&self.gl, self.master_curve_tex, glow::TEXTURE2, 256, 1, &master_f16);
            upload_rgba16f_to_tex(&self.gl, self.rgb_curve_tex, glow::TEXTURE3, 256, 1, &rgb_f16);
        }
    }

    /// Uploads a LittleCMS2 3D display-calibration LUT (`rgba32f_bytes`) to texture unit 5 as `GL_RGBA16F`.
    pub fn upload_display_icc_lut(&mut self, size: u32, rgba32f_bytes: &[u8]) {
        let expected_floats = (size as usize).pow(3) * 4;
        if rgba32f_bytes.len() != expected_floats * 4 {
            return;
        }
        let mut f16_bytes = Vec::with_capacity(expected_floats * 2);
        for &chunk in rgba32f_bytes.as_chunks::<4>().0 {
            let val = f32::from_le_bytes(chunk);
            f16_bytes.extend_from_slice(&f32_to_f16(val).to_le_bytes());
        }
        unsafe {
            self.gl.active_texture(glow::TEXTURE5);
            self.gl
                .bind_texture(glow::TEXTURE_3D, Some(self.proof_lut_tex));
            self.gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 2);
            self.gl.tex_image_3d(
                glow::TEXTURE_3D,
                0,
                glow::RGBA16F as i32,
                size as i32,
                size as i32,
                size as i32,
                0,
                glow::RGBA,
                glow::HALF_FLOAT,
                glow::PixelUnpackData::Slice(Some(&f16_bytes)),
            );
        }
        self.has_display_icc_lut = true;
    }

    pub fn clear_display_icc_lut(&mut self) {
        unsafe {
            upload_identity_3d_lut(&self.gl, self.proof_lut_tex, glow::TEXTURE5);
        }
        self.has_display_icc_lut = false;
    }

    /// Uploads a creative 3D `.cube` LUT (`data` in red-fastest order) to texture unit 1 as `GL_RGBA16F`.
    pub fn upload_lut3d(&self, size: u32, data: &[[f32; 3]]) {
        let expected = (size as usize).saturating_pow(3);
        if size < 2 || data.len() != expected {
            return;
        }
        let mut f16_bytes = Vec::with_capacity(expected * 8);
        let one_f16 = f32_to_f16(1.0).to_le_bytes();
        for &[r, g, b] in data {
            f16_bytes.extend_from_slice(&f32_to_f16(r).to_le_bytes());
            f16_bytes.extend_from_slice(&f32_to_f16(g).to_le_bytes());
            f16_bytes.extend_from_slice(&f32_to_f16(b).to_le_bytes());
            f16_bytes.extend_from_slice(&one_f16);
        }
        unsafe {
            self.gl.active_texture(glow::TEXTURE1);
            self.gl.bind_texture(glow::TEXTURE_3D, Some(self.lut3d_tex));
            self.gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 2);
            self.gl.tex_image_3d(
                glow::TEXTURE_3D,
                0,
                glow::RGBA16F as i32,
                size as i32,
                size as i32,
                size as i32,
                0,
                glow::RGBA,
                glow::HALF_FLOAT,
                glow::PixelUnpackData::Slice(Some(&f16_bytes)),
            );
        }
    }

    pub fn clear_lut3d(&self) {
        unsafe {
            upload_identity_3d_lut(&self.gl, self.lut3d_tex, glow::TEXTURE1);
        }
    }

    /// Draws one darkroom frame into the currently bound framebuffer (`GtkGLArea` or offscreen FBO).
    pub fn render(
        &self,
        viewport_w: i32,
        viewport_h: i32,
        uniforms: &ShaderUniformsRaw,
        geom: &RenderGeometry,
    ) {
        let effective_geom = if uniforms.is_intermediate != 0 {
            RenderGeometry::default()
        } else {
            *geom
        };
        let uniform_bytes = uniforms.to_bytes();

        unsafe {
            self.gl.viewport(0, 0, viewport_w.max(1), viewport_h.max(1));
            self.gl.clear_color(0.094, 0.094, 0.094, 1.0); // #181818
            self.gl.clear(glow::COLOR_BUFFER_BIT);

            self.gl.use_program(Some(self.program));
            self.gl.bind_vertex_array(Some(self.vao));

            self.gl.bind_buffer(glow::UNIFORM_BUFFER, Some(self.ubo));
            self.gl
                .buffer_sub_data_u8_slice(glow::UNIFORM_BUFFER, 0, &uniform_bytes);
            self.gl.bind_buffer_base(glow::UNIFORM_BUFFER, 0, Some(self.ubo));

            self.gl
                .uniform_2_f32(self.u_locs.fit_scale.as_ref(), effective_geom.fit_scale[0], effective_geom.fit_scale[1]);
            self.gl
                .uniform_1_f32(self.u_locs.zoom_scale.as_ref(), effective_geom.zoom_scale);
            self.gl.uniform_2_f32(
                self.u_locs.pan_offset.as_ref(),
                effective_geom.pan_offset[0],
                effective_geom.pan_offset[1],
            );
            self.gl
                .uniform_2_f32(self.u_locs.flip.as_ref(), effective_geom.flip[0], effective_geom.flip[1]);
            self.gl
                .uniform_1_i32(self.u_locs.rotation.as_ref(), effective_geom.rotation_deg);

            self.gl.active_texture(glow::TEXTURE0);
            self.gl.bind_texture(glow::TEXTURE_2D, Some(self.image_tex));
            self.gl.active_texture(glow::TEXTURE1);
            self.gl.bind_texture(glow::TEXTURE_3D, Some(self.lut3d_tex));
            self.gl.active_texture(glow::TEXTURE2);
            self.gl
                .bind_texture(glow::TEXTURE_2D, Some(self.master_curve_tex));
            self.gl.active_texture(glow::TEXTURE3);
            self.gl
                .bind_texture(glow::TEXTURE_2D, Some(self.rgb_curve_tex));
            self.gl.active_texture(glow::TEXTURE4);
            self.gl.bind_texture(glow::TEXTURE_2D, Some(self.gain_map_tex));
            self.gl.active_texture(glow::TEXTURE5);
            self.gl
                .bind_texture(glow::TEXTURE_3D, Some(self.proof_lut_tex));

            self.gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            self.gl.bind_vertex_array(None);
        }
    }

    /// Reads back top-down RGBA8 pixels from the active framebuffer (flips OpenGL bottom-up rows).
    pub fn read_rgba8(&self, width: i32, height: i32) -> Vec<u8> {
        let w = width.max(1) as usize;
        let h = height.max(1) as usize;
        let mut raw = vec![0u8; w * h * 4];
        unsafe {
            self.gl.finish();
            self.gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
            self.gl.read_pixels(
                0,
                0,
                width.max(1),
                height.max(1),
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut raw)),
            );
        }
        let stride = w * 4;
        let mut top_down = vec![0u8; raw.len()];
        for y in 0..h {
            let src_row = (h - 1 - y) * stride;
            let dst_row = y * stride;
            top_down[dst_row..dst_row + stride].copy_from_slice(&raw[src_row..src_row + stride]);
        }
        top_down
    }

    /// Releases all GPU objects while the GL context is still current.
    pub fn destroy(&mut self) {
        unsafe {
            self.gl.delete_texture(self.image_tex);
            self.gl.delete_texture(self.lut3d_tex);
            self.gl.delete_texture(self.master_curve_tex);
            self.gl.delete_texture(self.rgb_curve_tex);
            self.gl.delete_texture(self.gain_map_tex);
            self.gl.delete_texture(self.proof_lut_tex);
            self.gl.delete_buffer(self.ubo);
            self.gl.delete_buffer(self.vbo);
            self.gl.delete_vertex_array(self.vao);
            self.gl.delete_program(self.program);
        }
    }
}

type GlProcFn = unsafe extern "C" fn(*const c_char) -> *const c_void;

struct CachedGlLoader {
    _lib: libloading::Library,
    proc_fn: GlProcFn,
}

unsafe impl Send for CachedGlLoader {}
unsafe impl Sync for CachedGlLoader {}

static GL_LOADER_CACHE: OnceLock<Result<CachedGlLoader, String>> = OnceLock::new();

/// Resolves OpenGL / GLES function pointers for `GtkGLArea` via `libepoxy` (`libEGL`/`libGL` fallback).
pub fn load_gl_context_for_gtk() -> Result<glow::Context, String> {
    let cached = GL_LOADER_CACHE.get_or_init(|| {
        if let Ok(lib) = unsafe { libloading::Library::new("libepoxy.so.0") } {
            if let Ok(proc_fn) = unsafe { lib.get::<GlProcFn>(b"epoxy_get_proc_address\0") } {
                let func = *proc_fn;
                return Ok(CachedGlLoader {
                    _lib: lib,
                    proc_fn: func,
                });
            }
        }

        for lib_name in ["libEGL.so.1", "libGL.so.1"] {
            if let Ok(lib) = unsafe { libloading::Library::new(lib_name) } {
                let sym_name: &[u8] = if lib_name.contains("EGL") {
                    b"eglGetProcAddress\0"
                } else {
                    b"glXGetProcAddressARB\0"
                };
                if let Ok(proc_fn) = unsafe { lib.get::<GlProcFn>(sym_name) } {
                    let func = *proc_fn;
                    return Ok(CachedGlLoader {
                        _lib: lib,
                        proc_fn: func,
                    });
                }
            }
        }

        Err("Failed to locate libepoxy.so.0, libEGL.so.1, or libGL.so.1".to_string())
    });

    let loader = cached.as_ref().map_err(Clone::clone)?;
    let ctx = unsafe {
        glow::Context::from_loader_function(|name| {
            let Ok(cstr) = CString::new(name) else {
                return std::ptr::null();
            };
            (loader.proc_fn)(cstr.as_ptr())
        })
    };
    Ok(ctx)
}

unsafe fn compile_shader(
    gl: &glow::Context,
    shader_type: u32,
    source: &str,
) -> Result<glow::Shader, String> {
    let shader = gl.create_shader(shader_type)?;
    gl.shader_source(shader, source);
    gl.compile_shader(shader);
    if !gl.get_shader_compile_status(shader) {
        let log = gl.get_shader_info_log(shader);
        gl.delete_shader(shader);
        return Err(format!("GL shader compile error: {log}"));
    }
    Ok(shader)
}

unsafe fn create_2d_texture(gl: &glow::Context, unit: u32) -> Result<glow::Texture, String> {
    let tex = gl.create_texture()?;
    gl.active_texture(unit);
    gl.bind_texture(glow::TEXTURE_2D, Some(tex));
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
    Ok(tex)
}

unsafe fn create_3d_texture(gl: &glow::Context, unit: u32) -> Result<glow::Texture, String> {
    let tex = gl.create_texture()?;
    gl.active_texture(unit);
    gl.bind_texture(glow::TEXTURE_3D, Some(tex));
    gl.tex_parameter_i32(glow::TEXTURE_3D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
    gl.tex_parameter_i32(glow::TEXTURE_3D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
    gl.tex_parameter_i32(glow::TEXTURE_3D, glow::TEXTURE_WRAP_R, glow::CLAMP_TO_EDGE as i32);
    gl.tex_parameter_i32(glow::TEXTURE_3D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
    gl.tex_parameter_i32(glow::TEXTURE_3D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
    Ok(tex)
}

unsafe fn upload_rgba8_to_tex(
    gl: &glow::Context,
    tex: glow::Texture,
    unit: u32,
    width: u32,
    height: u32,
    rgba8: &[u8],
) {
    gl.active_texture(unit);
    gl.bind_texture(glow::TEXTURE_2D, Some(tex));
    gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
    gl.tex_image_2d(
        glow::TEXTURE_2D,
        0,
        glow::RGBA8 as i32,
        width as i32,
        height as i32,
        0,
        glow::RGBA,
        glow::UNSIGNED_BYTE,
        glow::PixelUnpackData::Slice(Some(rgba8)),
    );
}

unsafe fn upload_rgba16f_to_tex(
    gl: &glow::Context,
    tex: glow::Texture,
    unit: u32,
    width: u32,
    height: u32,
    rgba16f_bytes: &[u8],
) {
    gl.active_texture(unit);
    gl.bind_texture(glow::TEXTURE_2D, Some(tex));
    gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 2);
    gl.tex_image_2d(
        glow::TEXTURE_2D,
        0,
        glow::RGBA16F as i32,
        width as i32,
        height as i32,
        0,
        glow::RGBA,
        glow::HALF_FLOAT,
        glow::PixelUnpackData::Slice(Some(rgba16f_bytes)),
    );
}

unsafe fn upload_identity_3d_lut(gl: &glow::Context, tex: glow::Texture, unit: u32) {
    let mut bytes = Vec::with_capacity(8 * 4 * 2);
    for b in 0..2 {
        for g in 0..2 {
            for r in 0..2 {
                let vals = [r as f32, g as f32, b as f32, 1.0f32];
                for v in vals {
                    bytes.extend_from_slice(&f32_to_f16(v).to_le_bytes());
                }
            }
        }
    }
    gl.active_texture(unit);
    gl.bind_texture(glow::TEXTURE_3D, Some(tex));
    gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 2);
    gl.tex_image_3d(
        glow::TEXTURE_3D,
        0,
        glow::RGBA16F as i32,
        2,
        2,
        2,
        0,
        glow::RGBA,
        glow::HALF_FLOAT,
        glow::PixelUnpackData::Slice(Some(&bytes)),
    );
}

fn identity_curve_256x1() -> Vec<u8> {
    let mut bytes = Vec::with_capacity(256 * 8);
    let one = f32_to_f16(1.0).to_le_bytes();
    for i in 0..256 {
        let h = f32_to_f16(i as f32 / 255.0).to_le_bytes();
        bytes.extend_from_slice(&h);
        bytes.extend_from_slice(&h);
        bytes.extend_from_slice(&h);
        bytes.extend_from_slice(&one);
    }
    bytes
}
