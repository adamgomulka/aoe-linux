//! The 3D renderer.
//!
//! Frame: GPU culling -> depth/normal prepass -> ray-traced sun and ambient visibility
//! (or a shadow map) -> 4x MSAA forward pass -> bloom -> tone map. The CPU uploads
//! instances and issues one indirect multi-draw for every model in the scene.

use super::gpu::*;
use super::mesh::{Model, Vertex};
use super::models::{self, Id};
use bytemuck::{Pod, Zeroable};
use cc_sim::{Map, Terrain};
use glam::{Mat3, Mat4, Vec2, Vec3, Vec4, vec2, vec3};
use std::collections::HashMap;
use wgpu::*;

pub const WATER: f32 = -0.30;
const HDR: TextureFormat = TextureFormat::Rgba16Float;
const DEPTH: TextureFormat = TextureFormat::Depth32Float;
const NORMAL: TextureFormat = TextureFormat::Rgba8Unorm;
const SHADOW: u32 = 4096;
const MAX_INST: usize = 65_536;
const MAX_DYN: usize = 6_000;
const MAX_TLAS_STATIC: u32 = 40_000;
const MAX_TLAS_DYN: u32 = 4_096;
const MAX_DECAL: usize = 1024;
const MAX_PART: usize = 8192;
const BLOOM: u32 = 6;
/// Pixels of land that the graphics of an M1 fill in time: a quarter of the screen of a 24-inch iMac.
const MODEST: f32 = 2240.0 * 1260.0;
pub const ICON: u32 = 160;
pub const ICON_COLS: u32 = 12;
pub const PASSES: [&str; 6] = ["cull", "prepass", "trace", "denoise", "scene", "post"];

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable, Debug)]
pub struct Inst {
    pub pos: [f32; 3],
    pub yaw: f32,
    pub mesh: u32,
    pub flags: u32,
    pub phase: f32,
    pub scale: f32,
    pub progress: f32,
    pub tint: u32,
    pub pitch: f32,
    pub fade: f32,
}
impl Default for Inst {
    fn default() -> Self {
        Inst { pos: [0.0; 3], yaw: 0.0, mesh: 0, flags: 7, phase: 0.0, scale: 1.0, progress: 1.0, tint: 0xff7f7f7f, pitch: 0.0, fade: 1.0 }
    }
}
#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct Decal {
    pub pos: [f32; 2],
    pub size: [f32; 2],
    pub color: [f32; 4],
    pub kind: u32,
    pub a: f32,
    pub b: f32,
    pub c: f32,
}
#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct Particle {
    pub pos: [f32; 3],
    pub born: f32,
    pub vel: [f32; 3],
    pub life: f32,
    pub color: [f32; 4],
    pub size: f32,
    pub grow: f32,
    pub drag: f32,
    pub fall: f32,
}
#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct MeshInfo {
    first_index: u32,
    index_count: u32,
    base_vertex: u32,
    slot: u32,
    radius: f32,
    height: f32,
    max_dist: f32,
    kind: u32,
    pivots: [[f32; 4]; 16],
}
#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct Args {
    index_count: u32,
    instance_count: u32,
    first_index: u32,
    base_vertex: i32,
    first_instance: u32,
}
#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct Globals {
    vp: Mat4,
    inv_vp: Mat4,
    sun_vp: Mat4,
    planes: [Vec4; 6],
    cam: Vec4,
    sun: Vec4,
    map: Vec4,
    screen: Vec4,
    mood: Vec4,
    fate: Vec4,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Shadows {
    Off,
    Map,
    Traced,
}

#[derive(Copy, Clone, Debug)]
pub struct Camera {
    pub at: Vec3,
    pub dist: f32,
    pub yaw: f32,
    pub pitch: f32,
}
impl Camera {
    pub const FOV: f32 = 0.60;
    pub fn eye(&self) -> Vec3 {
        let (sp, cp) = self.pitch.sin_cos();
        let (sy, cy) = self.yaw.sin_cos();
        self.at + vec3(sy * cp, sp, cy * cp) * self.dist
    }
    pub fn vp(&self, aspect: f32) -> Mat4 {
        // Reversed depth keeps precision even across a whole 4K view.
        perspective(Self::FOV, aspect, 0.5) * look_to(self.eye(), self.at - self.eye())
    }
}

/// Right-handed view looking along `dir`.
fn look_to(eye: Vec3, dir: Vec3) -> Mat4 {
    let f = dir.normalize();
    let s = f.cross(Vec3::Y).normalize();
    let u = s.cross(f);
    Mat4::from_cols(
        Vec4::new(s.x, u.x, -f.x, 0.0),
        Vec4::new(s.y, u.y, -f.y, 0.0),
        Vec4::new(s.z, u.z, -f.z, 0.0),
        Vec4::new(-s.dot(eye), -u.dot(eye), f.dot(eye), 1.0),
    )
}
/// Infinite perspective with depth 1 at `near`, falling to 0 at the horizon.
fn perspective(fov: f32, aspect: f32, near: f32) -> Mat4 {
    let f = 1.0 / (fov * 0.5).tan();
    Mat4::from_cols(Vec4::new(f / aspect, 0.0, 0.0, 0.0), Vec4::new(0.0, f, 0.0, 0.0), Vec4::new(0.0, 0.0, 0.0, -1.0), Vec4::new(0.0, 0.0, near, 0.0))
}
/// Orthographic box, x/y/distance ranges, with depth 1 at the near side.
fn ortho(x: [f32; 2], y: [f32; 2], z: [f32; 2]) -> Mat4 {
    let (w, h, d) = (x[1] - x[0], y[1] - y[0], z[1] - z[0]);
    Mat4::from_cols(
        Vec4::new(2.0 / w, 0.0, 0.0, 0.0),
        Vec4::new(0.0, 2.0 / h, 0.0, 0.0),
        Vec4::new(0.0, 0.0, 1.0 / d, 0.0),
        Vec4::new(-(x[0] + x[1]) / w, -(y[0] + y[1]) / h, z[1] / d, 1.0),
    )
}

struct Targets {
    w: u32,
    h: u32,
    samples: u32,
    msaa: Option<TextureView>,
    depth: TextureView,
    hdr: TextureView,
    pre_depth: TextureView,
    pre_nrm: TextureView,
    lit: BindGroup,
    trace: Option<BindGroup>,
    denoise: BindGroup,
    bloom_v: Vec<TextureView>,
    down: Vec<BindGroup>,
    up: Vec<BindGroup>,
    tone: BindGroup,
}
struct Rt {
    blas: Vec<Blas>,
    fixed: Tlas,
    moving: Tlas,
    ground: Option<Blas>,
    trace_l: BindGroupLayout,
    trace_p: ComputePipeline,
    mirror_g: BindGroup,
    used_fixed: usize,
    used_moving: usize,
    /// Places in the list of fixed things whose instances are out of date.
    stale: Vec<u32>,
    /// All of them are.
    anew: bool,
    /// Frames until the next rebuild.
    wait: Option<u32>,
    /// The list of fixed things was built at least once. The water is bound to it even while no
    /// rays are traced, and the card takes no list that never was.
    known: bool,
}
struct Pipes {
    model: RenderPipeline,
    ground: RenderPipeline,
    water: RenderPipeline,
    decal: RenderPipeline,
    part: RenderPipeline,
}
struct Clock {
    set: QuerySet,
    resolve: Buffer,
    read: Buffer,
    busy: std::sync::Arc<std::sync::atomic::AtomicU8>,
    period: f32,
}
struct Land {
    verts: Buffer,
    index: Buffer,
    n_index: u32,
    n: f32,
    splat: Texture,
    fog: Texture,
}

pub struct World3d {
    ids: HashMap<Id, u32>,
    /// How each unit is turned for its picture, and what it covers in the view plane.
    views: HashMap<Id, (f32, [Vec2; 2])>,
    meshes: Vec<MeshInfo>,
    counts: Vec<u32>,
    globals: Buffer,
    mesh_buf: Buffer,
    inst: Buffer,
    args: Buffer,
    verts: Buffer,
    index: Buffer,
    decals: Buffer,
    parts: Buffer,
    noise: Texture,
    base_l: BindGroupLayout,
    lit_l: BindGroupLayout,
    denoise_l: BindGroupLayout,
    post_l: BindGroupLayout,
    model_g: BindGroup,
    cull_g: BindGroup,
    decal_g: BindGroup,
    part_g: BindGroup,
    base_g: Option<BindGroup>,
    s_rep: Sampler,
    s_clamp: Sampler,
    s_cmp: Sampler,
    shadow: TextureView,
    cull_p: ComputePipeline,
    denoise_p: ComputePipeline,
    pre_model: RenderPipeline,
    pre_ground: RenderPipeline,
    sun_model: RenderPipeline,
    sun_ground: RenderPipeline,
    pipes: HashMap<u32, Pipes>,
    down_p: RenderPipeline,
    up_p: RenderPipeline,
    tone_p: RenderPipeline,
    icon_p: RenderPipeline,
    targets: Option<Targets>,
    rt: Option<Rt>,
    clock: Option<Clock>,
    land: Option<Land>,
    /// Everything that rarely moves: ground cover, then from `solid` on what casts shadows.
    fixed: Vec<Inst>,
    solid: usize,
    fixed_counts: Vec<u32>,
    /// Places in `fixed` that the card has not seen yet; a gap in the list is cheaper to fill.
    fixed_new: Vec<std::ops::Range<usize>>,
    pub shadows: Shadows,
    pub samples: u32,
    /// Share of the screen's width and height at which the land is drawn, before it is stretched
    /// to fit. The interface always has every pixel. Nothing leaves the choice to the game.
    pub detail: Option<f32>,
    /// The size that came to in the last frame.
    pub grain: [u32; 2],
    pub grid: bool,
    pub sun_dir: Vec3,
    next_part: usize,
    pub drawn: usize,
    /// Smoothed GPU milliseconds per pass.
    pub ms: [f32; 6],
    model_l: BindGroupLayout,
    mirror_l: Option<BindGroupLayout>,
    decal_l: BindGroupLayout,
}

pub struct Frame<'a> {
    pub cam: Camera,
    pub time: f32,
    pub moving: &'a [Inst],
    pub decals: &'a [Decal],
    pub fog: bool,
    /// 0 to 1: how far drought has gone.
    pub dry: f32,
    /// 0 to 1: how low and red the sun stands.
    pub dusk: f32,
    /// 0 to 1: how hard it storms, and how bright a flash of lightning is.
    pub storm: f32,
    pub flash: f32,
}

/// Where the sun goes as the age ends.
const SUNSET: Vec3 = vec3(-0.80, 0.40, 0.45);

const COMMON: &str = include_str!("../shaders/common.wgsl");
const LIGHT: &str = include_str!("../shaders/light.wgsl");
const MODEL: &str = include_str!("../shaders/model.wgsl");
const GROUND: &str = include_str!("../shaders/terrain.wgsl");
const WATER_S: &str = include_str!("../shaders/water.wgsl");
const VATTR: [VertexAttribute; 3] = vertex_attr_array![0 => Float32x3, 1 => Sint8x4, 2 => Unorm8x4];
const GATTR: [VertexAttribute; 1] = vertex_attr_array![0 => Float32x3];

fn vbuf<'a>() -> VertexBufferLayout<'a> {
    VertexBufferLayout { array_stride: size_of::<Vertex>() as u64, step_mode: VertexStepMode::Vertex, attributes: &VATTR }
}
fn gbuf<'a>() -> VertexBufferLayout<'a> {
    VertexBufferLayout { array_stride: 12, step_mode: VertexStepMode::Vertex, attributes: &GATTR }
}

struct Pass<'a> {
    label: &'a str,
    layout: &'a PipelineLayout,
    shader: &'a ShaderModule,
    vs: &'a str,
    fs: Option<&'a str>,
    buf: Option<VertexBufferLayout<'a>>,
    color: Option<(TextureFormat, Option<BlendState>)>,
    /// Write, compare, slope bias.
    depth: Option<(bool, CompareFunction, f32)>,
    samples: u32,
    cull: Option<Face>,
}
fn pipe(g: &Gpu, p: Pass) -> RenderPipeline {
    let bufs: Vec<Option<VertexBufferLayout>> = p.buf.into_iter().map(Some).collect();
    let targets = [p.color.map(|(format, blend)| ColorTargetState { format, blend, write_mask: ColorWrites::ALL })];
    g.device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some(p.label),
        layout: Some(p.layout),
        vertex: VertexState { module: p.shader, entry_point: Some(p.vs), compilation_options: Default::default(), buffers: &bufs },
        primitive: PrimitiveState { cull_mode: p.cull, ..Default::default() },
        depth_stencil: p.depth.map(|(write, cmp, slope)| DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(write),
            depth_compare: Some(cmp),
            stencil: Default::default(),
            bias: DepthBiasState { constant: slope as i32 * 2, slope_scale: slope, clamp: 0.0 },
        }),
        multisample: MultisampleState { count: p.samples, ..Default::default() },
        fragment: p.fs.map(|f| FragmentState { module: p.shader, entry_point: Some(f), compilation_options: Default::default(), targets: if targets[0].is_some() { &targets } else { &[] } }),
        multiview_mask: None,
        cache: None,
    })
}
fn compute(g: &Gpu, label: &str, layout: &PipelineLayout, shader: &ShaderModule, entry: &str) -> ComputePipeline {
    g.device.create_compute_pipeline(&ComputePipelineDescriptor { label: Some(label), layout: Some(layout), module: shader, entry_point: Some(entry), compilation_options: Default::default(), cache: None })
}

/// Tileable four-channel value noise with a full mip chain, so distant ground never shimmers.
fn noise_texture(g: &Gpu) -> Texture {
    const N: usize = 512;
    let mut rng = cc_sim::Rng(0x0A11_CE5E);
    let mut acc = vec![0f32; N * N * 4];
    for ch in 0..4 {
        for (oct, cells) in [8usize, 16, 32, 64, 128].into_iter().enumerate() {
            let lat: Vec<f32> = (0..cells * cells).map(|_| rng.unit()).collect();
            let amp = [0.42, 0.26, 0.16, 0.10, 0.06][oct];
            let step = N / cells;
            for y in 0..N {
                for x in 0..N {
                    let (cx, cy) = (x / step, y / step);
                    let s = |t: f32| t * t * (3.0 - 2.0 * t);
                    let (u, v) = (s((x % step) as f32 / step as f32), s((y % step) as f32 / step as f32));
                    let at = |a: usize, b: usize| lat[(b % cells) * cells + a % cells];
                    let top = at(cx, cy) * (1.0 - u) + at(cx + 1, cy) * u;
                    let bot = at(cx, cy + 1) * (1.0 - u) + at(cx + 1, cy + 1) * u;
                    acc[(y * N + x) * 4 + ch] += amp * (top * (1.0 - v) + bot * v);
                }
            }
        }
    }
    // Stretch contrast around the mean.
    let mut level: Vec<u8> = acc.iter().map(|v| (((v - 0.5) * 1.9 + 0.5).clamp(0.0, 1.0) * 255.0) as u8).collect();
    let mips = N.ilog2() + 1;
    let t = g.texture("noise", N as u32, N as u32, TextureFormat::Rgba8Unorm, TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST, 1, mips);
    let mut n = N;
    for m in 0..mips {
        g.upload(&t, m, &level, n as u32, n as u32, 4);
        if n > 1 {
            let h = n / 2;
            level = (0..h * h * 4).map(|i| {
                let (c, x, y) = (i % 4, i / 4 % h, i / 4 / h);
                let s = |a: usize, b: usize| level[((y * 2 + b) * n + x * 2 + a) * 4 + c] as u32;
                ((s(0, 0) + s(1, 0) + s(0, 1) + s(1, 1) + 2) / 4) as u8
            }).collect();
            n = h;
        }
    }
    t
}

/// Right, up and towards the viewer, for the pictures on buttons.
fn icon_axes() -> [Vec3; 3] {
    let dir = vec3(0.55, 0.62, 1.0).normalize();
    let right = Vec3::Y.cross(dir).normalize();
    [right, dir.cross(right), dir]
}

fn icon_view(id: Id, m: &Model) -> (f32, [Vec2; 2]) {
    let yaw = match id {
        Id::Unit(k) if matches!(k.def().class, cc_sim::Class::Rider | cc_sim::Class::Ship) => 0.95,
        Id::Unit(_) => 0.25,
        _ => 0.0,
    };
    let [right, up, _] = icon_axes();
    let turn = Mat3::from_rotation_y(yaw);
    let seen = m.verts.iter().map(|v| turn * Vec3::from(v.pos)).map(|p| vec2(p.dot(right), p.dot(up)));
    (yaw, seen.fold([Vec2::INFINITY, Vec2::NEG_INFINITY], |[lo, hi], p| [lo.min(p), hi.max(p)]))
}

impl World3d {
    pub fn new(g: &Gpu) -> World3d {
        let all = models::all();
        let (mut verts, mut index, mut meshes, mut ids, mut views) = (Vec::<Vertex>::new(), Vec::<u32>::new(), Vec::new(), HashMap::new(), HashMap::new());
        for (i, (id, m)) in all.iter().enumerate() {
            let (radius, height) = m.bounds();
            views.insert(*id, icon_view(*id, m));
            meshes.push(MeshInfo {
                first_index: index.len() as u32, index_count: m.index.len() as u32, base_vertex: verts.len() as u32, slot: 0,
                radius: radius * 1.15 + 0.05, height, max_dist: m.max_dist, kind: m.kind, pivots: m.pivots,
            });
            verts.extend(&m.verts);
            index.extend(&m.index);
            ids.insert(*id, i as u32);
        }
        let nm = meshes.len();
        let geo = if g.rt { BufferUsages::BLAS_INPUT | BufferUsages::STORAGE } else { BufferUsages::empty() };
        let vb = g.buffer_with("verts", &verts, BufferUsages::VERTEX | geo);
        let ib = g.buffer_with("index", &index, BufferUsages::INDEX | geo);
        let globals = g.buffer("globals", size_of::<Globals>() as u64, BufferUsages::UNIFORM);
        let mesh_buf = g.buffer_with("meshes", &meshes, BufferUsages::STORAGE);
        let inst = g.buffer("instances", (MAX_INST * size_of::<Inst>()) as u64, BufferUsages::STORAGE);
        let visible = g.buffer("visible", (MAX_INST * 4) as u64, BufferUsages::STORAGE);
        let args = g.buffer("args", (nm * 20) as u64, BufferUsages::STORAGE | BufferUsages::INDIRECT);
        let decals = g.buffer("decals", (MAX_DECAL * size_of::<Decal>()) as u64, BufferUsages::STORAGE);
        let parts = g.buffer_with("particles", &vec![Particle::zeroed(); MAX_PART], BufferUsages::STORAGE);

        let sampler = |mode: AddressMode, aniso: u16| g.device.create_sampler(&SamplerDescriptor {
            address_mode_u: mode, address_mode_v: mode, mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear,
            mipmap_filter: MipmapFilterMode::Linear, anisotropy_clamp: aniso, ..Default::default()
        });
        let s_rep = sampler(AddressMode::Repeat, 8);
        let s_clamp = sampler(AddressMode::ClampToEdge, 1);
        let s_cmp = g.device.create_sampler(&SamplerDescriptor { compare: Some(CompareFunction::GreaterEqual), mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, ..Default::default() });

        let base_l = g.layout("base", &[(ALL, uniform()), (ALL, samp()), (ALL, samp()), (ALL, tex(true)), (ALL, tex(true)), (ALL, tex(true)), (ALL, tex(true))]);
        let model_l = g.layout("model", &[(ShaderStages::VERTEX, store(true)); 3]);
        let cull_l = g.layout("cull", &[(CS, store(true)), (CS, store(true)), (CS, store(false)), (CS, store(false))]);
        let lit_l = g.layout("light", &[(FS, tex(false)), (FS, depth_tex()), (FS, depth_tex()), (FS, BindingType::Sampler(SamplerBindingType::Comparison))]);
        let denoise_l = g.layout("denoise", &[(CS, tex(false)), (CS, depth_tex()), (CS, tex(false)), (CS, image_out(TextureFormat::Rgba8Unorm))]);
        let post_l = g.layout("post", &[(FS, tex(true)), (FS, tex(true)), (FS, samp())]);
        let decal_l = g.layout("decal", &[(VF, store(true))]);

        let model_g = g.bind("model", &model_l, vec![inst.as_entire_binding(), visible.as_entire_binding(), mesh_buf.as_entire_binding()]);
        let cull_g = g.bind("cull", &cull_l, vec![inst.as_entire_binding(), mesh_buf.as_entire_binding(), visible.as_entire_binding(), args.as_entire_binding()]);
        let decal_g = g.bind("decals", &decal_l, vec![decals.as_entire_binding()]);
        let part_g = g.bind("particles", &decal_l, vec![parts.as_entire_binding()]);

        let cull_s = g.shader("cull", &[COMMON, include_str!("../shaders/cull.wgsl")], false);
        let cull_p = compute(g, "cull", &g.pipe_layout(&[&base_l, &cull_l]), &cull_s, "cull");
        let den_s = g.shader("denoise", &[COMMON, include_str!("../shaders/denoise.wgsl")], false);
        let denoise_p = compute(g, "denoise", &g.pipe_layout(&[&base_l, &denoise_l]), &den_s, "denoise");

        let model_s = g.shader("model", &[COMMON, LIGHT, MODEL], false);
        let ground_s = g.shader("ground", &[COMMON, LIGHT, GROUND], false);
        let pl_model = g.pipe_layout(&[&base_l, &model_l]);
        let pl_ground = g.pipe_layout(&[&base_l]);
        let back = Some(Face::Back);
        let pre_model = pipe(g, Pass { label: "pre model", layout: &pl_model, shader: &model_s, vs: "vs", fs: Some("fs_pre"), buf: Some(vbuf()), color: Some((NORMAL, None)), depth: Some((true, CompareFunction::Greater, 0.0)), samples: 1, cull: None });
        let pre_ground = pipe(g, Pass { label: "pre ground", layout: &pl_ground, shader: &ground_s, vs: "vs", fs: Some("fs_pre"), buf: Some(gbuf()), color: Some((NORMAL, None)), depth: Some((true, CompareFunction::Greater, 0.0)), samples: 1, cull: back });
        let sun_model = pipe(g, Pass { label: "sun model", layout: &pl_model, shader: &model_s, vs: "vs_sun", fs: None, buf: Some(vbuf()), color: None, depth: Some((true, CompareFunction::Greater, -2.0)), samples: 1, cull: None });
        let sun_ground = pipe(g, Pass { label: "sun ground", layout: &pl_ground, shader: &ground_s, vs: "vs_sun", fs: None, buf: Some(gbuf()), color: None, depth: Some((true, CompareFunction::Greater, -2.0)), samples: 1, cull: None });

        let post_s = g.shader("post", &[include_str!("../shaders/post.wgsl")], false);
        let pl_post = g.pipe_layout(&[&post_l]);
        let post = |fs: &str, f: TextureFormat, b: Option<BlendState>| pipe(g, Pass { label: fs, layout: &pl_post, shader: &post_s, vs: "vs", fs: Some(fs), buf: None, color: Some((f, b)), depth: None, samples: 1, cull: None });
        let down_p = post("down", HDR, None);
        let up_p = post("up", HDR, Some(BlendState::ALPHA_BLENDING));
        let tone_p = post("tone", g.out, None);
        let icon_p = post("icon", TextureFormat::Rgba8Unorm, None);

        let shadow = view(&g.texture("shadow", SHADOW, SHADOW, DEPTH, TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING, 1, 1));
        let mut mirror_l = None;
        let rt = g.rt.then(|| {
            let flags = AccelerationStructureFlags::PREFER_FAST_TRACE;
            let sizes: Vec<BlasTriangleGeometrySizeDescriptor> = meshes.iter().zip(&all).map(|(m, (_, md))| BlasTriangleGeometrySizeDescriptor {
                vertex_format: VertexFormat::Float32x3, vertex_count: md.verts.len() as u32, index_format: Some(IndexFormat::Uint32), index_count: Some(m.index_count), flags: AccelerationStructureGeometryFlags::OPAQUE,
            }).collect();
            let blas: Vec<Blas> = sizes.iter().map(|s| g.device.create_blas(&CreateBlasDescriptor { label: Some("mesh"), flags, update_mode: AccelerationStructureUpdateMode::Build }, BlasGeometrySizeDescriptors::Triangles { descriptors: vec![s.clone()] })).collect();
            let entries: Vec<BlasBuildEntry> = blas.iter().zip(&sizes).zip(&meshes).map(|((b, s), m)| BlasBuildEntry {
                blas: b,
                geometry: BlasGeometries::TriangleGeometries(vec![BlasTriangleGeometry { size: s, vertex_buffer: &vb, first_vertex: m.base_vertex, vertex_stride: size_of::<Vertex>() as u64, index_buffer: Some(&ib), first_index: Some(m.first_index), transform_buffer: None, transform_buffer_offset: None }]),
            }).collect();
            let mut enc = g.device.create_command_encoder(&Default::default());
            enc.build_acceleration_structures(entries.iter(), std::iter::empty());
            g.queue.submit([enc.finish()]);
            let tl = |label, n, flags| g.device.create_tlas(&CreateTlasDescriptor { label: Some(label), max_instances: n, flags, update_mode: AccelerationStructureUpdateMode::Build });
            let fixed = tl("fixed", MAX_TLAS_STATIC, flags);
            let moving = tl("moving", MAX_TLAS_DYN, AccelerationStructureFlags::PREFER_FAST_BUILD);
            let trace_l = g.layout("trace", &[(CS, tlas()), (CS, tlas()), (CS, depth_tex()), (CS, tex(false)), (CS, image_out(TextureFormat::Rgba8Unorm))]);
            let trace_s = g.shader("trace", &[COMMON, include_str!("../shaders/trace.wgsl")], true);
            let trace_p = compute(g, "trace", &g.pipe_layout(&[&base_l, &trace_l]), &trace_s, "trace");
            let ml = g.layout("mirror", &[(FS, tlas()), (FS, store(true)), (FS, store(true)), (FS, store(true))]);
            let mirror_g = g.bind("mirror", &ml, vec![fixed.as_binding(), vb.as_entire_binding(), ib.as_entire_binding(), mesh_buf.as_entire_binding()]);
            mirror_l = Some(ml);
            Rt { blas, fixed, moving, ground: None, trace_l, trace_p, mirror_g, used_fixed: 0, used_moving: 0, stale: Vec::new(), anew: true, wait: Some(0), known: false }
        });
        let clock = g.timing.then(|| {
            let n = PASSES.len() as u32 * 2;
            Clock {
                set: g.device.create_query_set(&QuerySetDescriptor { label: Some("clock"), ty: QueryType::Timestamp, count: n }),
                resolve: g.buffer("resolve", n as u64 * 8, BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC),
                read: g.device.create_buffer(&BufferDescriptor { label: Some("clock read"), size: n as u64 * 8, usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ, mapped_at_creation: false }),
                busy: Default::default(),
                period: g.queue.get_timestamp_period(),
            }
        });
        let shadows = if g.rt { Shadows::Traced } else { Shadows::Map };
        World3d {
            noise: noise_texture(g), counts: vec![0; nm], ids, views, meshes, globals, mesh_buf, inst, args, verts: vb, index: ib, decals, parts,
            base_l, lit_l, denoise_l, post_l, model_g, cull_g, decal_g, part_g, base_g: None, s_rep, s_clamp, s_cmp, shadow, cull_p, denoise_p,
            pre_model, pre_ground, sun_model, sun_ground, pipes: HashMap::new(), down_p, up_p, tone_p, icon_p, targets: None, rt, clock, land: None,
            fixed: Vec::new(), solid: 0, fixed_counts: vec![0; nm], fixed_new: Vec::new(), shadows, samples: 4, detail: None, grain: [0; 2], grid: false, sun_dir: vec3(-0.52, 0.72, 0.46).normalize(), next_part: 0,
            drawn: 0, ms: [0.0; 6], model_l, mirror_l, decal_l,
        }
    }

    pub fn mesh(&self, id: Id) -> u32 {
        self.ids[&id]
    }
    pub fn height_of(&self, id: Id) -> f32 {
        self.meshes[self.ids[&id] as usize].height
    }

    fn pipes(&mut self, g: &Gpu, samples: u32) {
        if self.pipes.contains_key(&samples) {
            return;
        }
        let model_s = g.shader("model", &[COMMON, LIGHT, MODEL], false);
        let ground_s = g.shader("ground", &[COMMON, LIGHT, GROUND], false);
        let water_s = g.shader("water", &[COMMON, LIGHT, "struct Mesh_ { a: u32 };", WATER_S], g.rt);
        let decal_s = g.shader("decal", &[COMMON, include_str!("../shaders/decal.wgsl")], false);
        let part_s = g.shader("particle", &[COMMON, include_str!("../shaders/particle.wgsl")], false);
        let empty = g.layout("empty", &[]);
        let blend = Some(BlendState::ALPHA_BLENDING);
        let ge = CompareFunction::GreaterEqual;
        let p = |label, layout: &PipelineLayout, shader, buf, blend, depth, cull| pipe(g, Pass { label, layout, shader, vs: "vs", fs: Some("fs"), buf, color: Some((HDR, blend)), depth: Some(depth), samples, cull });
        let water_l = match &self.mirror_l {
            Some(m) => g.pipe_layout(&[&self.base_l, &empty, &self.lit_l, m]),
            None => g.pipe_layout(&[&self.base_l, &empty, &self.lit_l]),
        };
        let dl = g.pipe_layout(&[&self.base_l, &self.decal_l]);
        let set = Pipes {
            model: p("model", &g.pipe_layout(&[&self.base_l, &self.model_l, &self.lit_l]), &model_s, Some(vbuf()), None, (true, ge, 0.0), None),
            ground: p("ground", &g.pipe_layout(&[&self.base_l, &empty, &self.lit_l]), &ground_s, Some(gbuf()), None, (true, ge, 0.0), Some(Face::Back)),
            water: p("water", &water_l, &water_s, None, blend, (false, ge, 0.0), None),
            decal: p("decal", &dl, &decal_s, None, blend, (false, ge, 0.0), None),
            part: p("particle", &dl, &part_s, None, blend, (false, ge, 0.0), None),
        };
        self.pipes.insert(samples, set);
    }

    /// Load a map's ground. Heights, blending weights and fog live in small textures.
    pub fn set_map(&mut self, g: &Gpu, map: &Map) {
        let n = map.n as usize;
        let s = n + 1;
        let pos: Vec<[f32; 3]> = (0..s * s).map(|i| [(i % s) as f32, map.height[i] as f32 / 64.0, (i / s) as f32]).collect();
        let mut idx: Vec<u32> = Vec::with_capacity(n * n * 6);
        for y in 0..n as u32 {
            for x in 0..n as u32 {
                let a = y * s as u32 + x;
                let c = a + s as u32;
                // Flip the diagonal on a checkerboard so slopes have no grain.
                if (x + y) % 2 == 0 { idx.extend([a, c, a + 1, a + 1, c, c + 1]) } else { idx.extend([a, c, c + 1, a, c + 1, a + 1]) }
            }
        }
        let geo = if g.rt { BufferUsages::BLAS_INPUT } else { BufferUsages::empty() };
        let verts = g.buffer_with("ground", &pos, BufferUsages::VERTEX | geo);
        let index = g.buffer_with("ground index", &idx, BufferUsages::INDEX | geo);
        let usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
        let height = g.texture("height", s as u32, s as u32, TextureFormat::R16Float, usage, 1, 1);
        let h: Vec<u16> = pos.iter().map(|p| half(p[1])).collect();
        g.upload(&height, 0, bytemuck::cast_slice(&h), s as u32, s as u32, 2);
        let splat = g.texture("splat", n as u32, n as u32, TextureFormat::Rgba8Unorm, usage, 1, 1);
        let fog = g.texture("fog", n as u32, n as u32, TextureFormat::Rg8Unorm, usage, 1, 1);
        g.upload(&fog, 0, &vec![0u8; n * n * 2], n as u32, n as u32, 2);
        self.base_g = Some(g.bind("base", &self.base_l, vec![
            self.globals.as_entire_binding(), BindingResource::Sampler(&self.s_rep), BindingResource::Sampler(&self.s_clamp),
            BindingResource::TextureView(&view(&self.noise)), BindingResource::TextureView(&view(&fog)), BindingResource::TextureView(&view(&height)), BindingResource::TextureView(&view(&splat)),
        ]));
        if let Some(rt) = &mut self.rt {
            let size = BlasTriangleGeometrySizeDescriptor { vertex_format: VertexFormat::Float32x3, vertex_count: pos.len() as u32, index_format: Some(IndexFormat::Uint32), index_count: Some(idx.len() as u32), flags: AccelerationStructureGeometryFlags::OPAQUE };
            let b = g.device.create_blas(&CreateBlasDescriptor { label: Some("ground"), flags: AccelerationStructureFlags::PREFER_FAST_TRACE, update_mode: AccelerationStructureUpdateMode::Build }, BlasGeometrySizeDescriptors::Triangles { descriptors: vec![size.clone()] });
            let e = BlasBuildEntry { blas: &b, geometry: BlasGeometries::TriangleGeometries(vec![BlasTriangleGeometry { size: &size, vertex_buffer: &verts, first_vertex: 0, vertex_stride: 12, index_buffer: Some(&index), first_index: Some(0), transform_buffer: None, transform_buffer_offset: None }]) };
            let mut enc = g.device.create_command_encoder(&Default::default());
            enc.build_acceleration_structures([&e], std::iter::empty());
            g.queue.submit([enc.finish()]);
            rt.ground = Some(b);
            (rt.anew, rt.wait) = (true, Some(0));
        }
        self.land = Some(Land { verts, index, n_index: idx.len() as u32, n: n as f32, splat, fog });
        self.set_splat(g, map, &vec![0; n * n]);
    }

    /// Ground blending: meadow, dirt, sand and trampled earth.
    pub fn set_splat(&self, g: &Gpu, map: &Map, worn: &[u8]) {
        let Some(l) = &self.land else { return };
        let px: Vec<u8> = map.terrain.iter().zip(worn).flat_map(|(t, w)| {
            let mut c = match t {
                Terrain::Grass => [0, 0, 0, 0],
                Terrain::Meadow => [255, 0, 0, 0],
                Terrain::Dirt => [0, 255, 0, 0],
                Terrain::Sand | Terrain::Shallow | Terrain::Water => [0, 0, 255, 0],
            };
            c[3] = *w;
            c
        }).collect();
        g.upload(&l.splat, 0, &px, map.n as u32, map.n as u32, 4);
    }
    pub fn set_fog(&self, g: &Gpu, rg: &[u8]) {
        if let Some(l) = &self.land {
            g.upload(&l.fog, 0, rg, l.n as u32, l.n as u32, 2);
        }
    }
    /// Lay out everything that rarely moves: `cover` places of ground clutter, then what casts
    /// shadows (trees, stones, buildings). A scale of nought leaves a place empty.
    pub fn set_fixed(&mut self, cover: usize, mut v: Vec<Inst>) {
        v.truncate(MAX_INST - MAX_DYN);
        self.solid = cover;
        self.fixed_new.clear();
        self.fixed_new.push(0..v.len());
        self.fixed = v;
        if let Some(r) = &mut self.rt {
            r.stale.clear();
            (r.anew, r.wait) = (true, Some(0));
        }
    }
    /// Change single places, and put `tail` in from place `at` to the end. Rebuilding the
    /// ray-tracing structure is the costly part, so it falls to the next frame, and changes
    /// that are not `urgent` (a felled tree) share one rebuild every half second.
    pub fn mend_fixed(&mut self, changes: &[(u32, Inst)], at: usize, tail: &[Inst], urgent: bool) {
        let (at, was) = (at.min(self.fixed.len()), self.fixed.len());
        for (k, i) in changes.iter().filter(|c| (c.0 as usize) < at) {
            let k = *k as usize;
            self.fixed[k] = *i;
            match self.fixed_new.last_mut() {
                Some(q) if q.end <= k && k < q.end + 24 => q.end = k + 1,
                _ => self.fixed_new.push(k..k + 1),
            }
        }
        self.fixed.truncate(at);
        self.fixed.extend_from_slice(&tail[..tail.len().min(MAX_INST - MAX_DYN - at)]);
        self.fixed_new.push(at..self.fixed.len());
        if let Some(r) = &mut self.rt {
            r.stale.extend(changes.iter().map(|c| c.0).filter(|k| *k as usize >= self.solid));
            r.stale.extend(at as u32..was.max(self.fixed.len()) as u32);
            // Nobody reads the list while shadows are drawn another way.
            if r.stale.len() > MAX_TLAS_STATIC as usize {
                r.stale.clear();
                r.anew = true;
            }
            r.wait = Some(r.wait.unwrap_or(30).min(if urgent { 1 } else { 30 }));
        }
    }
    /// Set the flags of places from `at` on, where they differ. Shadows stay as they are.
    pub fn mark_fixed(&mut self, at: usize, flags: impl Iterator<Item = u32>) {
        for (k, f) in flags.enumerate().map(|(k, f)| (at + k, f)) {
            if self.fixed.get(k).is_some_and(|i| i.flags != f) {
                self.fixed[k].flags = f;
                self.fixed_new.push(k..k + 1);
            }
        }
    }
    pub fn emit(&mut self, g: &Gpu, new: &[Particle]) {
        for p in new {
            g.queue.write_buffer(&self.parts, (self.next_part * size_of::<Particle>()) as u64, bytemuck::bytes_of(p));
            self.next_part = (self.next_part + 1) % MAX_PART;
        }
    }

    fn resize(&mut self, g: &Gpu, w: u32, h: u32) {
        if self.targets.as_ref().is_some_and(|t| t.w == w && t.h == h && t.samples == self.samples) {
            return;
        }
        let rb = TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING;
        let st = TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING;
        let s = self.samples;
        let msaa = (s > 1).then(|| view(&g.texture("msaa", w, h, HDR, TextureUsages::RENDER_ATTACHMENT, s, 1)));
        let depth = view(&g.texture("depth", w, h, DEPTH, TextureUsages::RENDER_ATTACHMENT, s, 1));
        let hdr = view(&g.texture("hdr", w, h, HDR, rb, 1, 1));
        let pre_depth = view(&g.texture("pre depth", w, h, DEPTH, rb, 1, 1));
        let pre_nrm = view(&g.texture("pre normal", w, h, NORMAL, rb, 1, 1));
        let raw = view(&g.texture("trace raw", w, h, TextureFormat::Rgba8Unorm, st, 1, 1));
        let mask = view(&g.texture("trace", w, h, TextureFormat::Rgba8Unorm, st, 1, 1));
        fn tv(v: &TextureView) -> BindingResource<'_> {
            BindingResource::TextureView(v)
        }
        let lit = g.bind("light", &self.lit_l, vec![tv(&mask), tv(&pre_depth), tv(&self.shadow), BindingResource::Sampler(&self.s_cmp)]);
        let trace = self.rt.as_ref().map(|r| g.bind("trace", &r.trace_l, vec![r.fixed.as_binding(), r.moving.as_binding(), tv(&pre_depth), tv(&pre_nrm), tv(&raw)]));
        let denoise = g.bind("denoise", &self.denoise_l, vec![tv(&raw), tv(&pre_depth), tv(&pre_nrm), tv(&mask)]);
        let bt = g.texture("bloom", (w / 2).max(64), (h / 2).max(64), HDR, rb, 1, BLOOM);
        let bloom_v: Vec<TextureView> = (0..BLOOM).map(|m| mip_view(&bt, m)).collect();
        let one = |src: &TextureView| g.bind("post", &self.post_l, vec![tv(src), tv(&pre_nrm), BindingResource::Sampler(&self.s_clamp)]);
        let down = (0..BLOOM as usize).map(|i| one(if i == 0 { &hdr } else { &bloom_v[i - 1] })).collect();
        let up = (1..BLOOM as usize).map(|i| one(&bloom_v[i])).collect();
        let tone = g.bind("tone", &self.post_l, vec![tv(&hdr), tv(&bloom_v[0]), BindingResource::Sampler(&self.s_clamp)]);
        self.targets = Some(Targets { w, h, samples: s, msaa, depth, hdr, pre_depth, pre_nrm, lit, trace, denoise, bloom_v, down, up, tone });
    }

    fn upload_instances(&mut self, g: &Gpu, moving: &[Inst]) -> usize {
        let moving = &moving[..moving.len().min(MAX_DYN)];
        let nf = self.fixed.len();
        if !self.fixed_new.is_empty() {
            for q in self.fixed_new.drain(..).filter(|q| !q.is_empty()) {
                g.queue.write_buffer(&self.inst, (q.start * size_of::<Inst>()) as u64, bytemuck::cast_slice(&self.fixed[q]));
            }
            self.fixed_counts.fill(0);
            for i in &self.fixed {
                self.fixed_counts[i.mesh as usize] += 1;
            }
        }
        if !moving.is_empty() {
            g.queue.write_buffer(&self.inst, (nf * size_of::<Inst>()) as u64, bytemuck::cast_slice(moving));
        }
        // Reserve room in the visible list for the worst case of each mesh.
        self.counts.copy_from_slice(&self.fixed_counts);
        for i in moving {
            self.counts[i.mesh as usize] += 1;
        }
        let mut slot = 0;
        let args: Vec<Args> = self.meshes.iter_mut().zip(&self.counts).map(|(m, c)| {
            m.slot = slot;
            slot += c;
            Args { index_count: m.index_count, instance_count: 0, first_index: m.first_index, base_vertex: m.base_vertex as i32, first_instance: m.slot }
        }).collect();
        g.queue.write_buffer(&self.args, 0, bytemuck::cast_slice(&args));
        g.queue.write_buffer(&self.mesh_buf, 0, bytemuck::cast_slice(&self.meshes));
        nf + moving.len()
    }

    fn fill_tlas(&mut self, moving: &[Inst], cam: &Camera) -> [bool; 2] {
        let Some(r) = &mut self.rt else { return [false; 2] };
        let make = |i: &Inst, blas: &[Blas]| {
            let up = i.scale * i.progress.clamp(0.05, 1.0);
            let m = Mat4::from_translation(i.pos.into()) * Mat4::from_rotation_y(i.yaw) * Mat4::from_rotation_x(i.pitch) * Mat4::from_scale(vec3(i.scale, up, i.scale));
            let t = m.transpose().to_cols_array();
            TlasInstance::new(&blas[i.mesh as usize], t[..12].try_into().unwrap(), i.mesh | (i.flags & 7) << 16, 0xff, 0, AccelerationStructureInstanceFlags::empty())
        };
        let fixed = r.wait == Some(0);
        r.wait = r.wait.and_then(|n| n.checked_sub(1));
        if fixed {
            if let Some(b) = &r.ground {
                let id = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.];
                r.fixed[0] = Some(TlasInstance::new(b, id, 0xffff, 0xfe, 0, AccelerationStructureInstanceFlags::empty()));
            }
            // Ground cover is too small to be worth a ray; the rest keep their places after the ground's.
            let used = (self.fixed.len() - self.solid.min(self.fixed.len())).min(MAX_TLAS_STATIC as usize - 1);
            if r.anew {
                r.stale = (self.solid as u32..(self.solid + used.max(r.used_fixed)) as u32).collect();
            }
            for k in r.stale.drain(..) {
                let n = k as usize - self.solid + 1;
                if n < MAX_TLAS_STATIC as usize {
                    r.fixed[n] = self.fixed.get(k as usize).filter(|i| i.scale > 0.0).map(|i| make(i, &r.blas));
                }
            }
            (r.anew, r.used_fixed) = (false, used);
        }
        let reach = cam.dist * 1.6 + 8.0;
        let mut n = 0;
        for i in moving.iter().filter(|i| i.scale > 0.0 && i.fade > 0.5 && Vec3::from(i.pos).distance(cam.at) < reach) {
            if n < MAX_TLAS_DYN as usize {
                r.moving[n] = Some(make(i, &r.blas));
                n += 1;
            }
        }
        for k in n..r.used_moving {
            r.moving[k] = None;
        }
        r.used_moving = n;
        [fixed, true]
    }

    /// The size to draw the land at for a screen of this size.
    fn fit(&self, w: u32, h: u32) -> (u32, u32) {
        let auto = if cfg!(target_os = "macos") { (MODEST / (w as f32 * h as f32)).sqrt() } else { 1.0 };
        let s = self.detail.unwrap_or(auto).clamp(0.25, 1.0);
        let part = |n: u32| ((n as f32 * s).round() as u32).max(1);
        (part(w), part(h))
    }

    pub fn render(&mut self, g: &Gpu, enc: &mut CommandEncoder, out: &TextureView, w: u32, h: u32, f: &Frame) {
        if self.land.is_none() {
            return;
        }
        self.collect_times(g);
        let aspect = w as f32 / h as f32;
        let (w, h) = self.fit(w, h);
        self.grain = [w, h];
        self.resize(g, w, h);
        self.pipes(g, self.samples);
        if self.shadows == Shadows::Traced && self.rt.is_none() {
            self.shadows = Shadows::Map;
        }
        let traced = self.shadows == Shadows::Traced;
        let total = self.upload_instances(g, f.moving);
        self.drawn = total;
        let mut build = if traced { self.fill_tlas(f.moving, &f.cam) } else { [false; 2] };
        if let Some(r) = &mut self.rt {
            build[0] |= !std::mem::replace(&mut r.known, true);
        }
        let vp = f.cam.vp(aspect);
        let eye = f.cam.eye();
        // Shadow-map frustum follows the view centre, snapped to texels to stop crawling.
        let half = f.cam.dist * 0.95 + 6.0;
        let sun = self.sun_dir.lerp(SUNSET, f.dusk).normalize();
        let look = look_to(Vec3::ZERO, -sun);
        let mut c = look.transform_point3(f.cam.at);
        let texel = half * 2.0 / SHADOW as f32;
        c.x = (c.x / texel).round() * texel;
        c.y = (c.y / texel).round() * texel;
        let sun_vp = ortho([c.x - half, c.x + half], [c.y - half, c.y + half], [-c.z - 80.0, -c.z + 80.0]) * look;
        let land = self.land.as_ref().unwrap();
        g.queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&Globals {
            vp, inv_vp: vp.inverse(), sun_vp, planes: planes(&vp), cam: eye.extend(f.time), sun: sun.extend(total as f32),
            map: Vec4::new(land.n, WATER, f.fog as u32 as f32, traced as u32 as f32),
            screen: Vec4::new(w as f32, h as f32, 1.0 / w as f32, 1.0 / h as f32),
            mood: Vec4::new((self.shadows == Shadows::Map) as u32 as f32, 1.0, 1.0, self.grid as u32 as f32),
            fate: Vec4::new(f.dry, f.dusk, f.storm, f.flash),
        }));
        let nd = f.decals.len().min(MAX_DECAL);
        if nd > 0 {
            g.queue.write_buffer(&self.decals, 0, bytemuck::cast_slice(&f.decals[..nd]));
        }
        if let Some(r) = &self.rt {
            let list: Vec<&Tlas> = [(build[0], &r.fixed), (build[1], &r.moving)].into_iter().filter(|b| b.0).map(|b| b.1).collect();
            if !list.is_empty() {
                enc.build_acceleration_structures(std::iter::empty(), list);
            }
        }
        let base = self.base_g.as_ref().unwrap();
        let t = self.targets.as_ref().unwrap();
        let stamp = |i: u32| self.clock.as_ref().map(|c| (&c.set, i * 2, i * 2 + 1));
        let rstamp = |i| stamp(i).map(|(q, a, b)| RenderPassTimestampWrites { query_set: q, beginning_of_pass_write_index: Some(a), end_of_pass_write_index: Some(b) });
        let cstamp = |i| stamp(i).map(|(q, a, b)| ComputePassTimestampWrites { query_set: q, beginning_of_pass_write_index: Some(a), end_of_pass_write_index: Some(b) });
        {
            let mut p = enc.begin_compute_pass(&ComputePassDescriptor { label: Some("cull"), timestamp_writes: cstamp(0) });
            p.set_pipeline(&self.cull_p);
            p.set_bind_group(0, base, &[]);
            p.set_bind_group(1, &self.cull_g, &[]);
            p.dispatch_workgroups((total as u32).div_ceil(64), 1, 1);
        }
        let nm = self.meshes.len() as u32;
        let models = |p: &mut RenderPass| {
            p.set_bind_group(1, &self.model_g, &[]);
            p.set_vertex_buffer(0, self.verts.slice(..));
            p.set_index_buffer(self.index.slice(..), IndexFormat::Uint32);
            p.multi_draw_indexed_indirect(&self.args, 0, nm);
        };
        let ground = |p: &mut RenderPass| {
            p.set_vertex_buffer(0, land.verts.slice(..));
            p.set_index_buffer(land.index.slice(..), IndexFormat::Uint32);
            p.draw_indexed(0..land.n_index, 0, 0..1);
        };
        let clear_depth = |v| Some(RenderPassDepthStencilAttachment { view: v, depth_ops: Some(Operations { load: LoadOp::Clear(0.0), store: StoreOp::Store }), stencil_ops: None });
        if traced {
            {
                let mut p = enc.begin_render_pass(&RenderPassDescriptor {
                    label: Some("prepass"),
                    color_attachments: &[Some(RenderPassColorAttachment { view: &t.pre_nrm, depth_slice: None, resolve_target: None, ops: Operations { load: LoadOp::Clear(Color::BLACK), store: StoreOp::Store } })],
                    depth_stencil_attachment: clear_depth(&t.pre_depth), timestamp_writes: rstamp(1), ..Default::default()
                });
                p.set_bind_group(0, base, &[]);
                p.set_pipeline(&self.pre_model);
                models(&mut p);
                p.set_pipeline(&self.pre_ground);
                ground(&mut p);
            }
            let (gx, gy) = (w.div_ceil(8), h.div_ceil(8));
            for (i, pipe, group) in [(2, &self.rt.as_ref().unwrap().trace_p, t.trace.as_ref().unwrap()), (3, &self.denoise_p, &t.denoise)] {
                let mut p = enc.begin_compute_pass(&ComputePassDescriptor { label: Some(PASSES[i as usize]), timestamp_writes: cstamp(i) });
                p.set_pipeline(pipe);
                p.set_bind_group(0, base, &[]);
                p.set_bind_group(1, group, &[]);
                p.dispatch_workgroups(gx, gy, 1);
            }
        } else {
            let mut p = enc.begin_render_pass(&RenderPassDescriptor { label: Some("shadow map"), depth_stencil_attachment: clear_depth(&self.shadow), timestamp_writes: rstamp(1), ..Default::default() });
            if self.shadows == Shadows::Map {
                p.set_bind_group(0, base, &[]);
                p.set_pipeline(&self.sun_model);
                models(&mut p);
                p.set_pipeline(&self.sun_ground);
                ground(&mut p);
            }
        }
        {
            let set = &self.pipes[&self.samples];
            let ink = Color { r: 0.012, g: 0.011, b: 0.014, a: 1.0 };
            let (v, resolve, store) = match &t.msaa {
                Some(m) => (m, Some(&t.hdr), StoreOp::Discard),
                None => (&t.hdr, None, StoreOp::Store),
            };
            let mut p = enc.begin_render_pass(&RenderPassDescriptor {
                label: Some("scene"),
                color_attachments: &[Some(RenderPassColorAttachment { view: v, depth_slice: None, resolve_target: resolve, ops: Operations { load: LoadOp::Clear(ink), store } })],
                depth_stencil_attachment: clear_depth(&t.depth), timestamp_writes: rstamp(4), ..Default::default()
            });
            p.set_bind_group(0, base, &[]);
            p.set_bind_group(2, &t.lit, &[]);
            p.set_pipeline(&set.model);
            models(&mut p);
            p.set_pipeline(&set.ground);
            ground(&mut p);
            if nd > 0 {
                p.set_pipeline(&set.decal);
                p.set_bind_group(1, &self.decal_g, &[]);
                p.draw(0..384, 0..nd as u32);
            }
            p.set_pipeline(&set.water);
            if let Some(r) = &self.rt {
                p.set_bind_group(3, &r.mirror_g, &[]);
            }
            p.draw(0..6, 0..1);
            p.set_pipeline(&set.part);
            p.set_bind_group(1, &self.part_g, &[]);
            p.draw(0..6, 0..MAX_PART as u32);
        }
        let quad = |enc: &mut CommandEncoder, label, v: &TextureView, pipe: &RenderPipeline, group: &BindGroup, load, ts| {
            let mut p = enc.begin_render_pass(&RenderPassDescriptor {
                label: Some(label), color_attachments: &[Some(RenderPassColorAttachment { view: v, depth_slice: None, resolve_target: None, ops: Operations { load, store: StoreOp::Store } })],
                timestamp_writes: ts, ..Default::default()
            });
            p.set_pipeline(pipe);
            p.set_bind_group(0, group, &[]);
            p.draw(0..3, 0..1);
        };
        let clear = LoadOp::Clear(Color::BLACK);
        let edge = |start: bool| stamp(5).map(|(q, a, b)| RenderPassTimestampWrites { query_set: q, beginning_of_pass_write_index: start.then_some(a), end_of_pass_write_index: (!start).then_some(b) });
        for i in 0..BLOOM as usize {
            quad(enc, "bloom down", &t.bloom_v[i], &self.down_p, &t.down[i], clear, if i == 0 { edge(true) } else { None });
        }
        for i in (0..BLOOM as usize - 1).rev() {
            quad(enc, "bloom up", &t.bloom_v[i], &self.up_p, &t.up[i], LoadOp::Load, None);
        }
        quad(enc, "tone", out, &self.tone_p, &t.tone, clear, edge(false));
        if let Some(c) = &self.clock
            && c.busy.load(std::sync::atomic::Ordering::Acquire) == 0
        {
            enc.resolve_query_set(&c.set, 0..PASSES.len() as u32 * 2, &c.resolve, 0);
            enc.copy_buffer_to_buffer(&c.resolve, 0, &c.read, 0, Some(PASSES.len() as u64 * 16));
            c.busy.store(1, std::sync::atomic::Ordering::Release);
        }
    }

    /// Begin reading this frame's timings; call after submit.
    pub fn after_submit(&self) {
        use std::sync::atomic::Ordering::*;
        if let Some(c) = &self.clock
            && c.busy.compare_exchange(1, 2, AcqRel, Acquire).is_ok()
        {
            let b = c.busy.clone();
            c.read.map_async(MapMode::Read, .., move |r| b.store(if r.is_ok() { 3 } else { 0 }, Release));
        }
    }
    fn collect_times(&mut self, g: &Gpu) {
        use std::sync::atomic::Ordering::*;
        let _ = g.device.poll(PollType::Poll);
        let Some(c) = &self.clock else { return };
        if c.busy.load(Acquire) != 3 {
            return;
        }
        if let Ok(d) = c.read.get_mapped_range(..) {
            let q: &[u64] = bytemuck::cast_slice(&d);
            let traced = self.shadows == Shadows::Traced;
            for i in 0..PASSES.len() {
                let ms = if (i == 2 || i == 3) && !traced { 0.0 } else { q[i * 2 + 1].saturating_sub(q[i * 2]) as f32 * c.period / 1e6 };
                if ms < 500.0 {
                    self.ms[i] += (ms - self.ms[i]) * 0.15;
                }
            }
        }
        c.read.unmap();
        c.busy.store(0, Release);
    }

    /// Render every model once into an icon sheet; returns the sheet and each cell.
    pub fn icons(&mut self, g: &Gpu) -> (Texture, HashMap<Id, [f32; 4]>) {
        self.pipes(g, 4);
        let list: Vec<(Id, u32)> = {
            let mut v: Vec<_> = self.ids.iter().map(|(a, b)| (*a, *b)).collect();
            v.sort_by_key(|x| x.1);
            v
        };
        let rows = (list.len() as u32).div_ceil(ICON_COLS);
        let (w, h) = (ICON_COLS * ICON, rows * ICON);
        // A dummy 1x1 world supplies the shared bindings.
        let tiny = cc_sim::map::generate(cc_sim::MapKind::OpenSteppe, 64, 1, 1);
        let keep = (self.samples, self.shadows, std::mem::take(&mut self.fixed));
        self.fixed_counts.fill(0);
        self.samples = 4;
        self.set_map(g, &tiny);
        self.resize(g, w, h);
        // An orthographic sheet: each model sits on its own spot in the view plane.
        let [right, up, dir] = icon_axes();
        let mut cells = HashMap::new();
        let mut inst = Vec::new();
        for (k, (id, m)) in list.iter().enumerate() {
            let (cx, cy) = (k as u32 % ICON_COLS, k as u32 / ICON_COLS);
            let info = &self.meshes[*m as usize];
            let person = matches!(id, Id::Unit(_));
            let (yaw, [lo, hi]) = self.views[id];
            let c = right * (cx as f32 + 0.5) - up * (cy as f32 + 0.5);
            // Units fill their cell; buildings and props keep their sizes to one another.
            let (s, mid) = if person {
                let size = hi - lo;
                ((0.94 / size.x).min(0.94 / size.y).min(0.80), (lo + hi) / 2.0)
            } else {
                (0.46 / (info.radius / 1.15), up.y * vec2(0.0, info.height / 2.0))
            };
            let pos = c - (right * mid.x + up * mid.y) * s;
            inst.push(Inst { pos: pos.to_array(), scale: s, mesh: *m, flags: 0, yaw, ..Default::default() });
            cells.insert(*id, [cx as f32 / ICON_COLS as f32, cy as f32 / rows as f32, (cx + 1) as f32 / ICON_COLS as f32, (cy + 1) as f32 / rows as f32]);
        }
        let look = look_to(dir * 50.0, -dir);
        let vp = ortho([0.0, ICON_COLS as f32], [-(rows as f32), 0.0], [0.1, 100.0]) * look;
        let total = self.upload_instances(g, &inst);
        g.queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&Globals {
            vp, inv_vp: vp.inverse(), sun_vp: Mat4::IDENTITY, planes: [Vec4::new(0.0, 0.0, 0.0, 1e6); 6], cam: (dir * 50.0).extend(0.4),
            sun: vec3(-0.35, 0.75, 0.75).normalize().extend(total as f32), map: Vec4::new(64.0, -99.0, -1.0, 0.0),
            screen: Vec4::new(w as f32, h as f32, 1.0 / w as f32, 1.0 / h as f32), mood: Vec4::new(0.0, 0.62, 0.80, 0.0), fate: Vec4::ZERO,
        }));
        for m in &mut self.meshes {
            m.max_dist = m.max_dist.abs();
        }
        let mut infos = self.meshes.clone();
        infos.iter_mut().for_each(|m| m.max_dist = 0.0);
        g.queue.write_buffer(&self.mesh_buf, 0, bytemuck::cast_slice(&infos));
        let sheet = g.texture("icons", w, h, TextureFormat::Rgba8Unorm, TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_SRC, 1, 1);
        let t = self.targets.as_ref().unwrap();
        let base = self.base_g.as_ref().unwrap();
        let mut enc = g.device.create_command_encoder(&Default::default());
        {
            let mut p = enc.begin_compute_pass(&Default::default());
            p.set_pipeline(&self.cull_p);
            p.set_bind_group(0, base, &[]);
            p.set_bind_group(1, &self.cull_g, &[]);
            p.dispatch_workgroups((total as u32).div_ceil(64), 1, 1);
        }
        {
            let mut p = enc.begin_render_pass(&RenderPassDescriptor {
                label: Some("icons"),
                color_attachments: &[Some(RenderPassColorAttachment { view: t.msaa.as_ref().unwrap(), depth_slice: None, resolve_target: Some(&t.hdr), ops: Operations { load: LoadOp::Clear(Color::TRANSPARENT), store: StoreOp::Discard } })],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment { view: &t.depth, depth_ops: Some(Operations { load: LoadOp::Clear(0.0), store: StoreOp::Discard }), stencil_ops: None }),
                ..Default::default()
            });
            p.set_bind_group(0, base, &[]);
            p.set_bind_group(1, &self.model_g, &[]);
            p.set_bind_group(2, &t.lit, &[]);
            p.set_pipeline(&self.pipes[&4].model);
            p.set_vertex_buffer(0, self.verts.slice(..));
            p.set_index_buffer(self.index.slice(..), IndexFormat::Uint32);
            p.multi_draw_indexed_indirect(&self.args, 0, self.meshes.len() as u32);
        }
        {
            let v = view(&sheet);
            let mut p = enc.begin_render_pass(&RenderPassDescriptor {
                label: Some("icon tone"), color_attachments: &[Some(RenderPassColorAttachment { view: &v, depth_slice: None, resolve_target: None, ops: Operations { load: LoadOp::Clear(Color::TRANSPARENT), store: StoreOp::Store } })],
                ..Default::default()
            });
            p.set_pipeline(&self.icon_p);
            p.set_bind_group(0, &t.tone, &[]);
            p.draw(0..3, 0..1);
        }
        g.queue.submit([enc.finish()]);
        (self.samples, self.shadows, self.fixed) = keep;
        self.fixed_new.clear();
        self.fixed_new.push(0..self.fixed.len());
        self.targets = None;
        self.land = None;
        self.base_g = None;
        (sheet, cells)
    }
}


fn planes(vp: &Mat4) -> [Vec4; 6] {
    let r = [vp.row(0), vp.row(1), vp.row(2), vp.row(3)];
    let n = |p: Vec4| p / p.truncate().length().max(1e-6);
    [n(r[3] + r[0]), n(r[3] - r[0]), n(r[3] + r[1]), n(r[3] - r[1]), n(r[3] - r[2]), Vec4::new(0.0, 0.0, 0.0, 1e6)]
}

/// f32 to half-float bits; enough for terrain heights.
fn half(f: f32) -> u16 {
    let b = f.to_bits();
    let s = (b >> 16 & 0x8000) as u16;
    let e = (b >> 23 & 0xff) as i32 - 112;
    if e <= 0 {
        return s;
    }
    if e >= 31 { s | 0x7bff } else { s | (e as u16) << 10 | (b >> 13 & 0x3ff) as u16 }
}
