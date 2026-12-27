//! 2D layer: text, panels, icons and the minimap, batched into one draw.

use super::gpu::*;
use super::models::Id;
use bytemuck::{Pod, Zeroable};
use std::collections::HashMap;
use wgpu::*;

#[derive(Copy, Clone, PartialEq, Eq, Hash)]
pub enum Font {
    Title,
    Body,
    Bold,
}
pub type Rgba = [f32; 4];
pub const fn rgb(c: u32) -> Rgba {
    [((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0, 1.0]
}
pub const fn fade(c: Rgba, a: f32) -> Rgba {
    [c[0], c[1], c[2], a]
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct R {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl R {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> R {
        R { x, y, w, h }
    }
    pub fn has(&self, p: [f32; 2]) -> bool {
        p[0] >= self.x && p[1] >= self.y && p[0] < self.x + self.w && p[1] < self.y + self.h
    }
    pub fn inset(&self, n: f32) -> R {
        R::new(self.x + n, self.y + n, self.w - 2.0 * n, self.h - 2.0 * n)
    }
    pub fn mid(&self) -> [f32; 2] {
        [self.x + self.w / 2.0, self.y + self.h / 2.0]
    }
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct Vtx {
    pos: [f32; 2],
    uv: [f32; 2],
    col: [f32; 4],
    col2: [f32; 4],
    half: [f32; 2],
    par: [f32; 2],
    kind: u32,
}
const ATTR: [VertexAttribute; 7] = vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Float32x4, 4 => Float32x2, 5 => Float32x2, 6 => Uint32];

struct Glyph {
    uv: [f32; 4],
    size: [f32; 2],
    off: [f32; 2],
    adv: f32,
}
const ATLAS: u32 = 2048;

/// The body face defaults to old-style figures, where 0 reads as a letter. Counters use
/// its lining set, which this font keeps at consecutive glyph ids.
fn glyph_id(font: &fontdue::Font, f: Font, c: char) -> u16 {
    const LINING_ZERO: u16 = 1686;
    match c.to_digit(10) {
        Some(d) if f != Font::Title => LINING_ZERO + d as u16,
        _ => font.lookup_glyph_index(c),
    }
}
/// A little extra air between words at interface sizes.
fn gap(c: char, size: f32) -> f32 {
    if c == ' ' { size * 0.05 } else { 0.0 }
}

pub struct Ui {
    fonts: [fontdue::Font; 3],
    glyphs: HashMap<(Font, char, u16), Glyph>,
    atlas: Texture,
    pen: (u32, u32, u32),
    v: Vec<Vtx>,
    vbuf: Buffer,
    vcap: usize,
    uni: Buffer,
    layout: BindGroupLayout,
    group: Option<BindGroup>,
    pipe: RenderPipeline,
    samp: Sampler,
    icons: Texture,
    cells: HashMap<Id, [f32; 4]>,
    mini: Texture,
    /// Pixels per design unit; layouts are authored for a 1080-line screen.
    pub scale: f32,
    pub size: [f32; 2],
}

impl Ui {
    pub fn new(g: &Gpu, icons: Texture, cells: HashMap<Id, [f32; 4]>) -> Ui {
        let load = |b: &[u8]| fontdue::Font::from_bytes(b, fontdue::FontSettings { scale: 64.0, ..Default::default() }).expect("bundled font");
        let fonts = [
            load(include_bytes!("../../../../assets/fonts/marcellus_Marcellus-Regular.ttf")),
            load(include_bytes!("../../../../assets/fonts/alegreyasans_AlegreyaSans-Medium.ttf")),
            load(include_bytes!("../../../../assets/fonts/alegreyasans_AlegreyaSans-Bold.ttf")),
        ];
        let layout = g.layout("ui", &[(VF, uniform()), (FS, samp()), (FS, tex(true)), (FS, tex(true)), (FS, tex(true))]);
        let sh = g.shader("ui", &[include_str!("../shaders/ui.wgsl")], false);
        let pipe = g.device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("ui"),
            layout: Some(&g.pipe_layout(&[&layout])),
            vertex: VertexState { module: &sh, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[Some(VertexBufferLayout { array_stride: size_of::<Vtx>() as u64, step_mode: VertexStepMode::Vertex, attributes: &ATTR })] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(FragmentState { module: &sh, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(ColorTargetState { format: g.out, blend: Some(BlendState::ALPHA_BLENDING), write_mask: ColorWrites::ALL })] }),
            multiview_mask: None,
            cache: None,
        });
        let us = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
        Ui {
            fonts, glyphs: HashMap::new(), atlas: g.texture("glyphs", ATLAS, ATLAS, TextureFormat::R8Unorm, us, 1, 1), pen: (1, 1, 0),
            v: Vec::new(), vbuf: g.buffer("ui verts", 1 << 20, BufferUsages::VERTEX), vcap: (1 << 20) / size_of::<Vtx>(),
            uni: g.buffer("ui", 16, BufferUsages::UNIFORM), layout, group: None, pipe,
            samp: g.device.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, ..Default::default() }),
            icons, cells, mini: g.texture("minimap", 1, 1, TextureFormat::Rgba8Unorm, us, 1, 1), scale: 1.0, size: [1920.0, 1080.0],
        }
    }
    /// Start a frame. `size` is in pixels; all drawing is in design units.
    pub fn begin(&mut self, w: u32, h: u32, zoom: f32) {
        self.v.clear();
        self.scale = (h as f32 / 1080.0).max(0.5) * zoom;
        self.size = [w as f32 / self.scale, h as f32 / self.scale];
    }
    /// Forget what was to be drawn this frame.
    pub fn wipe(&mut self) {
        self.v.clear();
    }
    pub fn set_minimap(&mut self, g: &Gpu, n: u32, rgba: &[u8]) {
        if self.mini.width() != n {
            self.mini = g.texture("minimap", n, n, TextureFormat::Rgba8Unorm, TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST, 1, 1);
            self.group = None;
        }
        g.upload(&self.mini, 0, rgba, n, n, 4);
    }

    fn quad(&mut self, r: R, uv: [f32; 4], c: Rgba, c2: Rgba, half: [f32; 2], par: [f32; 2], kind: u32) {
        let s = self.scale;
        let (x0, y0, x1, y1) = (r.x * s, r.y * s, (r.x + r.w) * s, (r.y + r.h) * s);
        let q = |x, y, u, v| Vtx { pos: [x, y], uv: [u, v], col: c, col2: c2, half, par, kind };
        let (a, b, d, e) = (q(x0, y0, uv[0], uv[1]), q(x1, y0, uv[2], uv[1]), q(x0, y1, uv[0], uv[3]), q(x1, y1, uv[2], uv[3]));
        self.v.extend([a, d, b, b, d, e]);
    }
    pub fn frame(&mut self, r: R, c: Rgba, border: Rgba, radius: f32, width: f32) {
        let s = self.scale;
        let h = [r.w * s / 2.0, r.h * s / 2.0];
        self.quad(r, [-h[0], -h[1], h[0], h[1]], c, border, h, [radius * s, width * s], 0);
    }
    pub fn fill(&mut self, r: R, c: Rgba, radius: f32) {
        self.frame(r, c, c, radius, 0.0);
    }
    pub fn gradient(&mut self, r: R, top: Rgba, bottom: Rgba) {
        let h = [r.w / 2.0, r.h / 2.0];
        self.quad(r, [-h[0], -h[1], h[0], h[1]], top, bottom, h, [0.0; 2], 5);
    }
    /// Painted band used to trim panels.
    pub fn band(&mut self, r: R, ground: Rgba, paint: Rgba) {
        let h = [r.w / 2.0, r.h / 2.0];
        self.quad(r, [-h[0], -h[1], h[0], h[1]], ground, paint, h, [r.h, 0.0], 4);
    }
    pub fn icon(&mut self, id: Id, r: R, tint: Rgba) {
        if let Some(uv) = self.cells.get(&id).copied() {
            self.quad(r, uv, tint, tint, [0.0; 2], [0.0; 2], 2);
        }
    }
    /// Minimap turned by `yaw` about its centre.
    pub fn minimap(&mut self, mid: [f32; 2], side: f32, yaw: f32) {
        let s = self.scale;
        let (sn, cs) = yaw.sin_cos();
        let q = |u: f32, v: f32| {
            let (x, y) = ((u - 0.5) * side, (v - 0.5) * side);
            Vtx { pos: [(mid[0] + x * cs - y * sn) * s, (mid[1] + x * sn + y * cs) * s], uv: [u, v], col: [1.0; 4], col2: [1.0; 4], half: [0.0; 2], par: [0.0; 2], kind: 3 }
        };
        let (a, b, d, e) = (q(0., 0.), q(1., 0.), q(0., 1.), q(1., 1.));
        self.v.extend([a, d, b, b, d, e]);
    }
    pub fn line(&mut self, a: [f32; 2], b: [f32; 2], w: f32, c: Rgba) {
        let s = self.scale;
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = (dx * dx + dy * dy).sqrt().max(1e-4);
        // One pixel wider than asked, so the edge has room to fade.
        let e = w * s / 2.0 + 1.0;
        let (nx, ny) = (-dy / l * e, dx / l * e);
        let q = |p: [f32; 2], k: f32| Vtx { pos: [p[0] * s + nx * k, p[1] * s + ny * k], uv: [0.0, e * k], col: c, col2: c, half: [0.0; 2], par: [w * s / 2.0, 0.0], kind: 6 };
        self.v.extend([q(a, 1.0), q(a, -1.0), q(b, 1.0), q(b, 1.0), q(a, -1.0), q(b, -1.0)]);
    }

    fn glyph(&mut self, g: &Gpu, f: Font, c: char, px: u16) {
        if self.glyphs.contains_key(&(f, c, px)) {
            return;
        }
        let (m, bits) = self.fonts[f as usize].rasterize_indexed(glyph_id(&self.fonts[f as usize], f, c), px as f32);
        let (w, h) = (m.width as u32, m.height as u32);
        if self.pen.0 + w + 1 > ATLAS {
            self.pen = (1, self.pen.1 + self.pen.2 + 1, 0);
        }
        if self.pen.1 + h + 1 > ATLAS {
            // Full: start over. Glyphs in use are redrawn on demand next frame.
            self.glyphs.clear();
            self.pen = (1, 1, 0);
        }
        let (x, y) = (self.pen.0, self.pen.1);
        if w > 0 && h > 0 {
            g.queue.write_texture(
                TexelCopyTextureInfo { texture: &self.atlas, mip_level: 0, origin: Origin3d { x, y, z: 0 }, aspect: TextureAspect::All },
                &bits,
                TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w), rows_per_image: Some(h) },
                Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            );
        }
        let a = ATLAS as f32;
        self.glyphs.insert((f, c, px), Glyph {
            uv: [x as f32 / a, y as f32 / a, (x + w) as f32 / a, (y + h) as f32 / a],
            size: [w as f32, h as f32],
            off: [m.xmin as f32, -(m.ymin as f32) - h as f32],
            adv: m.advance_width + gap(c, px as f32),
        });
        self.pen.0 += w + 1;
        self.pen.2 = self.pen.2.max(h);
    }
    pub fn width(&self, f: Font, size: f32, t: &str) -> f32 {
        let font = &self.fonts[f as usize];
        t.chars().map(|c| font.metrics_indexed(glyph_id(font, f, c), size).advance_width + gap(c, size)).sum()
    }
    /// Text with its top-left at (x, y). Returns the width.
    pub fn text(&mut self, g: &Gpu, f: Font, size: f32, x: f32, y: f32, c: Rgba, t: &str) -> f32 {
        let px = (size * self.scale).round().max(6.0) as u16;
        let asc = self.fonts[f as usize].horizontal_line_metrics(px as f32).map(|m| m.ascent).unwrap_or(px as f32 * 0.8);
        let (mut cx, base) = ((x * self.scale).round(), (y * self.scale + asc).round());
        let start = cx;
        for ch in t.chars() {
            self.glyph(g, f, ch, px);
            let gl = &self.glyphs[&(f, ch, px)];
            let (uv, sz, off, adv) = (gl.uv, gl.size, gl.off, gl.adv);
            if sz[0] > 0.0 {
                let s = self.scale;
                let r = R::new((cx + off[0]).round() / s, (base + off[1]).round() / s, sz[0] / s, sz[1] / s);
                self.quad(r, uv, c, c, [0.0; 2], [0.0; 2], 1);
            }
            cx += adv;
        }
        (cx - start) / self.scale
    }
    pub fn center(&mut self, g: &Gpu, f: Font, size: f32, x: f32, y: f32, c: Rgba, t: &str) {
        let w = self.width(f, size, t);
        self.text(g, f, size, x - w / 2.0, y, c, t);
    }
    pub fn right(&mut self, g: &Gpu, f: Font, size: f32, x: f32, y: f32, c: Rgba, t: &str) {
        let w = self.width(f, size, t);
        self.text(g, f, size, x - w, y, c, t);
    }
    /// Break text to a width.
    pub fn wrap(&self, f: Font, size: f32, w: f32, t: &str) -> Vec<String> {
        let mut out = vec![String::new()];
        for word in t.split_whitespace() {
            let cur = out.last().unwrap();
            let next = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
            if self.width(f, size, &next) > w && !cur.is_empty() {
                out.push(word.to_string());
            } else {
                *out.last_mut().unwrap() = next;
            }
        }
        out
    }

    pub fn draw(&mut self, g: &Gpu, enc: &mut CommandEncoder, out: &TextureView, time: f32) {
        if self.v.is_empty() {
            return;
        }
        if self.v.len() > self.vcap {
            self.vcap = self.v.len().next_power_of_two();
            self.vbuf = g.buffer("ui verts", (self.vcap * size_of::<Vtx>()) as u64, BufferUsages::VERTEX);
        }
        g.queue.write_buffer(&self.vbuf, 0, bytemuck::cast_slice(&self.v));
        g.queue.write_buffer(&self.uni, 0, bytemuck::cast_slice(&[self.size[0] * self.scale, self.size[1] * self.scale, time, 0.0]));
        if self.group.is_none() {
            let tv = |t: &Texture| view(t);
            let (a, b, c) = (tv(&self.atlas), tv(&self.icons), tv(&self.mini));
            self.group = Some(g.bind("ui", &self.layout, vec![self.uni.as_entire_binding(), BindingResource::Sampler(&self.samp), BindingResource::TextureView(&a), BindingResource::TextureView(&b), BindingResource::TextureView(&c)]));
        }
        let mut p = enc.begin_render_pass(&RenderPassDescriptor {
            label: Some("ui"),
            color_attachments: &[Some(RenderPassColorAttachment { view: out, depth_slice: None, resolve_target: None, ops: Operations { load: LoadOp::Load, store: StoreOp::Store } })],
            ..Default::default()
        });
        p.set_pipeline(&self.pipe);
        p.set_bind_group(0, self.group.as_ref().unwrap(), &[]);
        p.set_vertex_buffer(0, self.vbuf.slice(..));
        p.draw(0..self.v.len() as u32, 0..1);
    }
}
