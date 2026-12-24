//! GPU desaturation for value checks. Works on the textures and pixels already in VRAM, so
//! toggling grayscale is instant and costs no extra texture memory.
//!
//! Colours are reduced to their relative luminance (Rec. 709, computed in linear light) and
//! re-encoded to sRGB, so the greys match how light or dark the colour actually is.

use eframe::egui::epaint::{Mesh, Vertex};
use eframe::egui::{self, Color32, Painter, Pos2, Rect, TextureId};
use eframe::egui_glow::{CallbackFn, ShaderVersion};
use eframe::glow::{self, HasContext as _};
use std::sync::Arc;

#[derive(Clone, Copy)]
pub struct GrayPass {
    program: glow::Program,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    copy_tex: glow::Texture,
    /// egui uploads sRGB textures when the driver supports them; those sample as linear values.
    linear_textures: bool,
}

const VERT: &str = r#"
#if NEW_IFACE
    in vec2 a_pos; in vec2 a_uv; in float a_cover; out vec2 v_uv; out float v_cover;
#else
    attribute vec2 a_pos; attribute vec2 a_uv; attribute float a_cover; varying vec2 v_uv; varying float v_cover;
#endif
void main() { v_uv = a_uv; v_cover = a_cover; gl_Position = vec4(a_pos, 0.0, 1.0); }
"#;

const FRAG: &str = r#"
#ifdef GL_ES
    precision highp float;
#endif
uniform sampler2D u_tex;
uniform float u_linear;
uniform float u_opaque;
uniform float u_alpha;
#if NEW_IFACE
    in vec2 v_uv; in float v_cover; out vec4 o_col;
    #define SAMPLE texture
#else
    varying vec2 v_uv; varying float v_cover;
    #define o_col gl_FragColor
    #define SAMPLE texture2D
#endif
vec3 to_gamma(vec3 c) { return mix(1.055 * pow(c, vec3(1.0 / 2.4)) - 0.055, c * 12.92, vec3(lessThan(c, vec3(0.0031308)))); }
vec3 to_linear(vec3 c) { return mix(pow((c + 0.055) / 1.055, vec3(2.4)), c / 12.92, vec3(lessThan(c, vec3(0.04045)))); }
void main() {
    vec4 t = SAMPLE(u_tex, v_uv);
    float a = mix(t.a, 1.0, u_opaque);
    vec3 g = mix(t.rgb, to_gamma(t.rgb), u_linear);      // premultiplied, gamma space
    vec3 straight = clamp(g / max(a, 0.0001), 0.0, 1.0);
    float y = dot(to_linear(straight), vec3(0.2126, 0.7152, 0.0722));
    float v = to_gamma(vec3(y)).r;
    o_col = vec4(vec3(v) * a, a) * u_alpha * v_cover;
}
"#;

impl GrayPass {
    pub fn new(gl: &glow::Context) -> Result<Self, String> {
        let version = ShaderVersion::get(gl);
        let header = format!(
            "{}\n#define NEW_IFACE {}\n",
            version.version_declaration(),
            version.is_new_shader_interface() as i32
        );
        let linear_textures = version == ShaderVersion::Es300
            || gl.supported_extensions().iter().any(|e| e.contains("sRGB"));
        unsafe {
            let program = gl.create_program()?;
            let mut shaders = Vec::new();
            for (kind, src) in [(glow::VERTEX_SHADER, VERT), (glow::FRAGMENT_SHADER, FRAG)] {
                let s = gl.create_shader(kind)?;
                gl.shader_source(s, &format!("{header}{src}"));
                gl.compile_shader(s);
                if !gl.get_shader_compile_status(s) {
                    return Err(gl.get_shader_info_log(s));
                }
                gl.attach_shader(program, s);
                shaders.push(s);
            }
            gl.bind_attrib_location(program, 0, "a_pos");
            gl.bind_attrib_location(program, 1, "a_uv");
            gl.bind_attrib_location(program, 2, "a_cover");
            gl.link_program(program);
            if !gl.get_program_link_status(program) {
                return Err(gl.get_program_info_log(program));
            }
            for s in shaders {
                gl.detach_shader(program, s);
                gl.delete_shader(s);
            }
            let vao = gl.create_vertex_array()?;
            let vbo = gl.create_buffer()?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 20, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 20, 8);
            gl.enable_vertex_attrib_array(2);
            gl.vertex_attrib_pointer_f32(2, 1, glow::FLOAT, false, 20, 16);
            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);

            let copy_tex = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(copy_tex));
            for (k, v) in [
                (glow::TEXTURE_MIN_FILTER, glow::NEAREST),
                (glow::TEXTURE_MAG_FILTER, glow::NEAREST),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
            }
            gl.bind_texture(glow::TEXTURE_2D, None);
            Ok(Self { program, vao, vbo, copy_tex, linear_textures })
        }
    }

    /// `v`: triangles, each corner as position, texture coordinate and coverage.
    unsafe fn draw(&self, gl: &glow::Context, tex: glow::Texture, linear: bool, opaque: bool, alpha: f32, v: &[[f32; 5]]) {
        let f = |b: bool| if b { 1.0 } else { 0.0 };
        let bytes: Vec<u8> = v.iter().flatten().flat_map(|x| x.to_ne_bytes()).collect();
        gl.use_program(Some(self.program));
        gl.uniform_1_i32(gl.get_uniform_location(self.program, "u_tex").as_ref(), 0);
        gl.uniform_1_f32(gl.get_uniform_location(self.program, "u_linear").as_ref(), f(linear));
        gl.uniform_1_f32(gl.get_uniform_location(self.program, "u_opaque").as_ref(), f(opaque));
        gl.uniform_1_f32(gl.get_uniform_location(self.program, "u_alpha").as_ref(), alpha);
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        gl.bind_vertex_array(Some(self.vao));
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes, glow::STREAM_DRAW);
        gl.draw_arrays(glow::TRIANGLES, 0, v.len() as i32);
        gl.bind_vertex_array(None);
        gl.bind_buffer(glow::ARRAY_BUFFER, None);
    }

    /// Paint a texture quad in grayscale. `view` is the area the callback maps to (the canvas).
    pub fn quad(&self, p: &Painter, view: Rect, tex: TextureId, pts: [Pos2; 4], uvs: [Pos2; 4], alpha: f32) {
        let mut m = Mesh::with_texture(tex);
        m.vertices = (0..4).map(|i| Vertex { pos: pts[i], uv: uvs[i], color: Color32::WHITE }).collect();
        m.indices = vec![0, 1, 2, 0, 2, 3];
        self.mesh(p, view, m, alpha);
    }

    /// Paint a textured mesh in grayscale. Of the vertex colours only the opacity counts.
    pub fn mesh(&self, p: &Painter, view: Rect, m: Mesh, alpha: f32) {
        let this = *self;
        p.add(egui::PaintCallback {
            rect: view,
            callback: Arc::new(CallbackFn::new(move |_info, painter| {
                let Some(native) = painter.texture(m.texture_id) else { return };
                let corner = |&i: &u32| {
                    let v = &m.vertices[i as usize];
                    let at = (v.pos - view.min) / view.size() * 2.0;
                    [at.x - 1.0, 1.0 - at.y, v.uv.x, v.uv.y, v.color.a() as f32 / 255.0]
                };
                let v: Vec<_> = m.indices.iter().map(corner).collect();
                unsafe { this.draw(painter.gl(), native, this.linear_textures, false, alpha, &v) }
            })),
        });
    }

    /// Desaturate everything painted so far inside `area`, whatever it is.
    pub fn area(&self, p: &Painter, area: Rect) {
        let this = *self;
        p.add(egui::PaintCallback {
            rect: area,
            callback: Arc::new(CallbackFn::new(move |info, painter| {
                let vp = info.viewport_in_pixels();
                if vp.width_px <= 0 || vp.height_px <= 0 {
                    return;
                }
                let gl = painter.gl();
                unsafe {
                    gl.active_texture(glow::TEXTURE0);
                    gl.bind_texture(glow::TEXTURE_2D, Some(this.copy_tex));
                    gl.copy_tex_image_2d(
                        glow::TEXTURE_2D, 0, glow::RGB8,
                        vp.left_px, vp.from_bottom_px, vp.width_px, vp.height_px, 0,
                    );
                    let v = |x: f32, y: f32| [x * 2.0 - 1.0, y * 2.0 - 1.0, x, y, 1.0];
                    let (a, b, c, d) = (v(0.0, 0.0), v(1.0, 0.0), v(1.0, 1.0), v(0.0, 1.0));
                    this.draw(gl, this.copy_tex, false, true, 1.0, &[a, b, c, a, c, d]);
                }
            })),
        });
    }
}

/// Perceived value of a colour, matching the shader above.
pub fn value_of(rgb: [u8; 3]) -> f32 {
    let lin = |u: u8| {
        let c = u as f32 / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    let y = 0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2]);
    if y <= 0.0031308 { y * 12.92 } else { 1.055 * y.powf(1.0 / 2.4) - 0.055 }
}
