//! Native `wgpu` Hardware-Accelerated 3D Viewport for ViceForge Studio.
//! Renders GTA VI 3D models (`.zdr`/`.zdd`/`.zft`) AND 3D World Map placements (`.zmap`)
//! with smooth orbit/pan/zoom controls, Night-studio rim lighting, wireframe & normals modes.

use bytemuck::{Pod, Zeroable};
use egui_wgpu::CallbackTrait;
use glam::{Mat4, Vec3};
use std::{collections::HashMap, ops::Range, sync::Arc};
use viceforge_formats::mapdata::EntityPlacement;
use viceforge_formats::model::Drawable;
use viceforge_formats::DecodedImage;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Vertex3D {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
    pub uv: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Uniforms {
    mvp: [[f32; 4]; 4],
    mode: u32, // 0 = shaded, 1 = normals, 2 = flat/wire
    _pad: [u32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShadingMode {
    NightStudio,
    Normals,
    Solid,
    Wireframe,
}

#[derive(Clone, Debug)]
pub struct Camera3D {
    pub target: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
}

impl Default for Camera3D {
    fn default() -> Self {
        Self {
            target: Vec3::ZERO,
            yaw: 0.7,
            pitch: 0.45,
            distance: 12.0,
        }
    }
}

impl Camera3D {
    pub fn eye(&self) -> Vec3 {
        let cp = self.pitch.cos();
        let dir = Vec3::new(self.yaw.cos() * cp, self.pitch.sin(), self.yaw.sin() * cp);
        self.target + dir * self.distance.max(0.2)
    }

    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        let view = Mat4::look_at_rh(self.eye(), self.target, Vec3::Y);
        let near = (self.distance * 0.002).clamp(0.05, 5.0);
        let far = (self.distance * 40.0).max(5000.0);
        let proj = Mat4::perspective_rh(45.0_f32.to_radians(), aspect.max(0.1), near, far);
        proj * view
    }

    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.yaw += dx * 0.008;
        self.pitch = (self.pitch + dy * 0.008).clamp(-1.52, 1.52);
    }

    pub fn pan(&mut self, dx: f32, dy: f32) {
        let forward = (self.target - self.eye()).normalize_or_zero();
        let right = forward.cross(Vec3::Y).normalize_or_zero();
        let up = right.cross(forward).normalize_or_zero();
        let speed = self.distance * 0.0018;
        self.target -= right * dx * speed;
        self.target += up * dy * speed;
    }

    pub fn zoom(&mut self, scroll_delta: f32) {
        let factor = (1.0 - scroll_delta * 0.0015).clamp(0.5, 1.8);
        self.distance = (self.distance * factor).clamp(0.25, 25_000.0);
    }
}

#[derive(Clone, Debug)]
pub struct SceneMesh {
    pub id: u64,
    pub vertices: Vec<Vertex3D>,
    pub indices: Vec<u32>,
    materials: Vec<(Range<u32>, Option<u64>)>,
    pub diffuse: HashMap<u64, Arc<DecodedImage>>,
    pub center: Vec3,
    pub radius: f32,
    pub tri_count: usize,
    pub vert_count: usize,
}

impl SceneMesh {
    /// Build a renderable 3D mesh from parsed GTA VI Drawables (`.zdr`/`.zdd`/`.zft`).
    /// Converts GTA Z-up coordinates into Y-up viewport space and computes crisp face normals.
    pub fn from_drawables(id: u64, drawables: &[Drawable]) -> Self {
        Self::from_drawables_styled(id, drawables, 0.0, [1.0, 1.0, 1.0], &[])
    }

    /// Build a renderable 3D mesh with interactive 360° showroom styling:
    /// - `explode` (`0.0..=1.0`): spreads parts radially outward from center (vice-lens "Take it apart"!)
    /// - `tint` (`[r, g, b]`): multiplies vertex color (vehicle paint tint!)
    /// - `hidden_parts`: optional per-part visibility flags (true = hidden)
    pub fn from_drawables_styled(
        id: u64,
        drawables: &[Drawable],
        explode: f32,
        tint: [f32; 3],
        hidden_parts: &[bool],
    ) -> Self {
        let mut g_min = Vec3::splat(f32::INFINITY);
        let mut g_max = Vec3::splat(f32::NEG_INFINITY);
        for d in drawables {
            for g in &d.geometries {
                for p in &g.positions {
                    let v = Vec3::new(p[0], p[2], -p[1]);
                    if v.is_finite() {
                        g_min = g_min.min(v);
                        g_max = g_max.max(v);
                    }
                }
            }
        }
        let global_center = if g_min.x.is_finite() {
            (g_min + g_max) * 0.5
        } else {
            Vec3::ZERO
        };
        let global_radius = if g_min.x.is_finite() {
            ((g_max - g_min).length() * 0.5).max(0.5)
        } else {
            1.0
        };

        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);

        let mut materials = Vec::new();
        let mut part_idx = 0usize;
        for d in drawables {
            for g in &d.geometries {
                let is_hidden = hidden_parts.get(part_idx).copied().unwrap_or(false);
                part_idx += 1;
                if is_hidden {
                    continue;
                }

                let part_offset = if explode > 0.001 && !g.positions.is_empty() {
                    let mut psum = Vec3::ZERO;
                    let mut pcnt = 0.0f32;
                    for p in &g.positions {
                        let v = Vec3::new(p[0], p[2], -p[1]);
                        if v.is_finite() {
                            psum += v;
                            pcnt += 1.0;
                        }
                    }
                    let pcenter = if pcnt > 0.0 { psum / pcnt } else { global_center };
                    let dir = pcenter - global_center;
                    if dir.length_squared() > 1e-4 {
                        dir.normalize() * (explode * global_radius * 0.85)
                    } else {
                        Vec3::Y * (explode * global_radius * 0.25)
                    }
                } else {
                    Vec3::ZERO
                };

                let start = indices.len() as u32;
                let uvs = g.uvs.as_ref().filter(|uv| uv.len() == g.positions.len());
                let diffuse = uvs.and_then(|_| d.diffuse.get(g.shader).copied().flatten());
                for tri in g.indices.chunks_exact(3) {
                    let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
                    if i0 >= g.positions.len() || i1 >= g.positions.len() || i2 >= g.positions.len()
                    {
                        continue;
                    }
                    let p0 = Vec3::new(g.positions[i0][0], g.positions[i0][2], -g.positions[i0][1]) + part_offset;
                    let p1 = Vec3::new(g.positions[i1][0], g.positions[i1][2], -g.positions[i1][1]) + part_offset;
                    let p2 = Vec3::new(g.positions[i2][0], g.positions[i2][2], -g.positions[i2][1]) + part_offset;
                    if !p0.is_finite() || !p1.is_finite() || !p2.is_finite() {
                        continue;
                    }
                    let n = (p1 - p0).cross(p2 - p0).normalize_or_zero();
                    let n = if n.length_squared() < 1e-6 {
                        Vec3::Y
                    } else {
                        n
                    };

                    for (p, i) in [(p0, i0), (p1, i1), (p2, i2)] {
                        min = min.min(p);
                        max = max.max(p);
                        indices.push(vertices.len() as u32);
                        vertices.push(Vertex3D {
                            pos: p.to_array(),
                            normal: n.to_array(),
                            color: [0.78 * tint[0], 0.78 * tint[1], 0.78 * tint[2]],
                            uv: uvs.map_or([0.0; 2], |uv| uv[i]),
                        });
                    }
                }
                let end = indices.len() as u32;
                if start != end {
                    materials.push((start..end, diffuse));
                }
            }
        }

        let (center, radius) = if min.x.is_finite() {
            let c = (min + max) * 0.5;
            let r = (max - min).length() * 0.5;
            (c, r.max(0.5))
        } else {
            (global_center, global_radius)
        };

        let tri_count = indices.len() / 3;
        let vert_count = vertices.len();
        Self {
            id,
            vertices,
            indices,
            materials,
            diffuse: HashMap::new(),
            center,
            radius,
            tri_count,
            vert_count,
        }
    }

    pub fn from_archetypes(
        id: u64,
        archetypes: &[viceforge_formats::mapdata::ArchetypeInfo],
    ) -> Self {
        let drawables = archetypes
            .iter()
            .take(2000)
            .filter_map(|a| {
                let lo = Vec3::from_array(a.bb_min);
                let hi = Vec3::from_array(a.bb_max);
                (lo.is_finite() && hi.is_finite() && lo.cmple(hi).all())
                    .then(|| viceforge_formats::bounds::box_geometry(lo, hi))
            })
            .collect();
        Self::from_drawables(
            id,
            &[Drawable {
                geometries: drawables,
                diffuse: Vec::new(),
            }],
        )
    }

    /// Build a 3D World Map scene from `.zmap` EntityPlacements (renders scaled 3D cubes
    /// colored by elevation so the entire map layout can be orbited in 3D!).
    pub fn from_map_entities(id: u64, entities: &[EntityPlacement], max_entities: usize) -> Self {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);

        let step = (entities.len() / max_entities.max(1)).max(1);
        for ent in entities.iter().step_by(step).take(max_entities) {
            let p = Vec3::new(ent.pos[0], ent.pos[2], -ent.pos[1]);
            min = min.min(p);
            max = max.max(p);
            let h_norm = ((ent.pos[2] + 50.0) / 300.0).clamp(0.0, 1.0);
            // Cyan -> Violet -> Amber elevation gradient
            let color = [
                0.22 + 0.65 * h_norm,
                0.75 - 0.25 * h_norm,
                0.96 - 0.20 * h_norm,
            ];
            let sxy = (ent.scale_xy * 1.4).clamp(0.6, 12.0);
            let sz = (ent.scale_z * 1.4).clamp(0.6, 12.0);
            push_box(
                &mut vertices,
                &mut indices,
                p,
                Vec3::new(sxy, sz, sxy),
                color,
            );
        }

        let (center, radius) = if min.x.is_finite() {
            let c = (min + max) * 0.5;
            let r = (max - min).length() * 0.5;
            (c, r.max(20.0))
        } else {
            (Vec3::ZERO, 50.0)
        };

        let materials = vec![(0..indices.len() as u32, None)];
        let tri_count = indices.len() / 3;
        let vert_count = vertices.len();
        Self {
            id,
            vertices,
            indices,
            materials,
            diffuse: HashMap::new(),
            center,
            radius,
            tri_count,
            vert_count,
        }
    }
}

fn push_box(
    verts: &mut Vec<Vertex3D>,
    indices: &mut Vec<u32>,
    center: Vec3,
    half: Vec3,
    color: [f32; 3],
) {
    let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
        (
            [0.0, 1.0, 0.0],
            [
                [-half.x, half.y, -half.z],
                [-half.x, half.y, half.z],
                [half.x, half.y, half.z],
                [half.x, half.y, -half.z],
            ],
        ),
        (
            [0.0, -1.0, 0.0],
            [
                [-half.x, -half.y, -half.z],
                [half.x, -half.y, -half.z],
                [half.x, -half.y, half.z],
                [-half.x, -half.y, half.z],
            ],
        ),
        (
            [1.0, 0.0, 0.0],
            [
                [half.x, -half.y, -half.z],
                [half.x, half.y, -half.z],
                [half.x, half.y, half.z],
                [half.x, -half.y, half.z],
            ],
        ),
        (
            [-1.0, 0.0, 0.0],
            [
                [-half.x, -half.y, -half.z],
                [-half.x, -half.y, half.z],
                [-half.x, half.y, half.z],
                [-half.x, half.y, -half.z],
            ],
        ),
        (
            [0.0, 0.0, 1.0],
            [
                [-half.x, -half.y, half.z],
                [half.x, -half.y, half.z],
                [half.x, half.y, half.z],
                [-half.x, half.y, half.z],
            ],
        ),
        (
            [0.0, 0.0, -1.0],
            [
                [-half.x, -half.y, -half.z],
                [-half.x, half.y, -half.z],
                [half.x, half.y, -half.z],
                [half.x, -half.y, -half.z],
            ],
        ),
    ];

    for (normal, corners) in faces {
        let base = verts.len() as u32;
        for c in corners {
            verts.push(Vertex3D {
                pos: [center.x + c[0], center.y + c[1], center.z + c[2]],
                normal,
                color,
                uv: [0.0; 2],
            });
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}

const SHADER_WGSL: &str = r#"
struct Uniforms {
    mvp: mat4x4<f32>,
    mode: u32,
    _p0: u32,
    _p1: u32,
    _p2: u32,
};

@group(0) @binding(0)
var<uniform> u: Uniforms;

@group(1) @binding(0) var diffuse_map: texture_2d<f32>;
@group(1) @binding(1) var diffuse_sampler: sampler;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) uv: vec2<f32>,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

@vertex
fn vs_main(in: VsIn) -> VsOut {
    var out: VsOut;
    out.clip_pos = u.mvp * vec4<f32>(in.pos, 1.0);
    out.normal = in.normal;
    out.color = in.color;
    out.uv = in.uv;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let albedo = textureSample(diffuse_map, diffuse_sampler, in.uv);
    let n = normalize(in.normal);
    if (u.mode == 1u) {
        return vec4<f32>(n * 0.5 + vec3<f32>(0.5), 1.0);
    }
    if (u.mode == 3u) {
        return vec4<f32>(0.50, 0.76, 0.85, 1.0);
    }
    var color = in.color;
    if (u.mode == 0u) {
        if (albedo.a < 0.3) { discard; }
        color *= albedo.rgb;
    }
    // Night Studio 3-point lighting: cool key + violet rim + soft ambient
    let key_dir = normalize(vec3<f32>(0.6, 0.85, 0.5));
    let rim_dir = normalize(vec3<f32>(-0.7, 0.3, -0.6));
    let ndl = max(dot(n, key_dir), 0.0);
    let rim = max(dot(n, rim_dir), 0.0);
    let lit = color * (0.44 + 0.56 * ndl) + vec3<f32>(0.13) * rim;
    return vec4<f32>(lit, 1.0);
}
"#;

pub struct GpuRendererResources {
    pipeline: wgpu::RenderPipeline,
    wire_pipeline: wgpu::RenderPipeline,
    composite: wgpu::RenderPipeline,
    texture_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    fallback: wgpu::BindGroup,
    materials: HashMap<u64, wgpu::BindGroup>,
    target: Option<ViewportTarget>,
    target_format: wgpu::TextureFormat,
    uniform_buf: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    vertex_buf: Option<wgpu::Buffer>,
    index_buf: Option<wgpu::Buffer>,
    wire_buf: Option<wgpu::Buffer>,
    uploaded_mesh_id: u64,
}

impl GpuRendererResources {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target_format: wgpu::TextureFormat,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("viceforge_3d_shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER_WGSL.into()),
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("viceforge_3d_bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("viceforge_3d_uniforms"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("viceforge_3d_bg"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            }],
        });

        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Viewport texture"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let fallback = upload_texture(device, queue, &texture_layout, &sampler, [1, 1], &[255; 4]);

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("viceforge_3d_pl"),
            bind_group_layouts: &[&bind_group_layout, &texture_layout],
            push_constant_ranges: &[],
        });

        let make_pipeline = |topology| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("viceforge_3d_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex3D>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x2],
                }],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        })
        };

        let pipeline = make_pipeline(wgpu::PrimitiveTopology::TriangleList);
        let wire_pipeline = make_pipeline(wgpu::PrimitiveTopology::LineList);
        let blit = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Viewport composite"),
            source: wgpu::ShaderSource::Wgsl(include_str!("viewport_blit.wgsl").into()),
        });
        let blit_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&texture_layout],
            push_constant_ranges: &[],
        });
        let composite = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Viewport composite"),
            layout: Some(&blit_layout),
            vertex: wgpu::VertexState {
                module: &blit,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &blit,
                entry_point: Some("fs_main"),
                targets: &[Some(target_format.into())],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });

        Self {
            pipeline,
            wire_pipeline,
            composite,
            texture_layout,
            sampler,
            fallback,
            materials: HashMap::new(),
            target: None,
            target_format,
            uniform_buf,
            bind_group,
            vertex_buf: None,
            index_buf: None,
            wire_buf: None,
            uploaded_mesh_id: 0,
        }
    }
}

struct ViewportTarget {
    size: [u32; 2],
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
    bind: wgpu::BindGroup,
}

fn image_view(
    device: &wgpu::Device,
    [width, height]: [u32; 2],
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ViceForge viewport image"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

fn bind_texture(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    view: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

fn upload_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    size: [u32; 2],
    rgba: &[u8],
) -> wgpu::BindGroup {
    let image = image_view(
        device,
        size,
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
    );
    queue.write_texture(
        image.as_image_copy(),
        rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size[0] * 4),
            rows_per_image: None,
        },
        image.size(),
    );
    bind_texture(
        device,
        layout,
        sampler,
        &image.create_view(&Default::default()),
    )
}

pub struct ViewportCallback {
    pub mesh: Arc<SceneMesh>,
    pub mvp: Mat4,
    pub shading: ShadingMode,
    pub rect: egui::Rect,
}

impl CallbackTrait for ViewportCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen: &egui_wgpu::ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        use wgpu::util::DeviceExt;
        let Some(res) = resources.get_mut::<GpuRendererResources>() else {
            return Vec::new();
        };
        if self.mesh.indices.is_empty() {
            return Vec::new();
        }

        let limit = device.limits().max_texture_dimension_2d;
        let size = [self.rect.width(), self.rect.height()]
            .map(|points| ((points * screen.pixels_per_point).round() as u32).clamp(1, limit));
        if res.target.as_ref().is_none_or(|t| t.size != size) {
            let color = image_view(
                device,
                size,
                res.target_format,
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            )
            .create_view(&Default::default());
            let depth = image_view(
                device,
                size,
                wgpu::TextureFormat::Depth32Float,
                wgpu::TextureUsages::RENDER_ATTACHMENT,
            )
            .create_view(&Default::default());
            let bind = bind_texture(device, &res.texture_layout, &res.sampler, &color);
            res.target = Some(ViewportTarget {
                size,
                color,
                depth,
                bind,
            });
        }

        let mode = match self.shading {
            ShadingMode::NightStudio => 0,
            ShadingMode::Normals => 1,
            ShadingMode::Solid => 2,
            ShadingMode::Wireframe => 3,
        };
        let uniforms = Uniforms {
            mvp: self.mvp.to_cols_array_2d(),
            mode,
            _pad: [0; 3],
        };
        queue.write_buffer(&res.uniform_buf, 0, bytemuck::bytes_of(&uniforms));

        if res.uploaded_mesh_id != self.mesh.id {
            let upload = |contents, usage| {
                device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: None,
                    contents,
                    usage,
                })
            };
            res.vertex_buf = Some(upload(
                bytemuck::cast_slice(&self.mesh.vertices),
                wgpu::BufferUsages::VERTEX,
            ));
            res.index_buf = Some(upload(
                bytemuck::cast_slice(&self.mesh.indices),
                wgpu::BufferUsages::INDEX,
            ));
            res.wire_buf = None;
            res.materials.clear();
            for (&hash, img) in &self.mesh.diffuse {
                if img.width > 0
                    && img.height > 0
                    && img.width <= limit
                    && img.height <= limit
                    && img.rgba.len() == img.width as usize * img.height as usize * 4
                {
                    let bind = upload_texture(
                        device,
                        queue,
                        &res.texture_layout,
                        &res.sampler,
                        [img.width, img.height],
                        &img.rgba,
                    );
                    res.materials.insert(hash, bind);
                }
            }
            res.uploaded_mesh_id = self.mesh.id;
        }
        let wire = self.shading == ShadingMode::Wireframe;
        if wire && res.wire_buf.is_none() {
            let edges: Vec<u32> = self
                .mesh
                .indices
                .chunks_exact(3)
                .flat_map(|t| [t[0], t[1], t[1], t[2], t[2], t[0]])
                .collect();
            res.wire_buf = Some(
                device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Mesh wireframe"),
                    contents: bytemuck::cast_slice(&edges),
                    usage: wgpu::BufferUsages::INDEX,
                }),
            );
        }
        let target = res.target.as_ref().unwrap();
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ViceForge viewport"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target.color,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.045,
                        g: 0.055,
                        b: 0.078,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &target.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_pipeline(if wire {
            &res.wire_pipeline
        } else {
            &res.pipeline
        });
        pass.set_bind_group(0, &res.bind_group, &[]);
        pass.set_vertex_buffer(0, res.vertex_buf.as_ref().unwrap().slice(..));
        if wire {
            pass.set_bind_group(1, &res.fallback, &[]);
            pass.set_index_buffer(
                res.wire_buf.as_ref().unwrap().slice(..),
                wgpu::IndexFormat::Uint32,
            );
            pass.draw_indexed(0..self.mesh.indices.len() as u32 * 2, 0, 0..1);
        } else {
            pass.set_index_buffer(
                res.index_buf.as_ref().unwrap().slice(..),
                wgpu::IndexFormat::Uint32,
            );
            for (range, hash) in &self.mesh.materials {
                pass.set_bind_group(
                    1,
                    hash.and_then(|h| res.materials.get(&h))
                        .unwrap_or(&res.fallback),
                    &[],
                );
                pass.draw_indexed(range.clone(), 0, 0..1);
            }
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        resources: &egui_wgpu::CallbackResources,
    ) {
        if self.mesh.indices.is_empty() {
            return;
        }
        if let Some(res) = resources.get::<GpuRendererResources>() {
            if let Some(target) = &res.target {
                render_pass.set_pipeline(&res.composite);
                render_pass.set_bind_group(0, &target.bind, &[]);
                render_pass.draw(0..3, 0..1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, PaintCallbackInfo, Rect};

    #[test]
    #[ignore = "requires a wgpu adapter"]
    fn viewport_depth_and_diffuse_on_gpu() {
        let instance = wgpu::Instance::default();
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
                .expect("wgpu adapter");
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default(), None)).unwrap();
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut resources = egui_wgpu::CallbackResources::default();
        resources.insert(GpuRendererResources::new(&device, &queue, format));

        let mut vertices = Vec::new();
        for depth in [0.2, 0.8] {
            for [x, y] in [[-0.8, -0.8], [0.8, -0.8], [0.0, 0.8]] {
                vertices.push(Vertex3D {
                    pos: [x, y, depth],
                    normal: [0.0, 0.0, 1.0],
                    color: [1.0; 3],
                    uv: [0.5; 2],
                });
            }
        }
        let picture = |rgba| {
            Arc::new(DecodedImage {
                name: String::new(),
                width: 1,
                height: 1,
                format_label: String::new(),
                mips: 1,
                mip_level: 0,
                rgba,
            })
        };
        let mesh = Arc::new(SceneMesh {
            id: 1,
            vertices,
            indices: (0..6).collect(),
            materials: vec![(0..3, Some(1)), (3..6, Some(2))],
            diffuse: [
                (1, picture(vec![0, 255, 0, 255])),
                (2, picture(vec![255, 0, 0, 255])),
            ]
            .into(),
            center: Vec3::ZERO,
            radius: 1.0,
            tri_count: 2,
            vert_count: 6,
        });
        let rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(64.0, 64.0));
        let callback = ViewportCallback {
            mesh,
            mvp: Mat4::IDENTITY,
            shading: ShadingMode::NightStudio,
            rect,
        };
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [64, 64],
            pixels_per_point: 1.0,
        };
        let mut encoder = device.create_command_encoder(&Default::default());
        callback.prepare(&device, &queue, &screen, &mut encoder, &mut resources);

        let output = image_view(
            &device,
            [64, 64],
            format,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        let view = output.create_view(&Default::default());
        {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                })
                .forget_lifetime();
            callback.paint(
                PaintCallbackInfo {
                    viewport: rect,
                    clip_rect: rect,
                    pixels_per_point: 1.0,
                    screen_size_px: [64, 64],
                },
                &mut pass,
                &resources,
            );
        }
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 64 * 64 * 4,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            output.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(256),
                    rows_per_image: Some(64),
                },
            },
            output.size(),
        );
        queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            tx.send(result).unwrap();
        });
        let _ = device.poll(wgpu::Maintain::Wait);
        rx.recv().unwrap().unwrap();
        let bytes = slice.get_mapped_range();
        let i = (32 * 64 + 32) * 4;
        assert!(
            bytes[i + 1] > 100 && bytes[i] < 40,
            "center pixel {:?}",
            &bytes[i..i + 4]
        );
    }
}
