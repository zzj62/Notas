use eframe::{
    egui::*,
    egui_glow::CallbackFn,
    glow::{self, HasContext},
};
use std::sync::Arc;
thread_local! {static CAPACITY:std::cell::Cell<(i32,i32)>=const{std::cell::Cell::new((1024,1024))};}
#[derive(Clone, Copy)]
pub struct Blur(glow::Program, glow::VertexArray, glow::Texture);
impl Blur {
    pub fn init(g: &glow::Context) -> Option<Self> {
        unsafe {
            CAPACITY.set((1024, 1024));
            let p = g.create_program().ok()?;
            for (ty, src) in [
                (
                    glow::VERTEX_SHADER,
                    r#"#version 330
out vec2 uv;
void main(){uv=vec2((gl_VertexID<<1)&2,gl_VertexID&2);gl_Position=vec4(uv*2.-1.,0.,1.);}"#,
                ),
                (
                    glow::FRAGMENT_SHADER,
                    r#"#version 330
in vec2 uv;out vec4 outColor;uniform sampler2D src;uniform vec2 size;uniform float menu;
void main(){
vec2 sz=size;vec2 q=(uv-.5)*sz;
if(menu<0.){
    float radius=-menu;
    vec2 delta=max(abs(q)-0.5*sz+radius,vec2(0.));
    float coverage=clamp(radius+0.5-length(delta),0.,1.);
    outColor=vec4(coverage);return;
}
if(menu>0.){
float radius=14.*menu;
vec2 corner=abs(q)-sz*.5+radius;
if(length(max(corner,vec2(0)))>radius)discard;
vec3 c=vec3(0.);
vec2 sampleDir=vec2(1.,0.);
for(int i=0;i<49;++i){
c+=texture(src,clamp(uv*sz+sampleDir*sqrt(float(i))*3.6*menu,vec2(.5),sz-.5)/vec2(textureSize(src,0))).rgb;
sampleDir=mat2(-.73737,.67549,-.67549,-.73737)*sampleDir;
}
outColor=vec4(c/49.,1.);return;
}
float r=sz.y*.5;vec2 d=q-vec2(clamp(q.x,r-sz.x*.5,sz.x*.5-r),0.);
float edge=length(d)/r;if(edge>1.)discard;
vec2 center=uv-.15*pow(edge,4.)*d/sz;
vec3 color=vec3(0.);
for(int x=-2;x<=2;++x)for(int y=-2;y<=2;++y)color+=texture(src,clamp(center*sz+vec2(x,y)*r*.17,vec2(.5),sz-.5)/vec2(textureSize(src,0))).rgb;
outColor=vec4(color/25.,1.);}"#,
                ),
            ] {
                let sh = g.create_shader(ty).ok()?;
                g.shader_source(sh, src);
                g.compile_shader(sh);
                if !g.get_shader_compile_status(sh) {
                    return None;
                }
                g.attach_shader(p, sh);
                g.delete_shader(sh);
            }
            g.link_program(p);
            if !g.get_program_link_status(p) {
                return None;
            }
            let tex = g.create_texture().ok()?;
            g.bind_texture(glow::TEXTURE_2D, Some(tex));
            // All four toolbar islands reuse one texture. No reallocations on scroll.
            g.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                1024,
                1024,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );
            for (k, v) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                g.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32)
            }
            Some(Self(p, g.create_vertex_array().ok()?, tex))
        }
    }
    // Last pass: multiply premultiplied RGBA by the coverage of the arc.
    // Scissoring avoids a framebuffer copy or a full-window shader pass.
    pub fn round_window(self, ctx: &Context, radius: f32) {
        ctx.debug_painter().add(PaintCallback {
            rect: ctx.screen_rect(),
            callback: Arc::new(CallbackFn::new(move |info, painter| unsafe {
                let g = painter.gl();
                let v = info.viewport_in_pixels();
                let (w, h) = (v.width_px, v.height_px);
                let r = radius as i32;
                if w < 2 * r || h < 2 * r {
                    return;
                }
                g.use_program(Some(self.0));
                g.uniform_2_f32(
                    g.get_uniform_location(self.0, "size").as_ref(),
                    w as f32,
                    h as f32,
                );
                g.uniform_1_f32(g.get_uniform_location(self.0, "menu").as_ref(), -radius);
                g.bind_vertex_array(Some(self.1));
                g.blend_func(glow::ZERO, glow::SRC_ALPHA);
                for x in [0, w - r] {
                    for y in [0, h - r] {
                        g.scissor(v.left_px + x, v.from_bottom_px + y, r, r);
                        g.draw_arrays(glow::TRIANGLES, 0, 3);
                    }
                }
                g.scissor(v.left_px, v.from_bottom_px, w, h);
                g.blend_func_separate(
                    glow::ONE,
                    glow::ONE_MINUS_SRC_ALPHA,
                    glow::ONE_MINUS_DST_ALPHA,
                    glow::ONE,
                );
            })),
        });
    }
    pub fn paint(self, ui: &Ui, rect: Rect) {
        ui.painter().add(self.callback(rect, false));
    }
    pub fn callback(self, rect: Rect, menu: bool) -> PaintCallback {
        PaintCallback {
            rect,
            callback: Arc::new(CallbackFn::new(move |info, painter| unsafe {
                let g = painter.gl();
                let v = info.viewport_in_pixels();
                g.active_texture(glow::TEXTURE0);
                g.bind_texture(glow::TEXTURE_2D, Some(self.2));
                if v.width_px > 4096 || v.height_px > 4096 || v.width_px <= 0 || v.height_px <= 0 {
                    return;
                }
                let (w, h) = CAPACITY.get();
                if v.width_px > w || v.height_px > h {
                    let w = w.max(v.width_px);
                    let h = h.max(v.height_px);
                    g.tex_image_2d(
                        glow::TEXTURE_2D,
                        0,
                        glow::RGBA8 as i32,
                        w,
                        h,
                        0,
                        glow::RGBA,
                        glow::UNSIGNED_BYTE,
                        glow::PixelUnpackData::Slice(None),
                    );
                    CAPACITY.set((w, h));
                }
                g.copy_tex_sub_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    0,
                    0,
                    v.left_px,
                    v.from_bottom_px,
                    v.width_px,
                    v.height_px,
                );
                g.use_program(Some(self.0));
                g.uniform_2_f32(
                    g.get_uniform_location(self.0, "size").as_ref(),
                    v.width_px as f32,
                    v.height_px as f32,
                );
                g.uniform_1_f32(
                    g.get_uniform_location(self.0, "menu").as_ref(),
                    if menu { info.pixels_per_point } else { 0. },
                );
                g.bind_vertex_array(Some(self.1));
                g.draw_arrays(glow::TRIANGLES, 0, 3);
            })),
        }
    }
}
