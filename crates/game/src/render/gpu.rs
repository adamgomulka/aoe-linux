//! Device setup and small helpers around wgpu.

use std::sync::{Arc, Mutex};
use wgpu::*;

/// The way to the graphics card.
pub const BACKEND: Backends = if cfg!(target_os = "macos") { Backends::METAL } else { Backends::VULKAN };

pub struct Gpu {
    pub adapter: Adapter,
    pub device: Device,
    pub queue: Queue,
    /// Hardware ray queries are usable.
    pub rt: bool,
    pub timing: bool,
    /// Colour format of whatever is finally drawn to.
    pub out: TextureFormat,
    pub name: String,
    pub errors: Arc<Mutex<Vec<String>>>,
}

pub fn instance() -> Instance {
    let mut d = InstanceDescriptor::new_without_display_handle();
    d.backends = BACKEND;
    Instance::new(d)
}

impl Gpu {
    /// Prefer the discrete card; `software` forces the CPU rasteriser (tests).
    pub fn new(instance: Instance, surface: Option<&Surface>, software: bool, allow_rt: bool) -> Result<Gpu, String> {
        let mut all = pollster::block_on(instance.enumerate_adapters(BACKEND));
        all.retain(|a| surface.is_none_or(|s| a.is_surface_supported(s)));
        all.sort_by_key(|a| match a.get_info().device_type {
            DeviceType::DiscreteGpu => 0,
            DeviceType::IntegratedGpu => 1,
            DeviceType::VirtualGpu => 2,
            DeviceType::Other => 3,
            DeviceType::Cpu => 4,
        });
        if software {
            all.retain(|a| a.get_info().device_type == DeviceType::Cpu);
        }
        let adapter = all.into_iter().next().ok_or(if cfg!(target_os = "macos") {
            "No graphics card here can be used through Metal."
        } else {
            "No usable Vulkan device. If `nvidia-smi` reports a driver/library version mismatch, reboot to load the updated driver."
        })?;
        let info = adapter.get_info();
        let have = adapter.features();
        let rt = allow_rt && have.contains(Features::EXPERIMENTAL_RAY_QUERY);
        let timing = have.contains(Features::TIMESTAMP_QUERY);
        let need = Features::INDIRECT_FIRST_INSTANCE;
        if !have.contains(need) {
            return Err(format!("{} lacks indirect first-instance support", info.name));
        }
        let mut features = need;
        features.set(Features::EXPERIMENTAL_RAY_QUERY, rt);
        features.set(Features::TIMESTAMP_QUERY, timing);
        let mut limits = Limits::default().using_resolution(adapter.limits());
        if rt {
            limits = limits.using_acceleration_structure_values(adapter.limits());
        }
        let (device, queue) = pollster::block_on(adapter.request_device(&DeviceDescriptor {
            label: Some("clay-and-crown"),
            required_features: features,
            required_limits: limits,
            // SAFETY: acceleration structures here are only ever built from buffers this
            // renderer owns, sizes are fixed at creation, and every trace is bounded.
            experimental_features: if rt { unsafe { ExperimentalFeatures::enabled() } } else { ExperimentalFeatures::disabled() },
            memory_hints: MemoryHints::Performance,
            ..Default::default()
        }))
        .map_err(|e| format!("cannot open {}: {e}", info.name))?;
        let errors = Arc::new(Mutex::new(Vec::new()));
        let sink = errors.clone();
        device.on_uncaptured_error(Arc::new(move |e: Error| {
            let mut v = sink.lock().unwrap();
            if v.len() < 20 {
                eprintln!("GPU error: {e}");
                v.push(e.to_string());
            }
        }));
        let out = match surface {
            // Tone mapping encodes sRGB itself, so the target must store bytes untouched.
            Some(s) => s.get_capabilities(&adapter).formats.into_iter().find(|f| matches!(f, TextureFormat::Rgba8Unorm | TextureFormat::Bgra8Unorm)).ok_or("the display offers no 8-bit colour format")?,
            None => TextureFormat::Rgba8Unorm,
        };
        // Metal has no driver of its own to name.
        let name = if info.driver.is_empty() { info.name } else { format!("{} ({} {})", info.name, info.driver, info.driver_info) };
        Ok(Gpu { out, adapter, device, queue, rt, timing, name, errors })
    }

    pub fn shader(&self, label: &str, parts: &[&str], rt: bool) -> ShaderModule {
        let src = parts.join("\n");
        let mut out = String::with_capacity(src.len() + 32);
        if rt {
            out += "enable wgpu_ray_query;\n";
        }
        let mut on = true;
        for l in src.lines() {
            match l.trim() {
                "//#if RT" => on = rt,
                "//#endif" => on = true,
                _ if on => {
                    out += l;
                    out.push('\n');
                }
                _ => {}
            }
        }
        self.device.create_shader_module(ShaderModuleDescriptor { label: Some(label), source: ShaderSource::Wgsl(out.into()) })
    }
    pub fn buffer(&self, label: &str, size: u64, usage: BufferUsages) -> Buffer {
        self.device.create_buffer(&BufferDescriptor { label: Some(label), size: size.max(16).next_multiple_of(16), usage: usage | BufferUsages::COPY_DST, mapped_at_creation: false })
    }
    pub fn buffer_with<T: bytemuck::Pod>(&self, label: &str, data: &[T], usage: BufferUsages) -> Buffer {
        let bytes: &[u8] = bytemuck::cast_slice(data);
        let b = self.buffer(label, bytes.len() as u64, usage);
        self.queue.write_buffer(&b, 0, bytes);
        b
    }
    pub fn texture(&self, label: &str, w: u32, h: u32, format: TextureFormat, usage: TextureUsages, samples: u32, mips: u32) -> Texture {
        self.device.create_texture(&TextureDescriptor {
            label: Some(label),
            size: Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
            mip_level_count: mips,
            sample_count: samples,
            dimension: TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }
    pub fn upload(&self, t: &Texture, mip: u32, data: &[u8], w: u32, h: u32, bpp: u32) {
        self.queue.write_texture(
            TexelCopyTextureInfo { texture: t, mip_level: mip, origin: Origin3d::ZERO, aspect: TextureAspect::All },
            data,
            TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * bpp), rows_per_image: Some(h) },
            Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
    }
    pub fn layout(&self, label: &str, entries: &[(ShaderStages, BindingType)]) -> BindGroupLayout {
        let e: Vec<BindGroupLayoutEntry> = entries
            .iter()
            .enumerate()
            .map(|(i, (v, t))| BindGroupLayoutEntry { binding: i as u32, visibility: *v, ty: *t, count: None })
            .collect();
        self.device.create_bind_group_layout(&BindGroupLayoutDescriptor { label: Some(label), entries: &e })
    }
    pub fn bind(&self, label: &str, layout: &BindGroupLayout, items: Vec<BindingResource>) -> BindGroup {
        let e: Vec<BindGroupEntry> = items.into_iter().enumerate().map(|(i, r)| BindGroupEntry { binding: i as u32, resource: r }).collect();
        self.device.create_bind_group(&BindGroupDescriptor { label: Some(label), layout, entries: &e })
    }
    pub fn pipe_layout(&self, groups: &[&BindGroupLayout]) -> PipelineLayout {
        let g: Vec<Option<&BindGroupLayout>> = groups.iter().map(|g| Some(*g)).collect();
        self.device.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: &g, immediate_size: 0 })
    }
    /// Read a texture back to tightly packed bytes.
    pub fn read(&self, t: &Texture, bpp: u32) -> Vec<u8> {
        let (w, h) = (t.width(), t.height());
        let row = (w * bpp).next_multiple_of(256);
        let buf = self.device.create_buffer(&BufferDescriptor { label: Some("readback"), size: (row * h) as u64, usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            t.as_image_copy(),
            TexelCopyBufferInfo { buffer: &buf, layout: TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) } },
            t.size(),
        );
        self.queue.submit([enc.finish()]);
        buf.map_async(MapMode::Read, .., |r| r.expect("readback map"));
        self.device.poll(PollType::Wait { submission_index: None, timeout: None }).expect("device poll");
        let data = buf.get_mapped_range(..).expect("mapped");
        (0..h).flat_map(|y| data[(y * row) as usize..(y * row + w * bpp) as usize].to_vec()).collect()
    }
}

pub const VF: ShaderStages = ShaderStages::VERTEX_FRAGMENT;
pub const FS: ShaderStages = ShaderStages::FRAGMENT;
pub const CS: ShaderStages = ShaderStages::COMPUTE;
pub const ALL: ShaderStages = ShaderStages::VERTEX_FRAGMENT.union(ShaderStages::COMPUTE);

pub fn uniform() -> BindingType {
    BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }
}
pub fn store(read_only: bool) -> BindingType {
    BindingType::Buffer { ty: BufferBindingType::Storage { read_only }, has_dynamic_offset: false, min_binding_size: None }
}
pub fn tex(filter: bool) -> BindingType {
    BindingType::Texture { sample_type: TextureSampleType::Float { filterable: filter }, view_dimension: TextureViewDimension::D2, multisampled: false }
}
pub fn depth_tex() -> BindingType {
    BindingType::Texture { sample_type: TextureSampleType::Depth, view_dimension: TextureViewDimension::D2, multisampled: false }
}
pub fn samp() -> BindingType {
    BindingType::Sampler(SamplerBindingType::Filtering)
}
pub fn tlas() -> BindingType {
    BindingType::AccelerationStructure { vertex_return: false }
}
pub fn image_out(format: TextureFormat) -> BindingType {
    BindingType::StorageTexture { access: StorageTextureAccess::WriteOnly, format, view_dimension: TextureViewDimension::D2 }
}
pub fn view(t: &Texture) -> TextureView {
    t.create_view(&Default::default())
}
pub fn mip_view(t: &Texture, mip: u32) -> TextureView {
    t.create_view(&TextureViewDescriptor { base_mip_level: mip, mip_level_count: Some(1), ..Default::default() })
}
