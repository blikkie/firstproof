use std::ffi::{c_char, c_void, CString};
use std::sync::OnceLock;

use firstproof_engine::f32_to_f16;
use glow::HasContext;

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

pub(crate) unsafe fn compile_shader(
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

pub(crate) unsafe fn create_2d_texture(
    gl: &glow::Context,
    unit: u32,
) -> Result<glow::Texture, String> {
    let tex = gl.create_texture()?;
    gl.active_texture(unit);
    gl.bind_texture(glow::TEXTURE_2D, Some(tex));
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
    Ok(tex)
}

pub(crate) unsafe fn create_3d_texture(
    gl: &glow::Context,
    unit: u32,
) -> Result<glow::Texture, String> {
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

pub(crate) unsafe fn upload_rgba8_to_tex(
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

pub(crate) unsafe fn upload_rgba16f_to_tex(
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

pub(crate) unsafe fn upload_identity_3d_lut(gl: &glow::Context, tex: glow::Texture, unit: u32) {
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

pub(crate) fn identity_curve_256x1() -> Vec<u8> {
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
