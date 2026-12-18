#![allow(dead_code)]

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use egui_wgpu::ScreenDescriptor;
use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;
use winit::window::Window;

use crate::character_asset::{MAX_BONES, SkinnedVertex};
use crate::game_objects::nature_object::NatureKind;
use crate::item::ItemType;
use crate::pbr_model_asset::{PbrModelAsset, PbrTextureSet, PbrVertex};
use crate::render_culling::{Frustum, OptConfig, RenderStats};
use crate::scene::Scene;
use crate::static_model_asset::StaticModelAsset;
use crate::system_info::SystemInfo;
use crate::textured_model_asset::{TexturedModelAsset, TexturedVertex, VillageTextureArray};

const MAX_ITEM_DRAWS: usize = 128;
const MAX_SKINNED_DRAWS: usize = 64;
const MAX_ENEMY_INSTANCES: usize = 1024;
const MAX_NATURE_DRAWS: usize = 2048;
const MAX_BUILDING_DRAWS: usize = 1024;
const MAX_PBR_DRAWS: usize = 512;
const MODEL_STRIDE: usize = 256;
const BONE_STRIDE: usize = MAX_BONES * 64;

const SHADOW_MAP_SIZE: u32 = 2048;
const CASCADE_COUNT: usize = 3;
const CASCADE_SPLITS: [f32; CASCADE_COUNT] = [22.0, 65.0, 160.0];

const GRASS_GRID_DIM: u32 = 96;
const MAX_GRASS_INSTANCES: usize = 32768;

const TREE_KIND_COUNT: usize = 7;
const BILLBOARD_VIEWS: usize = 4;
const BILLBOARD_LAYERS: u32 = (TREE_KIND_COUNT * BILLBOARD_VIEWS) as u32;
const BILLBOARD_SIZE: u32 = 128;
const BILLBOARD_MIPS: u32 = 5;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
    color: [f32; 3],
}

impl Vertex {
    fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 3]>() as wgpu::BufferAddress,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 6]>() as wgpu::BufferAddress,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x3,
                },
            ],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GrassParams {
    half_extent: f32,
    grid_size: u32,
    grass_distance: f32,
    time: f32,
    cam_x: f32,
    cam_z: f32,
    grid_dim: u32,
    _pad: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GrassInstance {
    pos_scale: [f32; 4],
    rot_hue: [f32; 4],
}

impl GrassInstance {
    fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<GrassInstance>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 3,
                    format: wgpu::VertexFormat::Float32x4,
                },
                wgpu::VertexAttribute {
                    offset: 16,
                    shader_location: 4,
                    format: wgpu::VertexFormat::Float32x4,
                },
            ],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BillboardInstance {
    pos_scale: [f32; 4],
    kind_yaw: [f32; 4],
}

impl BillboardInstance {
    fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<BillboardInstance>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x4,
                },
                wgpu::VertexAttribute {
                    offset: 16,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x4,
                },
            ],
        }
    }
}

#[derive(Clone, Copy, Default)]
struct TreeBillboardInfo {
    min_y: f32,
    half_w: f32,
    height: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SkinnedInstanceRaw {
    model: [[f32; 4]; 4],
    bone_base: u32,
    _pad: [u32; 3],
}

impl SkinnedInstanceRaw {
    fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<SkinnedInstanceRaw>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 7,
                    format: wgpu::VertexFormat::Float32x4,
                },
                wgpu::VertexAttribute {
                    offset: 16,
                    shader_location: 8,
                    format: wgpu::VertexFormat::Float32x4,
                },
                wgpu::VertexAttribute {
                    offset: 32,
                    shader_location: 9,
                    format: wgpu::VertexFormat::Float32x4,
                },
                wgpu::VertexAttribute {
                    offset: 48,
                    shader_location: 10,
                    format: wgpu::VertexFormat::Float32x4,
                },
                wgpu::VertexAttribute {
                    offset: 64,
                    shader_location: 11,
                    format: wgpu::VertexFormat::Uint32,
                },
            ],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct InstanceRaw {
    model: [[f32; 4]; 4],
}

impl InstanceRaw {
    fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<InstanceRaw>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 3,
                    format: wgpu::VertexFormat::Float32x4,
                },
                wgpu::VertexAttribute {
                    offset: 16,
                    shader_location: 4,
                    format: wgpu::VertexFormat::Float32x4,
                },
                wgpu::VertexAttribute {
                    offset: 32,
                    shader_location: 5,
                    format: wgpu::VertexFormat::Float32x4,
                },
                wgpu::VertexAttribute {
                    offset: 48,
                    shader_location: 6,
                    format: wgpu::VertexFormat::Float32x4,
                },
            ],
        }
    }

    fn layout_loc5() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<InstanceRaw>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 5,
                    format: wgpu::VertexFormat::Float32x4,
                },
                wgpu::VertexAttribute {
                    offset: 16,
                    shader_location: 6,
                    format: wgpu::VertexFormat::Float32x4,
                },
                wgpu::VertexAttribute {
                    offset: 32,
                    shader_location: 7,
                    format: wgpu::VertexFormat::Float32x4,
                },
                wgpu::VertexAttribute {
                    offset: 48,
                    shader_location: 8,
                    format: wgpu::VertexFormat::Float32x4,
                },
            ],
        }
    }
}

fn textured_vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<TexturedVertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &[
            wgpu::VertexAttribute {
                offset: 0,
                shader_location: 0,
                format: wgpu::VertexFormat::Float32x3,
            },
            wgpu::VertexAttribute {
                offset: 12,
                shader_location: 1,
                format: wgpu::VertexFormat::Float32x3,
            },
            wgpu::VertexAttribute {
                offset: 24,
                shader_location: 2,
                format: wgpu::VertexFormat::Float32x2,
            },
            wgpu::VertexAttribute {
                offset: 32,
                shader_location: 3,
                format: wgpu::VertexFormat::Float32x3,
            },
            wgpu::VertexAttribute {
                offset: 44,
                shader_location: 4,
                format: wgpu::VertexFormat::Uint32,
            },
        ],
    }
}

fn textured_shadow_vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<TexturedVertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &[wgpu::VertexAttribute {
            offset: 0,
            shader_location: 0,
            format: wgpu::VertexFormat::Float32x3,
        }],
    }
}

fn pbr_vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<PbrVertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &[
            wgpu::VertexAttribute {
                offset: 0,
                shader_location: 0,
                format: wgpu::VertexFormat::Float32x3,
            },
            wgpu::VertexAttribute {
                offset: 12,
                shader_location: 1,
                format: wgpu::VertexFormat::Float32x3,
            },
            wgpu::VertexAttribute {
                offset: 24,
                shader_location: 2,
                format: wgpu::VertexFormat::Float32x4,
            },
            wgpu::VertexAttribute {
                offset: 40,
                shader_location: 3,
                format: wgpu::VertexFormat::Float32x2,
            },
            wgpu::VertexAttribute {
                offset: 48,
                shader_location: 4,
                format: wgpu::VertexFormat::Uint32,
            },
        ],
    }
}

fn pbr_shadow_vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<PbrVertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &[wgpu::VertexAttribute {
            offset: 0,
            shader_location: 0,
            format: wgpu::VertexFormat::Float32x3,
        }],
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SceneUniform {
    view_proj: [[f32; 4]; 4],
    light_view_proj: [[[f32; 4]; 4]; CASCADE_COUNT],
    cascade_splits: [f32; 4],
    light_dir: [f32; 4],
    camera_pos: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct LightUniform {
    view_proj: [[f32; 4]; 4],
    wind: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ModelUniform {
    model: [[f32; 4]; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BonesUniform {
    bones: [[[f32; 4]; 4]; MAX_BONES],
}

fn skinned_vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<SkinnedVertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &[
            wgpu::VertexAttribute {
                offset: 0,
                shader_location: 0,
                format: wgpu::VertexFormat::Float32x3,
            },
            wgpu::VertexAttribute {
                offset: 12,
                shader_location: 1,
                format: wgpu::VertexFormat::Float32x3,
            },
            wgpu::VertexAttribute {
                offset: 24,
                shader_location: 2,
                format: wgpu::VertexFormat::Float32x3,
            },
            wgpu::VertexAttribute {
                offset: 36,
                shader_location: 3,
                format: wgpu::VertexFormat::Uint32x4,
            },
            wgpu::VertexAttribute {
                offset: 52,
                shader_location: 4,
                format: wgpu::VertexFormat::Float32x4,
            },
            wgpu::VertexAttribute {
                offset: 68,
                shader_location: 5,
                format: wgpu::VertexFormat::Float32x2,
            },
            wgpu::VertexAttribute {
                offset: 76,
                shader_location: 6,
                format: wgpu::VertexFormat::Uint32,
            },
        ],
    }
}

struct MeshGpu {
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    num_indices: u32,
}

pub struct Renderer {
    pub surface: wgpu::Surface<'static>,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub config: wgpu::SurfaceConfiguration,
    pub supported_present_modes: Vec<wgpu::PresentMode>,
    pub egui_renderer: egui_wgpu::Renderer,
    pub system_info: SystemInfo,

    depth_view: wgpu::TextureView,
    shadow_array_view: wgpu::TextureView,
    shadow_cascade_views: [wgpu::TextureView; CASCADE_COUNT],

    shadow_pipeline: wgpu::RenderPipeline,
    main_pipeline: wgpu::RenderPipeline,
    instanced_shadow_pipeline: wgpu::RenderPipeline,
    instanced_pipeline: wgpu::RenderPipeline,
    textured_shadow_pipeline: wgpu::RenderPipeline,
    textured_pipeline: wgpu::RenderPipeline,
    skinned_shadow_pipeline: wgpu::RenderPipeline,
    skinned_pipeline: wgpu::RenderPipeline,
    skinned_shadow_instanced_pipeline: wgpu::RenderPipeline,
    skinned_instanced_pipeline: wgpu::RenderPipeline,

    enemy_bones_storage_buffer: wgpu::Buffer,
    enemy_bones_bind_group: wgpu::BindGroup,
    enemy_instance_buffer: wgpu::Buffer,
    enemy_shadow_instance_buffer: wgpu::Buffer,
    enemy_bones_scratch: Vec<[[f32; 4]; 4]>,
    enemy_main_inst_scratch: Vec<SkinnedInstanceRaw>,
    enemy_shadow_inst_scratch: Vec<SkinnedInstanceRaw>,

    nature_instance_buffer: wgpu::Buffer,
    shadow_instance_buffers: [wgpu::Buffer; CASCADE_COUNT],
    main_nature_scratch: Vec<(usize, Mat4)>,
    shadow_nature_scratch: Vec<(usize, Mat4)>,
    instance_raw_scratch: Vec<InstanceRaw>,

    village_tex_bgl: wgpu::BindGroupLayout,
    village_sampler: wgpu::Sampler,
    village_tex_bind_group: wgpu::BindGroup,
    nature_tex_bind_group: wgpu::BindGroup,
    char_tex_bind_group: wgpu::BindGroup,
    village_meshes: Vec<MeshGpu>,
    village_bounds: Vec<(Vec3, f32)>,
    building_instance_buffer: wgpu::Buffer,
    building_shadow_buffers: [wgpu::Buffer; CASCADE_COUNT],
    main_building_scratch: Vec<(usize, Mat4)>,
    shadow_building_scratch: Vec<(usize, Mat4)>,

    pbr_shadow_pipeline: wgpu::RenderPipeline,
    pbr_pipeline: wgpu::RenderPipeline,
    pbr_tex_bgl: wgpu::BindGroupLayout,
    pbr_sampler: wgpu::Sampler,
    pbr_meshes: Vec<MeshGpu>,
    pbr_tex_bind_groups: Vec<wgpu::BindGroup>,
    pbr_bounds: Vec<(Vec3, f32)>,
    pbr_instance_buffer: wgpu::Buffer,
    pbr_shadow_buffers: [wgpu::Buffer; CASCADE_COUNT],
    main_pbr_scratch: Vec<(usize, Mat4)>,
    shadow_pbr_scratch: Vec<(usize, Mat4)>,

    light_uniform_buffer: wgpu::Buffer,
    light_bind_group: wgpu::BindGroup,

    scene_uniform_buffer: wgpu::Buffer,
    scene_bind_group: wgpu::BindGroup,

    terrain_model_buffer: wgpu::Buffer,
    terrain_model_bind_group: wgpu::BindGroup,

    player_model_buffer: wgpu::Buffer,
    player_model_bind_group: wgpu::BindGroup,

    bones_uniform_buffer: wgpu::Buffer,
    bones_bind_group: wgpu::BindGroup,

    dynamic_model_bgl: wgpu::BindGroupLayout,
    dynamic_model_buffer: wgpu::Buffer,
    dynamic_model_bind_group: wgpu::BindGroup,

    terrain_mesh: MeshGpu,
    cube_mesh: MeshGpu,
    skinned_player_mesh: Option<MeshGpu>,
    npc_female_mesh: Option<MeshGpu>,
    outfit_peasant_mesh: Option<MeshGpu>,
    outfit_ranger_mesh: Option<MeshGpu>,
    outfit_female_peasant_mesh: Option<MeshGpu>,
    outfit_female_ranger_mesh: Option<MeshGpu>,
    enemy_meshes: [Option<MeshGpu>; 5],
    item_meshes: [MeshGpu; 6],
    nature_meshes: Vec<Option<MeshGpu>>,
    grass_mesh: Option<MeshGpu>,

    grass_compute_pipeline: wgpu::ComputePipeline,
    grass_compute_bind_group: wgpu::BindGroup,
    grass_render_pipeline: wgpu::RenderPipeline,
    grass_params_buffer: wgpu::Buffer,
    terrain_heights_buffer: wgpu::Buffer,
    grass_instance_buffer: wgpu::Buffer,
    grass_indirect_buffer: wgpu::Buffer,

    billboard_pipeline: wgpu::RenderPipeline,
    billboard_bind_group_mip: wgpu::BindGroup,
    billboard_bind_group_nomip: wgpu::BindGroup,
    billboard_instance_buffer: wgpu::Buffer,
    billboard_scratch: Vec<BillboardInstance>,
    tree_billboard_info: [TreeBillboardInfo; TREE_KIND_COUNT],
}

impl Renderer {
    pub fn new(window: Arc<Window>, scene: &Scene) -> Self {
        let size = window.inner_size();
        let width = size.width.max(1);
        let height = size.height.max(1);

        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            ..Default::default()
        });

        let surface = instance
            .create_surface(window)
            .expect("Failed to create wgpu surface");

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))
        .expect("Failed to find a suitable GPU adapter");

        let adapter_info = adapter.get_info();
        let system_info = SystemInfo::from_adapter(&adapter_info);

        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("Main Device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                memory_hints: wgpu::MemoryHints::Performance,
            },
            None,
        ))
        .expect("Failed to create wgpu device");

        let surface_caps = surface.get_capabilities(&adapter);
        let supported_present_modes = surface_caps.present_modes.clone();
        log::info!("Supported present modes: {:?}", supported_present_modes);
        let format = surface_caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(surface_caps.formats[0]);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width,
            height,
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let egui_renderer = egui_wgpu::Renderer::new(&device, format, None, 1, false);

        let depth_view = Self::create_depth_view(&device, width, height);
        let (shadow_array_view, shadow_cascade_views) = Self::create_shadow_views(&device);

        let shadow_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Shadow Sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });

        let light_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Light BGL"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        let scene_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Scene BGL"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
            ],
        });

        let model_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Model BGL"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: std::num::NonZeroU64::new(64),
                },
                count: None,
            }],
        });

        let shadow_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Shadow Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/shadow.wgsl").into()),
        });

        let main_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Main Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/main.wgsl").into()),
        });

        let instanced_shadow_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Instanced Shadow Shader"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!("../shaders/shadow_instanced.wgsl").into(),
            ),
        });

        let instanced_main_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Instanced Main Shader"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!("../shaders/main_instanced.wgsl").into(),
            ),
        });

        let shadow_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Shadow Pipeline Layout"),
                bind_group_layouts: &[&light_bgl, &model_bgl],
                push_constant_ranges: &[],
            });

        let shadow_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Shadow Pipeline"),
            layout: Some(&shadow_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shadow_shader,
                entry_point: Some("vs_main"),
                buffers: &[Vertex::layout()],
                compilation_options: Default::default(),
            },
            fragment: None,
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: Some(wgpu::Face::Front),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 2.0,
                    clamp: 0.0,
                },
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });

        let main_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Main Pipeline Layout"),
            bind_group_layouts: &[&scene_bgl, &model_bgl],
            push_constant_ranges: &[],
        });

        let main_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Main Pipeline"),
            layout: Some(&main_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &main_shader,
                entry_point: Some("vs_main"),
                buffers: &[Vertex::layout()],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &main_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });

        let light_uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Light Uniform Buffer"),
            size: (CASCADE_COUNT * MODEL_STRIDE) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let light_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Light Bind Group"),
            layout: &light_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &light_uniform_buffer,
                    offset: 0,
                    size: std::num::NonZeroU64::new(80),
                }),
            }],
        });

        let instanced_shadow_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Instanced Shadow Pipeline Layout"),
                bind_group_layouts: &[&light_bgl],
                push_constant_ranges: &[],
            });

        let instanced_shadow_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Instanced Shadow Pipeline"),
                layout: Some(&instanced_shadow_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &instanced_shadow_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[Vertex::layout(), InstanceRaw::layout()],
                    compilation_options: Default::default(),
                },
                fragment: None,
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: Some(wgpu::Face::Front),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::LessEqual,
                    stencil: Default::default(),
                    bias: wgpu::DepthBiasState {
                        constant: 2,
                        slope_scale: 2.0,
                        clamp: 0.0,
                    },
                }),
                multisample: Default::default(),
                multiview: None,
                cache: None,
            });

        let instanced_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Instanced Main Pipeline Layout"),
                bind_group_layouts: &[&scene_bgl],
                push_constant_ranges: &[],
            });

        let instanced_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Instanced Main Pipeline"),
                layout: Some(&instanced_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &instanced_main_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[Vertex::layout(), InstanceRaw::layout()],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &instanced_main_shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::REPLACE),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: Some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::Less,
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview: None,
                cache: None,
            });

        let instance_buf_size = (MAX_NATURE_DRAWS * std::mem::size_of::<InstanceRaw>()) as u64;
        let nature_instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Nature Instance Buffer"),
            size: instance_buf_size,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shadow_instance_buffers = std::array::from_fn(|i| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(&format!("Shadow Instance Buffer {i}")),
                size: instance_buf_size,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });

        let village_tex_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Village Texture Array BGL"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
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

        let village_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Village Texture Sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let textured_shadow_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Textured Shadow Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/textured_shadow.wgsl").into()),
        });
        let textured_main_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Textured Instanced Main Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/textured_instanced.wgsl").into()),
        });

        let textured_shadow_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Textured Shadow Pipeline Layout"),
                bind_group_layouts: &[&light_bgl],
                push_constant_ranges: &[],
            });
        let textured_shadow_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Textured Shadow Pipeline"),
                layout: Some(&textured_shadow_layout),
                vertex: wgpu::VertexState {
                    module: &textured_shadow_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[textured_shadow_vertex_layout(), InstanceRaw::layout_loc5()],
                    compilation_options: Default::default(),
                },
                fragment: None,
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: Some(wgpu::Face::Front),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::LessEqual,
                    stencil: Default::default(),
                    bias: wgpu::DepthBiasState {
                        constant: 2,
                        slope_scale: 2.0,
                        clamp: 0.0,
                    },
                }),
                multisample: Default::default(),
                multiview: None,
                cache: None,
            });

        let skinned_shadow_instanced_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Skinned Shadow Instanced Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/skinned_shadow_instanced.wgsl").into()),
        });
        let skinned_instanced_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Skinned Instanced Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/skinned_instanced.wgsl").into()),
        });

        let enemy_bones_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Enemy Bones Storage BGL"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let enemy_bones_storage_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Enemy Bones Storage Buffer"),
            size: (MAX_ENEMY_INSTANCES * MAX_BONES * 64) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let enemy_bones_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Enemy Bones Storage BG"),
            layout: &enemy_bones_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: enemy_bones_storage_buffer.as_entire_binding(),
            }],
        });
        let enemy_inst_buf_size = (MAX_ENEMY_INSTANCES * std::mem::size_of::<SkinnedInstanceRaw>()) as u64;
        let enemy_instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Enemy Instance Buffer"),
            size: enemy_inst_buf_size,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let enemy_shadow_instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Enemy Shadow Instance Buffer"),
            size: enemy_inst_buf_size,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let skinned_shadow_instanced_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Skinned Shadow Instanced Layout"),
                bind_group_layouts: &[&light_bgl, &enemy_bones_bgl],
                push_constant_ranges: &[],
            });
        let skinned_shadow_instanced_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Skinned Shadow Instanced Pipeline"),
                layout: Some(&skinned_shadow_instanced_layout),
                vertex: wgpu::VertexState {
                    module: &skinned_shadow_instanced_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[skinned_vertex_layout(), SkinnedInstanceRaw::layout()],
                    compilation_options: Default::default(),
                },
                fragment: None,
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: Some(wgpu::Face::Front),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::LessEqual,
                    stencil: Default::default(),
                    bias: wgpu::DepthBiasState {
                        constant: 2,
                        slope_scale: 2.0,
                        clamp: 0.0,
                    },
                }),
                multisample: Default::default(),
                multiview: None,
                cache: None,
            });

        let skinned_instanced_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Skinned Instanced Layout"),
                bind_group_layouts: &[&scene_bgl, &enemy_bones_bgl, &village_tex_bgl],
                push_constant_ranges: &[],
            });
        let skinned_instanced_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Skinned Instanced Pipeline"),
                layout: Some(&skinned_instanced_layout),
                vertex: wgpu::VertexState {
                    module: &skinned_instanced_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[skinned_vertex_layout(), SkinnedInstanceRaw::layout()],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &skinned_instanced_shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::REPLACE),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: Some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::Less,
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview: None,
                cache: None,
            });

        let textured_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Textured Instanced Main Layout"),
                bind_group_layouts: &[&scene_bgl, &village_tex_bgl],
                push_constant_ranges: &[],
            });
        let textured_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Textured Instanced Main Pipeline"),
                layout: Some(&textured_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &textured_main_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[textured_vertex_layout(), InstanceRaw::layout_loc5()],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &textured_main_shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::REPLACE),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: Some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::Less,
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview: None,
                cache: None,
            });

        let village_tex_bind_group = Self::create_village_tex_bind_group(
            &device,
            &queue,
            &village_tex_bgl,
            &village_sampler,
            scene.village_textures.as_ref(),
        );
        let nature_tex_arr = VillageTextureArray::load_rel("nature/textures.evtxarr1");
        let nature_tex_bind_group = Self::create_village_tex_bind_group(
            &device,
            &queue,
            &village_tex_bgl,
            &village_sampler,
            nature_tex_arr.as_ref(),
        );
        let char_tex_arr = VillageTextureArray::load_rel("characters/textures.evtxarr1");
        let char_tex_bind_group = Self::create_village_tex_bind_group(
            &device,
            &queue,
            &village_tex_bgl,
            &village_sampler,
            char_tex_arr.as_ref(),
        );
        let building_buf_size = (MAX_BUILDING_DRAWS * std::mem::size_of::<InstanceRaw>()) as u64;
        let building_instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Building Instance Buffer"),
            size: building_buf_size,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let building_shadow_buffers = std::array::from_fn(|i| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(&format!("Building Shadow Instance Buffer {i}")),
                size: building_buf_size,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let (village_meshes, village_bounds) =
            Self::build_village_meshes(&device, &scene.village_models);

        let pbr_tex_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("PBR Texture BGL"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pbr_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("PBR Sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let pbr_shadow_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("PBR Shadow Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/pbr_shadow.wgsl").into()),
        });
        let pbr_main_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("PBR Instanced Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/pbr_instanced.wgsl").into()),
        });
        let pbr_shadow_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("PBR Shadow Layout"),
            bind_group_layouts: &[&light_bgl],
            push_constant_ranges: &[],
        });
        let pbr_shadow_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("PBR Shadow Pipeline"),
            layout: Some(&pbr_shadow_layout),
            vertex: wgpu::VertexState {
                module: &pbr_shadow_shader,
                entry_point: Some("vs_main"),
                buffers: &[pbr_shadow_vertex_layout(), InstanceRaw::layout_loc5()],
                compilation_options: Default::default(),
            },
            fragment: None,
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: Some(wgpu::Face::Front),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 2.0,
                    clamp: 0.0,
                },
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let pbr_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("PBR Main Layout"),
            bind_group_layouts: &[&scene_bgl, &pbr_tex_bgl],
            push_constant_ranges: &[],
        });
        let pbr_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("PBR Instanced Pipeline"),
            layout: Some(&pbr_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &pbr_main_shader,
                entry_point: Some("vs_main"),
                buffers: &[pbr_vertex_layout(), InstanceRaw::layout_loc5()],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &pbr_main_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let pbr_buf_size = (MAX_PBR_DRAWS * std::mem::size_of::<InstanceRaw>()) as u64;
        let pbr_instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("PBR Instance Buffer"),
            size: pbr_buf_size,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let pbr_shadow_buffers = std::array::from_fn(|i| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(&format!("PBR Shadow Instance Buffer {i}")),
                size: pbr_buf_size,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let (pbr_meshes, pbr_tex_bind_groups, pbr_bounds) = Self::build_pbr_gpu_assets(
            &device,
            &queue,
            &pbr_tex_bgl,
            &pbr_sampler,
            &scene.pbr_models,
            &scene.pbr_textures,
        );

        let scene_uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Scene Uniform Buffer"),
            contents: bytemuck::bytes_of(&SceneUniform {
                view_proj: Mat4::IDENTITY.to_cols_array_2d(),
                light_view_proj: [Mat4::IDENTITY.to_cols_array_2d(); CASCADE_COUNT],
                cascade_splits: [CASCADE_SPLITS[0], CASCADE_SPLITS[1], CASCADE_SPLITS[2], 1.0],
                light_dir: [0.0, -1.0, 0.0, 0.0],
                camera_pos: [0.0, 0.0, 0.0, 1.0],
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let scene_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Scene Bind Group"),
            layout: &scene_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: scene_uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&shadow_array_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&shadow_sampler),
                },
            ],
        });

        let identity_model = ModelUniform {
            model: Mat4::IDENTITY.to_cols_array_2d(),
        };

        let terrain_model_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Terrain Model Buffer"),
            contents: bytemuck::bytes_of(&identity_model),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let terrain_model_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Terrain Model BG"),
            layout: &model_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: terrain_model_buffer.as_entire_binding(),
            }],
        });

        let player_model_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Player Model Buffer"),
            contents: bytemuck::bytes_of(&identity_model),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let player_model_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Player Model BG"),
            layout: &model_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: player_model_buffer.as_entire_binding(),
            }],
        });

        let terrain_mesh = Self::upload_terrain_mesh(&device, scene);
        let cube_mesh = Self::create_cube_mesh(&device);
        let skinned_player_mesh = scene
            .player_asset
            .as_ref()
            .map(|asset| Self::upload_skinned_mesh(&device, asset));
        let npc_female_mesh = scene
            .npc_female_asset
            .as_ref()
            .map(|asset| Self::upload_skinned_mesh(&device, asset));
        let outfit_peasant_mesh = Scene::try_load_character_asset("outfit_peasant.evch")
            .map(|asset| Self::upload_skinned_mesh(&device, &asset));
        let outfit_ranger_mesh = Scene::try_load_character_asset("outfit_ranger.evch")
            .map(|asset| Self::upload_skinned_mesh(&device, &asset));
        let outfit_female_peasant_mesh = Scene::try_load_character_asset("outfit_female_peasant.evch")
            .map(|asset| Self::upload_skinned_mesh(&device, &asset));
        let outfit_female_ranger_mesh = Scene::try_load_character_asset("outfit_female_ranger.evch")
            .map(|asset| Self::upload_skinned_mesh(&device, &asset));
        let enemy_meshes = [
            scene.enemy_assets[0].as_ref().map(|a| Self::upload_skinned_mesh(&device, a)),
            scene.enemy_assets[1].as_ref().map(|a| Self::upload_skinned_mesh(&device, a)),
            scene.enemy_assets[2].as_ref().map(|a| Self::upload_skinned_mesh(&device, a)),
            scene.enemy_assets[3].as_ref().map(|a| Self::upload_skinned_mesh(&device, a)),
            scene.enemy_assets[4].as_ref().map(|a| Self::upload_skinned_mesh(&device, a)),
        ];

        let bones_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Bones BGL"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: std::num::NonZeroU64::new(BONE_STRIDE as u64),
                },
                count: None,
            }],
        });

        let skinned_shadow_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Skinned Shadow Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/skinned_shadow.wgsl").into()),
        });
        let skinned_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Skinned Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/skinned.wgsl").into()),
        });

        let skinned_shadow_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Skinned Shadow Layout"),
                bind_group_layouts: &[&light_bgl, &model_bgl, &bones_bgl],
                push_constant_ranges: &[],
            });
        let skinned_shadow_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Skinned Shadow Pipeline"),
                layout: Some(&skinned_shadow_layout),
                vertex: wgpu::VertexState {
                    module: &skinned_shadow_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[skinned_vertex_layout()],
                    compilation_options: Default::default(),
                },
                fragment: None,
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: Some(wgpu::Face::Front),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::LessEqual,
                    stencil: Default::default(),
                    bias: wgpu::DepthBiasState {
                        constant: 2,
                        slope_scale: 2.0,
                        clamp: 0.0,
                    },
                }),
                multisample: Default::default(),
                multiview: None,
                cache: None,
            });

        let skinned_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Skinned Layout"),
            bind_group_layouts: &[&scene_bgl, &model_bgl, &bones_bgl, &village_tex_bgl],
            push_constant_ranges: &[],
        });
        let skinned_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Skinned Pipeline"),
            layout: Some(&skinned_layout),
            vertex: wgpu::VertexState {
                module: &skinned_shader,
                entry_point: Some("vs_main"),
                buffers: &[skinned_vertex_layout()],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &skinned_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });

        let bones_uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Bones Uniform Buffer"),
            size: (MAX_SKINNED_DRAWS * BONE_STRIDE) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bones_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Bones Bind Group"),
            layout: &bones_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &bones_uniform_buffer,
                    offset: 0,
                    size: std::num::NonZeroU64::new(BONE_STRIDE as u64),
                }),
            }],
        });

        let dynamic_model_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Dynamic Model BGL"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: std::num::NonZeroU64::new(64),
                },
                count: None,
            }],
        });

        let dynamic_model_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Dynamic Model Buffer"),
            size: ((MAX_ITEM_DRAWS + MAX_SKINNED_DRAWS + MAX_NATURE_DRAWS + 2) * MODEL_STRIDE) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let dynamic_model_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Dynamic Model BG"),
            layout: &model_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &dynamic_model_buffer,
                    offset: 0,
                    size: std::num::NonZeroU64::new(64),
                }),
            }],
        });

        let item_meshes = [
            Self::upload_static_mesh(&device, &StaticModelAsset::load_for_item(ItemType::IronSword)),
            Self::upload_static_mesh(&device, &StaticModelAsset::load_for_item(ItemType::BattleAxe)),
            Self::upload_static_mesh(&device, &StaticModelAsset::load_for_item(ItemType::HealthPotion)),
            Self::upload_static_mesh(&device, &StaticModelAsset::load_for_item(ItemType::RangerArmor)),
            Self::upload_static_mesh(&device, &StaticModelAsset::load_for_item(ItemType::PeasantArmor)),
            Self::upload_static_mesh(&device, &StaticModelAsset::procedural_quest_marker()),
        ];
        let mut tree_billboard_info = [TreeBillboardInfo::default(); TREE_KIND_COUNT];
        let nature_meshes: Vec<Option<MeshGpu>> = NatureKind::ALL
            .iter()
            .enumerate()
            .map(|(idx, &kind)| {
                TexturedModelAsset::load_rel(kind.asset_rel_path()).map(|m| {
                    if idx < TREE_KIND_COUNT {
                        let mut min_y = f32::MAX;
                        let mut max_y = f32::MIN;
                        let mut max_xz = 0.5_f32;
                        for v in &m.vertices {
                            min_y = min_y.min(v.position[1]);
                            max_y = max_y.max(v.position[1]);
                            max_xz = max_xz.max(v.position[0].abs()).max(v.position[2].abs());
                        }
                        tree_billboard_info[idx] = TreeBillboardInfo {
                            min_y,
                            half_w: max_xz.max(0.6),
                            height: (max_y - min_y).max(1.0),
                        };
                    }
                    let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("Nature Textured VB"),
                        contents: bytemuck::cast_slice(&m.vertices),
                        usage: wgpu::BufferUsages::VERTEX,
                    });
                    let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("Nature Textured IB"),
                        contents: bytemuck::cast_slice(&m.indices),
                        usage: wgpu::BufferUsages::INDEX,
                    });
                    MeshGpu {
                        vertex_buffer,
                        index_buffer,
                        num_indices: m.indices.len() as u32,
                    }
                })
            })
            .collect();
        let grass_mesh = StaticModelAsset::load_rel(NatureKind::GrassShort.asset_rel_path())
            .map(|m| Self::upload_static_mesh(&device, &m));

        // --- Grama Procedural (Compute Shader + DrawIndirect) ---
        let grass_params_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Grass Params Buffer"),
            size: std::mem::size_of::<GrassParams>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let terrain_heights_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Terrain Heights Storage Buffer"),
            contents: bytemuck::cast_slice(&scene.terrain.heights),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        });
        let grass_instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Grass Instance Buffer"),
            size: (MAX_GRASS_INSTANCES * std::mem::size_of::<GrassInstance>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::VERTEX,
            mapped_at_creation: false,
        });
        let grass_indirect_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Grass Indirect Buffer"),
            contents: bytemuck::cast_slice(&[0u32, 0u32, 0u32, 0u32, 0u32]),
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::INDIRECT
                | wgpu::BufferUsages::COPY_DST,
        });

        let grass_compute_bgl =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Grass Compute BGL"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Storage { read_only: true },
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Storage { read_only: false },
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Storage { read_only: false },
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                ],
            });
        let grass_compute_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Grass Compute BG"),
            layout: &grass_compute_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: grass_params_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: terrain_heights_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: grass_instance_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: grass_indirect_buffer.as_entire_binding(),
                },
            ],
        });
        let grass_compute_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Grass Compute Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/grass_compute.wgsl").into()),
        });
        let grass_compute_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Grass Compute Pipeline Layout"),
                bind_group_layouts: &[&grass_compute_bgl],
                push_constant_ranges: &[],
            });
        let grass_compute_pipeline =
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("Grass Compute Pipeline"),
                layout: Some(&grass_compute_pipeline_layout),
                module: &grass_compute_shader,
                entry_point: Some("cs_main"),
                compilation_options: Default::default(),
                cache: None,
            });

        let grass_render_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Grass Render Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/grass_render.wgsl").into()),
        });
        let grass_render_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Grass Render Pipeline Layout"),
                bind_group_layouts: &[&scene_bgl],
                push_constant_ranges: &[],
            });
        let grass_render_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Grass Render Pipeline"),
                layout: Some(&grass_render_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &grass_render_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[Vertex::layout(), GrassInstance::layout()],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &grass_render_shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::REPLACE),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::Less,
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview: None,
                cache: None,
            });

        // --- Billboards de 4 Vistas + Mipmaps ---
        let billboard_atlas = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Tree Billboard Atlas"),
            size: wgpu::Extent3d {
                width: BILLBOARD_SIZE,
                height: BILLBOARD_SIZE,
                depth_or_array_layers: BILLBOARD_LAYERS,
            },
            mip_level_count: BILLBOARD_MIPS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let billboard_atlas_view = billboard_atlas.create_view(&wgpu::TextureViewDescriptor {
            label: Some("Tree Billboard Atlas View"),
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            base_array_layer: 0,
            array_layer_count: Some(BILLBOARD_LAYERS),
            ..Default::default()
        });
        Self::bake_tree_billboards(
            &device,
            &queue,
            format,
            &textured_pipeline,
            &scene_uniform_buffer,
            &scene_bind_group,
            &nature_tex_bind_group,
            &nature_meshes,
            &tree_billboard_info,
            &billboard_atlas,
        );

        let billboard_sampler_mip = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Billboard Sampler Mip"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let billboard_sampler_nomip = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Billboard Sampler NoMip"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            lod_max_clamp: 0.0,
            ..Default::default()
        });
        let billboard_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Billboard BGL"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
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
        let billboard_bind_group_mip = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Billboard BG Mip"),
            layout: &billboard_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&billboard_atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&billboard_sampler_mip),
                },
            ],
        });
        let billboard_bind_group_nomip = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Billboard BG NoMip"),
            layout: &billboard_bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&billboard_atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&billboard_sampler_nomip),
                },
            ],
        });
        let billboard_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Billboard Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/billboard.wgsl").into()),
        });
        let billboard_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Billboard Pipeline Layout"),
                bind_group_layouts: &[&scene_bgl, &billboard_bgl],
                push_constant_ranges: &[],
            });
        let billboard_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Billboard Pipeline"),
            layout: Some(&billboard_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &billboard_shader,
                entry_point: Some("vs_main"),
                buffers: &[BillboardInstance::layout()],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &billboard_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let billboard_instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Billboard Instance Buffer"),
            size: (MAX_NATURE_DRAWS * std::mem::size_of::<BillboardInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            surface,
            device,
            queue,
            config,
            supported_present_modes,
            egui_renderer,
            system_info,
            depth_view,
            shadow_array_view,
            shadow_cascade_views,
            shadow_pipeline,
            main_pipeline,
            instanced_shadow_pipeline,
            instanced_pipeline,
            textured_shadow_pipeline,
            textured_pipeline,
            skinned_shadow_pipeline,
            skinned_pipeline,
            skinned_shadow_instanced_pipeline,
            skinned_instanced_pipeline,
            enemy_bones_storage_buffer,
            enemy_bones_bind_group,
            enemy_instance_buffer,
            enemy_shadow_instance_buffer,
            enemy_bones_scratch: Vec::with_capacity(MAX_ENEMY_INSTANCES * MAX_BONES),
            enemy_main_inst_scratch: Vec::with_capacity(MAX_ENEMY_INSTANCES),
            enemy_shadow_inst_scratch: Vec::with_capacity(MAX_ENEMY_INSTANCES),
            nature_instance_buffer,
            shadow_instance_buffers,
            main_nature_scratch: Vec::with_capacity(MAX_NATURE_DRAWS),
            shadow_nature_scratch: Vec::with_capacity(MAX_NATURE_DRAWS),
            instance_raw_scratch: Vec::with_capacity(MAX_NATURE_DRAWS),
            village_tex_bgl,
            village_sampler,
            village_tex_bind_group,
            nature_tex_bind_group,
            char_tex_bind_group,
            village_meshes,
            village_bounds,
            building_instance_buffer,
            building_shadow_buffers,
            main_building_scratch: Vec::with_capacity(MAX_BUILDING_DRAWS),
            shadow_building_scratch: Vec::with_capacity(MAX_BUILDING_DRAWS),
            pbr_shadow_pipeline,
            pbr_pipeline,
            pbr_tex_bgl,
            pbr_sampler,
            pbr_meshes,
            pbr_tex_bind_groups,
            pbr_bounds,
            pbr_instance_buffer,
            pbr_shadow_buffers,
            main_pbr_scratch: Vec::with_capacity(MAX_PBR_DRAWS),
            shadow_pbr_scratch: Vec::with_capacity(MAX_PBR_DRAWS),
            light_uniform_buffer,
            light_bind_group,
            scene_uniform_buffer,
            scene_bind_group,
            terrain_model_buffer,
            terrain_model_bind_group,
            player_model_buffer,
            player_model_bind_group,
            bones_uniform_buffer,
            bones_bind_group,
            dynamic_model_bgl,
            dynamic_model_buffer,
            dynamic_model_bind_group,
            terrain_mesh,
            cube_mesh,
            skinned_player_mesh,
            npc_female_mesh,
            outfit_peasant_mesh,
            outfit_ranger_mesh,
            outfit_female_peasant_mesh,
            outfit_female_ranger_mesh,
            enemy_meshes,
            item_meshes,
            nature_meshes,
            grass_mesh,
            grass_compute_pipeline,
            grass_compute_bind_group,
            grass_render_pipeline,
            grass_params_buffer,
            terrain_heights_buffer,
            grass_instance_buffer,
            grass_indirect_buffer,
            billboard_pipeline,
            billboard_bind_group_mip,
            billboard_bind_group_nomip,
            billboard_instance_buffer,
            billboard_scratch: Vec::with_capacity(MAX_NATURE_DRAWS),
            tree_billboard_info,
        }
    }

    pub fn sync_terrain_heightmap(&self, terrain: &crate::game_objects::terrain_object::TerrainObject) {
        self.queue.write_buffer(
            &self.terrain_heights_buffer,
            0,
            bytemuck::cast_slice(&terrain.heights),
        );
    }

    pub fn upload_village_assets(
        &mut self,
        models: &[TexturedModelAsset],
        tex_arr: Option<&VillageTextureArray>,
    ) {
        self.village_tex_bind_group = Self::create_village_tex_bind_group(
            &self.device,
            &self.queue,
            &self.village_tex_bgl,
            &self.village_sampler,
            tex_arr,
        );
        let (meshes, bounds) = Self::build_village_meshes(&self.device, models);
        self.village_meshes = meshes;
        self.village_bounds = bounds;
    }

    pub fn upload_pbr_assets(&mut self, models: &[PbrModelAsset], tex_sets: &[PbrTextureSet]) {
        let (meshes, bgs, bounds) = Self::build_pbr_gpu_assets(
            &self.device,
            &self.queue,
            &self.pbr_tex_bgl,
            &self.pbr_sampler,
            models,
            tex_sets,
        );
        self.pbr_meshes = meshes;
        self.pbr_tex_bind_groups = bgs;
        self.pbr_bounds = bounds;
    }

    fn upload_rgba_with_mips(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        label: &str,
        width: u32,
        height: u32,
        rgba: &[u8],
        format: wgpu::TextureFormat,
    ) -> wgpu::TextureView {
        let w0 = width.max(1);
        let h0 = height.max(1);
        let mip_count = (w0.max(h0) as f32).log2().floor() as u32 + 1;
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: w0,
                height: h0,
                depth_or_array_layers: 1,
            },
            mip_level_count: mip_count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        let mut cur_w = w0 as usize;
        let mut cur_h = h0 as usize;
        let mut cur_data = rgba.to_vec();
        for mip in 0..mip_count {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &tex,
                    mip_level: mip,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &cur_data,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some((cur_w * 4) as u32),
                    rows_per_image: Some(cur_h as u32),
                },
                wgpu::Extent3d {
                    width: cur_w as u32,
                    height: cur_h as u32,
                    depth_or_array_layers: 1,
                },
            );
            if cur_w == 1 && cur_h == 1 {
                break;
            }
            let next_w = (cur_w / 2).max(1);
            let next_h = (cur_h / 2).max(1);
            let mut next_data = vec![0u8; next_w * next_h * 4];
            for y in 0..next_h {
                for x in 0..next_w {
                    let sx = (x * 2).min(cur_w - 1);
                    let sy = (y * 2).min(cur_h - 1);
                    let sx1 = (sx + 1).min(cur_w - 1);
                    let sy1 = (sy + 1).min(cur_h - 1);
                    let i00 = (sy * cur_w + sx) * 4;
                    let i10 = (sy * cur_w + sx1) * 4;
                    let i01 = (sy1 * cur_w + sx) * 4;
                    let i11 = (sy1 * cur_w + sx1) * 4;
                    let out = (y * next_w + x) * 4;
                    for c in 0..4 {
                        let avg = (cur_data[i00 + c] as u32
                            + cur_data[i10 + c] as u32
                            + cur_data[i01 + c] as u32
                            + cur_data[i11 + c] as u32)
                            / 4;
                        next_data[out + c] = avg as u8;
                    }
                }
            }
            cur_w = next_w;
            cur_h = next_h;
            cur_data = next_data;
        }
        tex.create_view(&wgpu::TextureViewDescriptor::default())
    }

    fn build_pbr_gpu_assets(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bgl: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        models: &[PbrModelAsset],
        tex_sets: &[PbrTextureSet],
    ) -> (Vec<MeshGpu>, Vec<wgpu::BindGroup>, Vec<(Vec3, f32)>) {
        let mut meshes = Vec::with_capacity(models.len());
        let mut bgs = Vec::with_capacity(models.len());
        let mut bounds = Vec::with_capacity(models.len());
        for (m, ts) in models.iter().zip(tex_sets.iter()) {
            let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("PBR Model VB"),
                contents: bytemuck::cast_slice(&m.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
            let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("PBR Model IB"),
                contents: bytemuck::cast_slice(&m.indices),
                usage: wgpu::BufferUsages::INDEX,
            });
            meshes.push(MeshGpu {
                vertex_buffer,
                index_buffer,
                num_indices: m.indices.len() as u32,
            });
            bounds.push((Vec3::from_array(m.center_offset), m.bounding_radius.max(0.5)));

            let albedo_v = Self::upload_rgba_with_mips(
                device,
                queue,
                "PBR Albedo",
                ts.width,
                ts.height,
                &ts.albedo_rgba,
                wgpu::TextureFormat::Rgba8UnormSrgb,
            );
            let normal_v = Self::upload_rgba_with_mips(
                device,
                queue,
                "PBR Normal",
                ts.width,
                ts.height,
                &ts.normal_rgba,
                wgpu::TextureFormat::Rgba8Unorm,
            );
            let arm_v = Self::upload_rgba_with_mips(
                device,
                queue,
                "PBR ARM",
                ts.width,
                ts.height,
                &ts.arm_rgba,
                wgpu::TextureFormat::Rgba8Unorm,
            );
            bgs.push(device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("PBR Tex BG"),
                layout: bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&albedo_v),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&normal_v),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&arm_v),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::Sampler(sampler),
                    },
                ],
            }));
        }
        (meshes, bgs, bounds)
    }

    fn create_village_tex_bind_group(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        bgl: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        tex_arr: Option<&VillageTextureArray>,
    ) -> wgpu::BindGroup {
        let (w, h, layers): (u32, u32, u32) = if let Some(arr) = tex_arr {
            (arr.width.max(1), arr.height.max(1), arr.num_layers.max(1))
        } else {
            (1, 1, 1)
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Village Texture2DArray"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: layers,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });

        if let Some(arr) = tex_arr {
            for (i, rgba) in arr.layers_rgba.iter().enumerate() {
                if rgba.len() == (w * h * 4) as usize {
                    queue.write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: &texture,
                            mip_level: 0,
                            origin: wgpu::Origin3d {
                                x: 0,
                                y: 0,
                                z: i as u32,
                            },
                            aspect: wgpu::TextureAspect::All,
                        },
                        rgba,
                        wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(4 * w),
                            rows_per_image: Some(h),
                        },
                        wgpu::Extent3d {
                            width: w,
                            height: h,
                            depth_or_array_layers: 1,
                        },
                    );
                }
            }
        } else {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &[220u8, 220u8, 220u8, 255u8],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4),
                    rows_per_image: Some(1),
                },
                wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
            );
        }

        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            array_layer_count: Some(layers),
            ..Default::default()
        });
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Village Texture Array BG"),
            layout: bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
    }

    fn build_village_meshes(
        device: &wgpu::Device,
        models: &[TexturedModelAsset],
    ) -> (Vec<MeshGpu>, Vec<(Vec3, f32)>) {
        let mut meshes = Vec::with_capacity(models.len());
        let mut bounds = Vec::with_capacity(models.len());
        for m in models {
            let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Village Model VB"),
                contents: bytemuck::cast_slice(&m.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
            let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Village Model IB"),
                contents: bytemuck::cast_slice(&m.indices),
                usage: wgpu::BufferUsages::INDEX,
            });
            meshes.push(MeshGpu {
                vertex_buffer,
                index_buffer,
                num_indices: m.indices.len() as u32,
            });
            bounds.push((Vec3::from_array(m.center_offset), m.bounding_radius.max(0.5)));
        }
        (meshes, bounds)
    }

    #[allow(clippy::too_many_arguments)]
    fn bake_tree_billboards(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        textured_pipeline: &wgpu::RenderPipeline,
        scene_uniform_buffer: &wgpu::Buffer,
        scene_bind_group: &wgpu::BindGroup,
        nature_tex_bind_group: &wgpu::BindGroup,
        nature_meshes: &[Option<MeshGpu>],
        tree_info: &[TreeBillboardInfo; TREE_KIND_COUNT],
        billboard_atlas: &wgpu::Texture,
    ) {
        let depth_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Billboard Bake Depth"),
            size: wgpu::Extent3d {
                width: BILLBOARD_SIZE,
                height: BILLBOARD_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let depth_view = depth_tex.create_view(&wgpu::TextureViewDescriptor::default());

        let blit_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Blit Mip Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/blit_mip.wgsl").into()),
        });
        let blit_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Blit Mip BGL"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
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
        let blit_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Blit Mip Sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let blit_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Blit Mip Layout"),
            bind_group_layouts: &[&blit_bgl],
            push_constant_ranges: &[],
        });
        let blit_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Blit Mip Pipeline"),
            layout: Some(&blit_layout),
            vertex: wgpu::VertexState {
                module: &blit_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &blit_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });

        for k in 0..TREE_KIND_COUNT {
            let Some(Some(mesh)) = nature_meshes.get(k) else {
                continue;
            };
            let info = tree_info[k];
            let center_y = info.min_y + info.height * 0.5;
            let half_h = info.height * 0.52;
            let half_w = info.half_w * 1.05;

            for v in 0..BILLBOARD_VIEWS {
                let layer = (k * BILLBOARD_VIEWS + v) as u32;
                let yaw = (v as f32) * std::f32::consts::FRAC_PI_2;
                let eye = Vec3::new(yaw.sin() * 25.0, center_y, yaw.cos() * 25.0);
                let target = Vec3::new(0.0, center_y, 0.0);
                let view = Mat4::look_at_rh(eye, target, Vec3::Y);
                let proj = Mat4::orthographic_rh(-half_w, half_w, -half_h, half_h, 0.5, 60.0);

                let scene_u = SceneUniform {
                    view_proj: (proj * view).to_cols_array_2d(),
                    light_view_proj: [Mat4::IDENTITY.to_cols_array_2d(); CASCADE_COUNT],
                    cascade_splits: [22.0, 65.0, 160.0, 0.0],
                    light_dir: [-0.45, -0.8, -0.35, 0.0],
                    camera_pos: [eye.x, eye.y, eye.z, 1.0],
                };
                queue.write_buffer(scene_uniform_buffer, 0, bytemuck::bytes_of(&scene_u));

                let mip0_view = billboard_atlas.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_mip_level: 0,
                    mip_level_count: Some(1),
                    base_array_layer: layer,
                    array_layer_count: Some(1),
                    ..Default::default()
                });

                let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("Billboard Bake Encoder"),
                });
                {
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("Billboard Bake Pass"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &mip0_view,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                            view: &depth_view,
                            depth_ops: Some(wgpu::Operations {
                                load: wgpu::LoadOp::Clear(1.0),
                                store: wgpu::StoreOp::Discard,
                            }),
                            stencil_ops: None,
                        }),
                        timestamp_writes: None,
                        occlusion_query_set: None,
                    });
                    let identity_inst = InstanceRaw {
                        model: Mat4::IDENTITY.to_cols_array_2d(),
                    };
                    let identity_inst_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("Billboard Bake Identity Inst"),
                        contents: bytemuck::bytes_of(&identity_inst),
                        usage: wgpu::BufferUsages::VERTEX,
                    });
                    pass.set_pipeline(textured_pipeline);
                    pass.set_bind_group(0, scene_bind_group, &[]);
                    pass.set_bind_group(1, nature_tex_bind_group, &[]);
                    pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                    pass.set_vertex_buffer(1, identity_inst_buf.slice(..));
                    pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..mesh.num_indices, 0, 0..1);
                }

                for m in 1..BILLBOARD_MIPS {
                    let src_view = billboard_atlas.create_view(&wgpu::TextureViewDescriptor {
                        dimension: Some(wgpu::TextureViewDimension::D2),
                        base_mip_level: m - 1,
                        mip_level_count: Some(1),
                        base_array_layer: layer,
                        array_layer_count: Some(1),
                        ..Default::default()
                    });
                    let dst_view = billboard_atlas.create_view(&wgpu::TextureViewDescriptor {
                        dimension: Some(wgpu::TextureViewDimension::D2),
                        base_mip_level: m,
                        mip_level_count: Some(1),
                        base_array_layer: layer,
                        array_layer_count: Some(1),
                        ..Default::default()
                    });
                    let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: None,
                        layout: &blit_bgl,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&src_view),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::Sampler(&blit_sampler),
                            },
                        ],
                    });
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("Billboard Mip Blit"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &dst_view,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: None,
                        timestamp_writes: None,
                        occlusion_query_set: None,
                    });
                    pass.set_pipeline(&blit_pipeline);
                    pass.set_bind_group(0, &bg, &[]);
                    pass.draw(0..3, 0..1);
                }

                queue.submit(std::iter::once(encoder.finish()));
            }
        }
    }

    fn create_depth_view(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Scene Depth Texture"),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        texture.create_view(&wgpu::TextureViewDescriptor::default())
    }

    fn create_shadow_views(
        device: &wgpu::Device,
    ) -> (wgpu::TextureView, [wgpu::TextureView; CASCADE_COUNT]) {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Cascade Shadow Map Array"),
            size: wgpu::Extent3d {
                width: SHADOW_MAP_SIZE,
                height: SHADOW_MAP_SIZE,
                depth_or_array_layers: CASCADE_COUNT as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let array_view = texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("Shadow Map Array View"),
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            base_array_layer: 0,
            array_layer_count: Some(CASCADE_COUNT as u32),
            ..Default::default()
        });
        let cascade_views = std::array::from_fn(|i| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                label: Some(&format!("Shadow Cascade View {i}")),
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer: i as u32,
                array_layer_count: Some(1),
                ..Default::default()
            })
        });
        (array_view, cascade_views)
    }

    fn upload_static_mesh(device: &wgpu::Device, asset: &StaticModelAsset) -> MeshGpu {
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Static Model VB"),
            contents: bytemuck::cast_slice(&asset.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Static Model IB"),
            contents: bytemuck::cast_slice(&asset.indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        MeshGpu {
            vertex_buffer,
            index_buffer,
            num_indices: asset.indices.len() as u32,
        }
    }

    fn item_mesh_index(item: ItemType) -> usize {
        match item {
            ItemType::IronSword | ItemType::StingSword => 0,
            ItemType::BattleAxe => 1,
            ItemType::HealthPotion => 2,
            ItemType::RangerArmor => 3,
            ItemType::PeasantArmor => 4,
        }
    }

    fn upload_skinned_mesh(
        device: &wgpu::Device,
        asset: &crate::character_asset::CharacterAsset,
    ) -> MeshGpu {
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Skinned Player VB"),
            contents: bytemuck::cast_slice(&asset.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Skinned Player IB"),
            contents: bytemuck::cast_slice(&asset.indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        MeshGpu {
            vertex_buffer,
            index_buffer,
            num_indices: asset.indices.len() as u32,
        }
    }

    fn upload_terrain_mesh(device: &wgpu::Device, scene: &Scene) -> MeshGpu {
        let m = &scene.terrain.mesh;
        let vertices: Vec<Vertex> = (0..m.positions.len())
            .map(|i| Vertex {
                position: m.positions[i],
                normal: m.normals[i],
                color: m.colors[i],
            })
            .collect();

        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Terrain VB"),
            contents: bytemuck::cast_slice(&vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Terrain IB"),
            contents: bytemuck::cast_slice(&m.indices),
            usage: wgpu::BufferUsages::INDEX,
        });

        MeshGpu {
            vertex_buffer,
            index_buffer,
            num_indices: m.indices.len() as u32,
        }
    }

    fn create_cube_mesh(device: &wgpu::Device) -> MeshGpu {
        let c = [0.25, 0.55, 0.92];
        let s = 0.5;
        let vertices = [
            // Front (+Z)
            Vertex { position: [-s, -s, s], normal: [0.0, 0.0, 1.0], color: c },
            Vertex { position: [s, -s, s], normal: [0.0, 0.0, 1.0], color: c },
            Vertex { position: [s, s, s], normal: [0.0, 0.0, 1.0], color: c },
            Vertex { position: [-s, s, s], normal: [0.0, 0.0, 1.0], color: c },
            // Back (-Z)
            Vertex { position: [s, -s, -s], normal: [0.0, 0.0, -1.0], color: c },
            Vertex { position: [-s, -s, -s], normal: [0.0, 0.0, -1.0], color: c },
            Vertex { position: [-s, s, -s], normal: [0.0, 0.0, -1.0], color: c },
            Vertex { position: [s, s, -s], normal: [0.0, 0.0, -1.0], color: c },
            // Right (+X)
            Vertex { position: [s, -s, s], normal: [1.0, 0.0, 0.0], color: c },
            Vertex { position: [s, -s, -s], normal: [1.0, 0.0, 0.0], color: c },
            Vertex { position: [s, s, -s], normal: [1.0, 0.0, 0.0], color: c },
            Vertex { position: [s, s, s], normal: [1.0, 0.0, 0.0], color: c },
            // Left (-X)
            Vertex { position: [-s, -s, -s], normal: [-1.0, 0.0, 0.0], color: c },
            Vertex { position: [-s, -s, s], normal: [-1.0, 0.0, 0.0], color: c },
            Vertex { position: [-s, s, s], normal: [-1.0, 0.0, 0.0], color: c },
            Vertex { position: [-s, s, -s], normal: [-1.0, 0.0, 0.0], color: c },
            // Top (+Y)
            Vertex { position: [-s, s, s], normal: [0.0, 1.0, 0.0], color: c },
            Vertex { position: [s, s, s], normal: [0.0, 1.0, 0.0], color: c },
            Vertex { position: [s, s, -s], normal: [0.0, 1.0, 0.0], color: c },
            Vertex { position: [-s, s, -s], normal: [0.0, 1.0, 0.0], color: c },
            // Bottom (-Y)
            Vertex { position: [-s, -s, -s], normal: [0.0, -1.0, 0.0], color: c },
            Vertex { position: [s, -s, -s], normal: [0.0, -1.0, 0.0], color: c },
            Vertex { position: [s, -s, s], normal: [0.0, -1.0, 0.0], color: c },
            Vertex { position: [-s, -s, s], normal: [0.0, -1.0, 0.0], color: c },
        ];
        let indices: [u32; 36] = [
            0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7, 8, 9, 10, 8, 10, 11, 12, 13, 14, 12, 14, 15, 16,
            17, 18, 16, 18, 19, 20, 21, 22, 20, 22, 23,
        ];

        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Cube VB"),
            contents: bytemuck::cast_slice(&vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Cube IB"),
            contents: bytemuck::cast_slice(&indices),
            usage: wgpu::BufferUsages::INDEX,
        });

        MeshGpu {
            vertex_buffer,
            index_buffer,
            num_indices: indices.len() as u32,
        }
    }

    pub fn refresh_terrain_mesh(&mut self, scene: &Scene) {
        self.terrain_mesh = Self::upload_terrain_mesh(&self.device, scene);
    }

    pub fn set_vsync(&mut self, enabled: bool) {
        let desired = if enabled {
            if self.supported_present_modes.contains(&wgpu::PresentMode::Fifo) {
                wgpu::PresentMode::Fifo
            } else {
                wgpu::PresentMode::AutoVsync
            }
        } else if self
            .supported_present_modes
            .contains(&wgpu::PresentMode::Immediate)
        {
            wgpu::PresentMode::Immediate
        } else if self
            .supported_present_modes
            .contains(&wgpu::PresentMode::Mailbox)
        {
            wgpu::PresentMode::Mailbox
        } else {
            wgpu::PresentMode::AutoNoVsync
        };
        log::info!("VSync={} -> PresentMode::{:?}", enabled, desired);
        if self.config.present_mode != desired {
            self.config.present_mode = desired;
            self.surface.configure(&self.device, &self.config);
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        self.depth_view = Self::create_depth_view(&self.device, width, height);
    }

    fn compute_cascade_matrix(
        focus: Vec3,
        half_extent: f32,
        shadow_size: u32,
        sun_dir: Vec3,
    ) -> Mat4 {
        let dir = sun_dir.normalize_or_zero();
        let up = if dir.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
        let light_view = Mat4::look_to_rh(Vec3::ZERO, dir, up);

        // Snap do foco aos texels da cascata para eliminar cintilação (shimmering) ao andar
        let world_units_per_texel = (half_extent * 2.0) / shadow_size as f32;
        let focus_ls = light_view.transform_point3(focus);
        let snapped_x = (focus_ls.x / world_units_per_texel).floor() * world_units_per_texel;
        let snapped_y = (focus_ls.y / world_units_per_texel).floor() * world_units_per_texel;
        let snapped_focus = light_view
            .inverse()
            .transform_point3(Vec3::new(snapped_x, snapped_y, focus_ls.z));

        let eye = snapped_focus - dir * 120.0;
        let view = Mat4::look_at_rh(eye, snapped_focus, up);
        let proj = Mat4::orthographic_rh(
            -half_extent,
            half_extent,
            -half_extent,
            half_extent,
            1.0,
            260.0,
        );
        proj * view
    }

    fn nature_bounds(kind_idx: usize, pos: Vec3, scale: f32) -> (Vec3, f32) {
        if kind_idx <= 6 {
            (pos + Vec3::Y * (4.0 * scale), 6.5 * scale)
        } else if kind_idx <= 10 {
            (pos + Vec3::Y * (1.0 * scale), 3.2 * scale)
        } else {
            (pos + Vec3::Y * (0.6 * scale), 2.2 * scale)
        }
    }

    fn build_instanced_batches_into(
        items: &mut [(usize, Mat4)],
        raw_out: &mut Vec<InstanceRaw>,
    ) -> Vec<(usize, u32, u32)> {
        items.sort_unstable_by_key(|&(kind_idx, _)| kind_idx);
        raw_out.clear();
        let mut batches = Vec::new();
        let mut i = 0;
        while i < items.len() {
            let kind_idx = items[i].0;
            let start = i as u32;
            while i < items.len() && items[i].0 == kind_idx {
                raw_out.push(InstanceRaw {
                    model: items[i].1.to_cols_array_2d(),
                });
                i += 1;
            }
            let count = (i as u32) - start;
            batches.push((kind_idx, start, count));
        }
        batches
    }

    pub fn render_frame(
        &mut self,
        window: &Window,
        scene: &Scene,
        camera_override: Option<(Mat4, Vec3, Vec3)>,
        opt: OptConfig,
        grass_distance: f32,
        time_sec: f32,
        egui_ctx: &egui::Context,
        full_output: egui::FullOutput,
    ) -> Result<RenderStats, wgpu::SurfaceError> {
        let player_pos = scene.player.position(&scene.physics);
        let (view_proj, cam_pos, shadow_focus) = camera_override.unwrap_or((
            scene.camera.view_proj_matrix(),
            scene.camera.position,
            player_pos,
        ));
        let cam_frustum = Frustum::from_view_proj(view_proj);

        let bones_data = BonesUniform {
            bones: scene.bone_matrices.map(|m| m.to_cols_array_2d()),
        };
        self.queue
            .write_buffer(&self.bones_uniform_buffer, 0, bytemuck::bytes_of(&bones_data));

        let items_total = scene.world_items.len();
        let mut item_draws: Vec<(usize, Mat4)> = Vec::new();
        let cull_dist_sq = opt.cull_dist * opt.cull_dist;
        let prop_cull_dist_sq = opt.prop_cull_dist * opt.prop_cull_dist;
        let mob_cull_dist_sq = opt.mob_cull_dist * opt.mob_cull_dist;
        let sting_pbr_idx = scene
            .pbr_catalog
            .iter()
            .position(|m| m.slug == "sting_sword")
            .filter(|&i| i < self.pbr_meshes.len());
        let mut sting_pbr_mats: Vec<Mat4> = Vec::new();
        for item in &scene.world_items {
            if opt.distance_culling && item.position.distance_squared(cam_pos) > cull_dist_sq {
                continue;
            }
            if opt.frustum_culling && !cam_frustum.intersects_sphere(item.position + Vec3::Y * 0.5, 1.2) {
                continue;
            }
            if item.item_type == ItemType::StingSword {
                if sting_pbr_idx.is_some() {
                    sting_pbr_mats.push(item.model_matrix());
                    continue;
                }
            }
            if item_draws.len() < MAX_ITEM_DRAWS {
                item_draws.push((Self::item_mesh_index(item.item_type), item.model_matrix()));
            }
        }
        let items_visible = item_draws.len() + sting_pbr_mats.len();
        if let Some(weapon) = scene.player.inventory.equipped_weapon {
            let weapon_mat = scene
                .player
                .weapon_model_matrix(&scene.physics, scene.right_hand_local);
            if weapon == ItemType::StingSword && sting_pbr_idx.is_some() {
                sting_pbr_mats.push(weapon_mat * crate::game_objects::item_object::ItemObject::sting_hand_local_matrix());
            } else if item_draws.len() < MAX_ITEM_DRAWS {
                item_draws.push((Self::item_mesh_index(weapon), weapon_mat));
            }
        }
        if let Some(preview) = scene.editor_preview {
            if let crate::scene::EditorPreviewKind::Item(item) = preview.kind {
                if item == ItemType::StingSword && sting_pbr_idx.is_some() {
                    let m = Mat4::from_translation(preview.position + Vec3::new(0.0, 0.72, 0.0))
                        * Mat4::from_rotation_y(-preview.yaw_rad)
                        * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2);
                    sting_pbr_mats.push(m);
                } else if item_draws.len() < MAX_ITEM_DRAWS {
                    let m = Mat4::from_translation(preview.position + Vec3::new(0.0, 0.15, 0.0))
                        * Mat4::from_rotation_y(preview.yaw_rad);
                    item_draws.push((Self::item_mesh_index(item), m));
                }
            }
        }
        // Marcadores 3D (!) flutuando sobre os NPCs com quest disponível ou pronta para entrega
        for (idx, npc) in scene.npcs.iter().enumerate() {
            let has_marker = scene
                .active_quest
                .as_ref()
                .map_or(true, |q| q.npc_index == idx && q.is_completed());
            if !has_marker {
                continue;
            }
            if opt.distance_culling && npc.pos.distance_squared(cam_pos) > cull_dist_sq {
                continue;
            }
            if opt.frustum_culling && !cam_frustum.intersects_sphere(npc.pos + Vec3::Y * 2.3, 0.8) {
                continue;
            }
            if item_draws.len() < MAX_ITEM_DRAWS {
                item_draws.push((5, npc.marker_model_matrix(scene.elapsed_time)));
            }
        }
        for (i, &(_, mat)) in item_draws.iter().enumerate() {
            let model_data = ModelUniform {
                model: mat.to_cols_array_2d(),
            };
            self.queue.write_buffer(
                &self.dynamic_model_buffer,
                ((i + 2) * MODEL_STRIDE) as u64,
                bytemuck::bytes_of(&model_data),
            );
        }

        // Inimigos: prioriza os mais próximos do player até MAX_ENEMY_INSTANCES usando GPU Instancing
        let enemies_total = scene.enemies.iter().filter(|e| e.is_visible()).count();
        let mut enemy_candidates: Vec<(f32, usize, bool, bool)> = Vec::new();
        for (idx, enemy) in scene.enemies.iter().enumerate() {
            if !enemy.is_visible() {
                continue;
            }
            let in_dist = !opt.distance_culling
                || enemy.position.distance_squared(cam_pos) <= mob_cull_dist_sq;
            let in_cam = in_dist
                && (!opt.frustum_culling
                    || cam_frustum.intersects_sphere(enemy.position + Vec3::Y * 1.2, 3.2));
            let in_shadow_range = (enemy.position - shadow_focus).length_squared() <= 28.0 * 28.0;
            if !in_cam && !in_shadow_range {
                continue;
            }
            let d2_player = enemy.position.distance_squared(player_pos);
            enemy_candidates.push((d2_player, idx, in_cam, in_shadow_range));
        }
        if enemy_candidates.len() > MAX_ENEMY_INSTANCES {
            enemy_candidates.select_nth_unstable_by(MAX_ENEMY_INSTANCES, |a, b| {
                b.2.cmp(&a.2).then_with(|| a.0.total_cmp(&b.0))
            });
            enemy_candidates.truncate(MAX_ENEMY_INSTANCES);
        }
        // Ordena por arquétipo para gerar até 3 batches instanciados
        enemy_candidates.sort_unstable_by_key(|&(_, idx, _, _)| scene.enemies[idx].archetype.index());

        self.enemy_bones_scratch.clear();
        self.enemy_main_inst_scratch.clear();
        self.enemy_shadow_inst_scratch.clear();
        let mut main_temp: Vec<(usize, SkinnedInstanceRaw)> = Vec::new();
        let mut shadow_temp: Vec<(usize, SkinnedInstanceRaw)> = Vec::new();

        for &(_d2, idx, in_cam, in_shadow) in &enemy_candidates {
            let enemy = &scene.enemies[idx];
            let arch_idx = enemy.archetype.index();
            let bone_count = scene.enemy_assets[arch_idx]
                .as_ref()
                .map(|a| a.bones.len().clamp(1, MAX_BONES))
                .unwrap_or(MAX_BONES);
            let bone_base = self.enemy_bones_scratch.len() as u32;
            for m in &enemy.bone_matrices[..bone_count] {
                self.enemy_bones_scratch.push(m.to_cols_array_2d());
            }
            let inst = SkinnedInstanceRaw {
                model: enemy.model_matrix().to_cols_array_2d(),
                bone_base,
                _pad: [0; 3],
            };
            if in_cam {
                main_temp.push((arch_idx, inst));
            }
            if in_shadow {
                shadow_temp.push((arch_idx, inst));
            }
        }
        if let Some(preview) = scene.editor_preview {
            if let crate::scene::EditorPreviewKind::Enemy(arch) = preview.kind {
                let arch_idx = arch.index();
                let bone_count = scene.enemy_assets[arch_idx]
                    .as_ref()
                    .map(|a| a.bones.len().clamp(1, MAX_BONES))
                    .unwrap_or(MAX_BONES);
                let bone_base = self.enemy_bones_scratch.len() as u32;
                let id_mat = Mat4::IDENTITY.to_cols_array_2d();
                for _ in 0..bone_count {
                    self.enemy_bones_scratch.push(id_mat);
                }
                let model = Mat4::from_translation(preview.position + Vec3::Y * arch.y_offset())
                    * Mat4::from_rotation_y(preview.yaw_rad + arch.yaw_offset())
                    * Mat4::from_scale(Vec3::splat(arch.scale()));
                main_temp.push((
                    arch_idx,
                    SkinnedInstanceRaw {
                        model: model.to_cols_array_2d(),
                        bone_base,
                        _pad: [0; 3],
                    },
                ));
                main_temp.sort_unstable_by_key(|&(a, _)| a);
            }
        }

        if !self.enemy_bones_scratch.is_empty() {
            self.queue.write_buffer(
                &self.enemy_bones_storage_buffer,
                0,
                bytemuck::cast_slice(&self.enemy_bones_scratch),
            );
        }

        let mut enemy_main_batches: Vec<(usize, u32, u32)> = Vec::new();
        {
            let mut i = 0;
            while i < main_temp.len() {
                let arch = main_temp[i].0;
                let start = self.enemy_main_inst_scratch.len() as u32;
                while i < main_temp.len() && main_temp[i].0 == arch {
                    self.enemy_main_inst_scratch.push(main_temp[i].1);
                    i += 1;
                }
                let count = (self.enemy_main_inst_scratch.len() as u32) - start;
                enemy_main_batches.push((arch, start, count));
            }
            if !self.enemy_main_inst_scratch.is_empty() {
                self.queue.write_buffer(
                    &self.enemy_instance_buffer,
                    0,
                    bytemuck::cast_slice(&self.enemy_main_inst_scratch),
                );
            }
        }
        let enemies_visible = self.enemy_main_inst_scratch.len();

        let mut enemy_shadow_batches: Vec<(usize, u32, u32)> = Vec::new();
        {
            let mut i = 0;
            while i < shadow_temp.len() {
                let arch = shadow_temp[i].0;
                let start = self.enemy_shadow_inst_scratch.len() as u32;
                while i < shadow_temp.len() && shadow_temp[i].0 == arch {
                    self.enemy_shadow_inst_scratch.push(shadow_temp[i].1);
                    i += 1;
                }
                let count = (self.enemy_shadow_inst_scratch.len() as u32) - start;
                enemy_shadow_batches.push((arch, start, count));
            }
            if !self.enemy_shadow_inst_scratch.is_empty() {
                self.queue.write_buffer(
                    &self.enemy_shadow_instance_buffer,
                    0,
                    bytemuck::cast_slice(&self.enemy_shadow_inst_scratch),
                );
            }
        }

        // NPCs: usam os slots de MAX_SKINNED_DRAWS após o player (slot 0)
        let player_bone_count = scene
            .player_asset
            .as_ref()
            .map(|a| a.bones.len().clamp(1, MAX_BONES))
            .unwrap_or(MAX_BONES);
        let female_bone_count = scene
            .npc_female_asset
            .as_ref()
            .map(|a| a.bones.len().clamp(1, MAX_BONES))
            .unwrap_or(player_bone_count);
        let mut npc_draws: Vec<(u8, u32, u32, Vec3, bool)> = Vec::with_capacity(scene.npcs.len());
        let mut next_skinned_slot = 1usize;
        for npc in &scene.npcs {
            if next_skinned_slot >= MAX_SKINNED_DRAWS {
                break;
            }
            let in_dist = !opt.distance_culling
                || npc.pos.distance_squared(cam_pos) <= mob_cull_dist_sq;
            let in_cam = in_dist
                && (!opt.frustum_culling
                    || cam_frustum.intersects_sphere(npc.pos + Vec3::Y, 2.2));
            let in_shadow = (npc.pos - shadow_focus).length_squared() <= 28.0 * 28.0;
            if !in_cam && !in_shadow {
                continue;
            }
            let bone_slot = next_skinned_slot as u32;
            let model_slot = (2 + MAX_ITEM_DRAWS + next_skinned_slot - 1) as u32;
            next_skinned_slot += 1;

            let is_female = matches!(npc.kind as u8, 0 | 1 | 3);
            let b_count = if is_female { female_bone_count } else { player_bone_count };
            let n_bones: Vec<[[f32; 4]; 4]> = npc.bone_matrices[..b_count]
                .iter()
                .map(|m| m.to_cols_array_2d())
                .collect();
            self.queue.write_buffer(
                &self.bones_uniform_buffer,
                (bone_slot as usize * BONE_STRIDE) as u64,
                bytemuck::cast_slice(&n_bones),
            );
            let n_model = ModelUniform {
                model: npc.model_matrix().to_cols_array_2d(),
            };
            self.queue.write_buffer(
                &self.dynamic_model_buffer,
                (model_slot as usize * MODEL_STRIDE) as u64,
                bytemuck::bytes_of(&n_model),
            );
            npc_draws.push((npc.kind as u8, bone_slot, model_slot, npc.pos, in_cam));
        }
        if let Some(preview) = scene.editor_preview {
            if let crate::scene::EditorPreviewKind::Npc(kind) = preview.kind {
                if next_skinned_slot < MAX_SKINNED_DRAWS {
                    let bone_slot = next_skinned_slot as u32;
                    let model_slot = (2 + MAX_ITEM_DRAWS + next_skinned_slot - 1) as u32;
                    let is_female = matches!(kind as u8, 0 | 1 | 3);
                    let b_count = if is_female { female_bone_count } else { player_bone_count };
                    let id_bones = vec![Mat4::IDENTITY.to_cols_array_2d(); b_count];
                    self.queue.write_buffer(
                        &self.bones_uniform_buffer,
                        (bone_slot as usize * BONE_STRIDE) as u64,
                        bytemuck::cast_slice(&id_bones),
                    );
                    let n_model = ModelUniform {
                        model: (Mat4::from_translation(preview.position)
                            * Mat4::from_rotation_y(preview.yaw_rad + std::f32::consts::PI))
                            .to_cols_array_2d(),
                    };
                    self.queue.write_buffer(
                        &self.dynamic_model_buffer,
                        (model_slot as usize * MODEL_STRIDE) as u64,
                        bytemuck::bytes_of(&n_model),
                    );
                    npc_draws.push((kind as u8, bone_slot, model_slot, preview.position, true));
                }
            }
        }

        // Cascatas de sombra (3 cascatas se ativo, ou 1 cascata global de 55m se desativado)
        let cascade_matrices = if opt.shadow_cascades {
            [
                Self::compute_cascade_matrix(shadow_focus, CASCADE_SPLITS[0], SHADOW_MAP_SIZE, scene.sun_direction),
                Self::compute_cascade_matrix(shadow_focus, CASCADE_SPLITS[1], SHADOW_MAP_SIZE, scene.sun_direction),
                Self::compute_cascade_matrix(Vec3::ZERO, CASCADE_SPLITS[2], SHADOW_MAP_SIZE, scene.sun_direction),
            ]
        } else {
            let m0 = Self::compute_cascade_matrix(shadow_focus, 55.0, SHADOW_MAP_SIZE, scene.sun_direction);
            [m0, m0, m0]
        };
        let cascade_frustums = [
            Frustum::from_view_proj(cascade_matrices[0]),
            Frustum::from_view_proj(cascade_matrices[1]),
            Frustum::from_view_proj(cascade_matrices[2]),
        ];
        let active_cascades = if opt.shadow_cascades { CASCADE_COUNT } else { 1 };

        // Natureza (Main Pass): Distance + Frustum culling + Billboards (LOD) + GPU Instancing
        let nature_total = scene.nature_objects.len();
        self.main_nature_scratch.clear();
        self.billboard_scratch.clear();
        let mut main_nature_individual: Vec<(usize, u32)> = Vec::new();
        let billboard_dist_sq = opt.billboard_dist * opt.billboard_dist;

        for nat in &scene.nature_objects {
            if self.main_nature_scratch.len() + self.billboard_scratch.len() >= MAX_NATURE_DRAWS {
                break;
            }
            let kind_idx = nat.kind.index();
            if self.nature_meshes.get(kind_idx).and_then(|m| m.as_ref()).is_none() {
                continue;
            }
            let d2 = nat.position.distance_squared(cam_pos);
            if opt.distance_culling {
                let max_d2 = if nat.collider_handle.is_none() {
                    prop_cull_dist_sq
                } else {
                    cull_dist_sq
                };
                if d2 > max_d2 {
                    continue;
                }
            }
            let (center, radius) = Self::nature_bounds(kind_idx, nat.position, nat.scale);
            if opt.frustum_culling && !cam_frustum.intersects_sphere(center, radius) {
                continue;
            }
            if opt.billboards && kind_idx < TREE_KIND_COUNT && d2 > billboard_dist_sq {
                let info = self.tree_billboard_info[kind_idx];
                self.billboard_scratch.push(BillboardInstance {
                    pos_scale: [
                        nat.position.x,
                        nat.position.y + info.min_y * nat.scale,
                        nat.position.z,
                        nat.scale,
                    ],
                    kind_yaw: [kind_idx as f32, nat.yaw, info.half_w, info.height],
                });
                continue;
            }
            if opt.gpu_instancing {
                self.main_nature_scratch.push((kind_idx, nat.model_matrix));
            } else {
                let idx = main_nature_individual.len();
                let model_slot = (2 + MAX_ITEM_DRAWS + MAX_SKINNED_DRAWS + idx) as u32;
                let n_model = ModelUniform {
                    model: nat.model_matrix.to_cols_array_2d(),
                };
                self.queue.write_buffer(
                    &self.dynamic_model_buffer,
                    (model_slot as usize * MODEL_STRIDE) as u64,
                    bytemuck::bytes_of(&n_model),
                );
                main_nature_individual.push((kind_idx, model_slot));
                self.main_nature_scratch.push((kind_idx, nat.model_matrix));
            }
        }
        if let Some(preview) = scene.editor_preview {
            if let crate::scene::EditorPreviewKind::Nature(kind) = preview.kind {
                if self.main_nature_scratch.len() < MAX_NATURE_DRAWS {
                    let kind_idx = kind.index();
                    let m = Mat4::from_translation(preview.position)
                        * Mat4::from_rotation_y(preview.yaw_rad)
                        * Mat4::from_scale(Vec3::splat(preview.scale));
                    if !opt.gpu_instancing {
                        let idx = main_nature_individual.len();
                        let model_slot = (2 + MAX_ITEM_DRAWS + MAX_SKINNED_DRAWS + idx) as u32;
                        let n_model = ModelUniform {
                            model: m.to_cols_array_2d(),
                        };
                        self.queue.write_buffer(
                            &self.dynamic_model_buffer,
                            (model_slot as usize * MODEL_STRIDE) as u64,
                            bytemuck::bytes_of(&n_model),
                        );
                        main_nature_individual.push((kind_idx, model_slot));
                    }
                    self.main_nature_scratch.push((kind_idx, m));
                }
            }
        }
        let nature_visible = self.main_nature_scratch.len();
        let billboard_count = self.billboard_scratch.len();
        if !self.billboard_scratch.is_empty() {
            self.queue.write_buffer(
                &self.billboard_instance_buffer,
                0,
                bytemuck::cast_slice(&self.billboard_scratch),
            );
        }

        if opt.grass_compute {
            let grass_indices = self
                .grass_mesh
                .as_ref()
                .map(|m| m.num_indices)
                .unwrap_or(0);
            self.queue.write_buffer(
                &self.grass_indirect_buffer,
                0,
                bytemuck::cast_slice(&[grass_indices, 0u32, 0u32, 0u32, 0u32]),
            );
            let grass_params = GrassParams {
                half_extent: scene.terrain.half_extent,
                grid_size: scene.terrain.grid_size as u32,
                grass_distance: grass_distance.max(10.0),
                time: time_sec,
                cam_x: cam_pos.x,
                cam_z: cam_pos.z,
                grid_dim: GRASS_GRID_DIM,
                _pad: 0,
            };
            self.queue.write_buffer(
                &self.grass_params_buffer,
                0,
                bytemuck::bytes_of(&grass_params),
            );
        }

        let main_nature_batches = if opt.gpu_instancing {
            let batches = Self::build_instanced_batches_into(
                &mut self.main_nature_scratch,
                &mut self.instance_raw_scratch,
            );
            if !self.instance_raw_scratch.is_empty() {
                self.queue.write_buffer(
                    &self.nature_instance_buffer,
                    0,
                    bytemuck::cast_slice(&self.instance_raw_scratch),
                );
            }
            batches
        } else {
            Vec::new()
        };

        // Natureza (Shadow Cascades)
        let mut shadow_nature_batches: [Vec<(usize, u32, u32)>; CASCADE_COUNT] =
            [Vec::new(), Vec::new(), Vec::new()];
        let mut shadow_cascade_counts = [0usize; CASCADE_COUNT];

        for c in 0..active_cascades {
            self.shadow_nature_scratch.clear();
            for nat in &scene.nature_objects {
                if self.shadow_nature_scratch.len() >= MAX_NATURE_DRAWS {
                    break;
                }
                let kind_idx = nat.kind.index();
                if self.nature_meshes.get(kind_idx).and_then(|m| m.as_ref()).is_none() {
                    continue;
                }
                if opt.distance_culling && nat.collider_handle.is_none() {
                    if nat.position.distance_squared(cam_pos) > prop_cull_dist_sq {
                        continue;
                    }
                }
                let (center, radius) = Self::nature_bounds(kind_idx, nat.position, nat.scale);
                if opt.shadow_cascades && opt.shadow_smart_culling {
                    if c == 2 && radius < 2.2 {
                        continue;
                    }
                    if c > 0 {
                        let inner_margin = CASCADE_SPLITS[c - 1] * 0.78 - radius;
                        if inner_margin > 0.0
                            && (center - shadow_focus).length_squared() < inner_margin * inner_margin
                        {
                            continue;
                        }
                    }
                }
                if opt.frustum_culling && !cascade_frustums[c].intersects_sphere(center, radius) {
                    continue;
                }
                self.shadow_nature_scratch.push((kind_idx, nat.model_matrix));
            }
            shadow_cascade_counts[c] = self.shadow_nature_scratch.len();
            if opt.gpu_instancing && !self.shadow_nature_scratch.is_empty() {
                let batches = Self::build_instanced_batches_into(
                    &mut self.shadow_nature_scratch,
                    &mut self.instance_raw_scratch,
                );
                self.queue.write_buffer(
                    &self.shadow_instance_buffers[c],
                    0,
                    bytemuck::cast_slice(&self.instance_raw_scratch),
                );
                shadow_nature_batches[c] = batches;
            }
        }

        // Construções / Vila (Main Pass + Shadow Cascades)
        self.main_building_scratch.clear();
        for b in &scene.buildings {
            if self.main_building_scratch.len() >= MAX_BUILDING_DRAWS {
                break;
            }
            if b.model_index >= self.village_meshes.len() {
                continue;
            }
            if opt.distance_culling && b.position.distance_squared(cam_pos) > cull_dist_sq {
                continue;
            }
            let (local_c, local_r) = self.village_bounds[b.model_index];
            let m = b.model_matrix();
            let world_c = (m * local_c.extend(1.0)).truncate();
            let world_r = local_r * b.scale;
            if opt.frustum_culling && !cam_frustum.intersects_sphere(world_c, world_r) {
                continue;
            }
            self.main_building_scratch.push((b.model_index, m));
        }
        if let Some(preview) = scene.editor_preview {
            if let crate::scene::EditorPreviewKind::Village(idx) = preview.kind {
                if idx < self.village_meshes.len() && self.main_building_scratch.len() < MAX_BUILDING_DRAWS {
                    let m = Mat4::from_translation(preview.position)
                        * Mat4::from_rotation_y(preview.yaw_rad)
                        * Mat4::from_scale(Vec3::splat(preview.scale));
                    self.main_building_scratch.push((idx, m));
                }
            }
        }
        let main_building_batches = if !self.main_building_scratch.is_empty() {
            let batches = Self::build_instanced_batches_into(
                &mut self.main_building_scratch,
                &mut self.instance_raw_scratch,
            );
            self.queue.write_buffer(
                &self.building_instance_buffer,
                0,
                bytemuck::cast_slice(&self.instance_raw_scratch),
            );
            batches
        } else {
            Vec::new()
        };

        let mut shadow_building_batches: [Vec<(usize, u32, u32)>; CASCADE_COUNT] =
            [Vec::new(), Vec::new(), Vec::new()];
        for c in 0..active_cascades {
            self.shadow_building_scratch.clear();
            for b in &scene.buildings {
                if self.shadow_building_scratch.len() >= MAX_BUILDING_DRAWS {
                    break;
                }
                if b.model_index >= self.village_meshes.len() {
                    continue;
                }
                let (local_c, local_r) = self.village_bounds[b.model_index];
                let m = b.model_matrix();
                let world_c = (m * local_c.extend(1.0)).truncate();
                let world_r = local_r * b.scale;
                if opt.frustum_culling && !cascade_frustums[c].intersects_sphere(world_c, world_r) {
                    continue;
                }
                self.shadow_building_scratch.push((b.model_index, m));
            }
            if !self.shadow_building_scratch.is_empty() {
                let batches = Self::build_instanced_batches_into(
                    &mut self.shadow_building_scratch,
                    &mut self.instance_raw_scratch,
                );
                self.queue.write_buffer(
                    &self.building_shadow_buffers[c],
                    0,
                    bytemuck::cast_slice(&self.instance_raw_scratch),
                );
                shadow_building_batches[c] = batches;
            }
        }

        // Assets Realistas PBR (Main Pass + Shadow Cascades)
        self.main_pbr_scratch.clear();
        for p in &scene.pbr_objects {
            if self.main_pbr_scratch.len() >= MAX_PBR_DRAWS {
                break;
            }
            if p.model_index >= self.pbr_meshes.len() {
                continue;
            }
            if opt.distance_culling && p.position.distance_squared(cam_pos) > cull_dist_sq {
                continue;
            }
            let (local_c, local_r) = self.pbr_bounds[p.model_index];
            let m = p.model_matrix();
            let world_c = (m * local_c.extend(1.0)).truncate();
            let world_r = local_r * p.scale;
            if opt.frustum_culling && !cam_frustum.intersects_sphere(world_c, world_r) {
                continue;
            }
            self.main_pbr_scratch.push((p.model_index, m));
        }
        if let Some(s_idx) = sting_pbr_idx {
            for &m in &sting_pbr_mats {
                if self.main_pbr_scratch.len() >= MAX_PBR_DRAWS {
                    break;
                }
                self.main_pbr_scratch.push((s_idx, m));
            }
        }
        if let Some(preview) = scene.editor_preview {
            if let crate::scene::EditorPreviewKind::Pbr(idx) = preview.kind {
                if idx < self.pbr_meshes.len() && self.main_pbr_scratch.len() < MAX_PBR_DRAWS {
                    let m = Mat4::from_translation(preview.position)
                        * Mat4::from_rotation_y(preview.yaw_rad)
                        * Mat4::from_scale(Vec3::splat(preview.scale));
                    self.main_pbr_scratch.push((idx, m));
                }
            }
        }
        let main_pbr_batches = if !self.main_pbr_scratch.is_empty() {
            let batches = Self::build_instanced_batches_into(
                &mut self.main_pbr_scratch,
                &mut self.instance_raw_scratch,
            );
            self.queue.write_buffer(
                &self.pbr_instance_buffer,
                0,
                bytemuck::cast_slice(&self.instance_raw_scratch),
            );
            batches
        } else {
            Vec::new()
        };

        let mut shadow_pbr_batches: [Vec<(usize, u32, u32)>; CASCADE_COUNT] =
            [Vec::new(), Vec::new(), Vec::new()];
        for c in 0..active_cascades {
            self.shadow_pbr_scratch.clear();
            for p in &scene.pbr_objects {
                if self.shadow_pbr_scratch.len() >= MAX_PBR_DRAWS {
                    break;
                }
                if p.model_index >= self.pbr_meshes.len() {
                    continue;
                }
                let (local_c, local_r) = self.pbr_bounds[p.model_index];
                let m = p.model_matrix();
                let world_c = (m * local_c.extend(1.0)).truncate();
                let world_r = local_r * p.scale;
                if opt.frustum_culling && !cascade_frustums[c].intersects_sphere(world_c, world_r) {
                    continue;
                }
                self.shadow_pbr_scratch.push((p.model_index, m));
            }
            if let Some(s_idx) = sting_pbr_idx {
                for &m in &sting_pbr_mats {
                    if self.shadow_pbr_scratch.len() >= MAX_PBR_DRAWS {
                        break;
                    }
                    self.shadow_pbr_scratch.push((s_idx, m));
                }
            }
            if !self.shadow_pbr_scratch.is_empty() {
                let batches = Self::build_instanced_batches_into(
                    &mut self.shadow_pbr_scratch,
                    &mut self.instance_raw_scratch,
                );
                self.queue.write_buffer(
                    &self.pbr_shadow_buffers[c],
                    0,
                    bytemuck::cast_slice(&self.instance_raw_scratch),
                );
                shadow_pbr_batches[c] = batches;
            }
        }

        let mut stats = self.render_view_internal(
            window,
            view_proj,
            cam_pos,
            scene.sun_direction,
            shadow_focus,
            cascade_matrices,
            &cascade_frustums,
            active_cascades,
            opt,
            time_sec,
            scene.player_model_matrix(),
            &item_draws,
            &enemy_main_batches,
            &enemy_shadow_batches,
            &npc_draws,
            &main_nature_batches,
            &main_nature_individual,
            &shadow_nature_batches,
            &main_building_batches,
            &shadow_building_batches,
            &main_pbr_batches,
            &shadow_pbr_batches,
            billboard_count,
            scene.player.inventory.equipped_armor,
            egui_ctx,
            full_output,
        )?;
        stats.nature_visible = nature_visible;
        stats.nature_total = nature_total;
        stats.billboard_count = billboard_count;
        stats.enemies_visible = enemies_visible;
        stats.enemies_total = enemies_total;
        stats.items_visible = items_visible;
        stats.items_total = items_total;
        stats.shadow_cascades = shadow_cascade_counts;
        Ok(stats)
    }

    pub fn render_view(
        &mut self,
        window: &Window,
        view_proj: Mat4,
        camera_pos: Vec3,
        sun_direction: Vec3,
        shadow_focus: Vec3,
        cube_model: Mat4,
        egui_ctx: &egui::Context,
        full_output: egui::FullOutput,
    ) -> Result<(), wgpu::SurfaceError> {
        let mut opt = OptConfig::default();
        opt.grass_compute = false;
        opt.billboards = false;
        let cascade_matrices = [
            Self::compute_cascade_matrix(shadow_focus, CASCADE_SPLITS[0], SHADOW_MAP_SIZE, sun_direction),
            Self::compute_cascade_matrix(shadow_focus, CASCADE_SPLITS[1], SHADOW_MAP_SIZE, sun_direction),
            Self::compute_cascade_matrix(Vec3::ZERO, CASCADE_SPLITS[2], SHADOW_MAP_SIZE, sun_direction),
        ];
        let cascade_frustums = [
            Frustum::from_view_proj(cascade_matrices[0]),
            Frustum::from_view_proj(cascade_matrices[1]),
            Frustum::from_view_proj(cascade_matrices[2]),
        ];
        let empty_batches: [Vec<(usize, u32, u32)>; CASCADE_COUNT] =
            [Vec::new(), Vec::new(), Vec::new()];
        self.render_view_internal(
            window,
            view_proj,
            camera_pos,
            sun_direction,
            shadow_focus,
            cascade_matrices,
            &cascade_frustums,
            CASCADE_COUNT,
            opt,
            0.0,
            cube_model,
            &[],
            &[],
            &[],
            &[],
            &[],
            &[],
            &empty_batches,
            &[],
            &empty_batches,
            &[],
            &empty_batches,
            0,
            Some(ItemType::PeasantArmor),
            egui_ctx,
            full_output,
        )
        .map(|_| ())
    }

    #[allow(clippy::too_many_arguments)]
    fn render_view_internal(
        &mut self,
        window: &Window,
        view_proj: Mat4,
        camera_pos: Vec3,
        sun_direction: Vec3,
        _shadow_focus: Vec3,
        cascade_matrices: [Mat4; CASCADE_COUNT],
        cascade_frustums: &[Frustum; CASCADE_COUNT],
        active_cascades: usize,
        opt: OptConfig,
        time_sec: f32,
        cube_model: Mat4,
        item_draws: &[(usize, Mat4)],
        enemy_main_batches: &[(usize, u32, u32)],
        enemy_shadow_batches: &[(usize, u32, u32)],
        npc_draws: &[(u8, u32, u32, Vec3, bool)],
        main_nature_batches: &[(usize, u32, u32)],
        main_nature_individual: &[(usize, u32)],
        shadow_nature_batches: &[Vec<(usize, u32, u32)>; CASCADE_COUNT],
        main_building_batches: &[(usize, u32, u32)],
        shadow_building_batches: &[Vec<(usize, u32, u32)>; CASCADE_COUNT],
        main_pbr_batches: &[(usize, u32, u32)],
        shadow_pbr_batches: &[Vec<(usize, u32, u32)>; CASCADE_COUNT],
        billboard_count: usize,
        equipped_armor: Option<ItemType>,
        egui_ctx: &egui::Context,
        full_output: egui::FullOutput,
    ) -> Result<RenderStats, wgpu::SurfaceError> {
        for c in 0..active_cascades {
            self.queue.write_buffer(
                &self.light_uniform_buffer,
                (c * MODEL_STRIDE) as u64,
                bytemuck::bytes_of(&LightUniform {
                    view_proj: cascade_matrices[c].to_cols_array_2d(),
                    wind: [time_sec, 0.0, 0.0, 0.0],
                }),
            );
        }

        let scene_uniform = SceneUniform {
            view_proj: view_proj.to_cols_array_2d(),
            light_view_proj: [
                cascade_matrices[0].to_cols_array_2d(),
                cascade_matrices[1].to_cols_array_2d(),
                cascade_matrices[2].to_cols_array_2d(),
            ],
            cascade_splits: [
                CASCADE_SPLITS[0],
                CASCADE_SPLITS[1],
                CASCADE_SPLITS[2],
                if opt.shadow_cascades { 1.0 } else { 0.0 },
            ],
            light_dir: [
                sun_direction.x,
                sun_direction.y,
                sun_direction.z,
                if opt.pbr_reflections { 1.0 } else { 0.0 },
            ],
            camera_pos: [camera_pos.x, camera_pos.y, camera_pos.z, time_sec],
        };
        self.queue
            .write_buffer(&self.scene_uniform_buffer, 0, bytemuck::bytes_of(&scene_uniform));

        let terrain_model = ModelUniform {
            model: Mat4::IDENTITY.to_cols_array_2d(),
        };
        self.queue
            .write_buffer(&self.dynamic_model_buffer, 0, bytemuck::bytes_of(&terrain_model));

        let player_model = ModelUniform {
            model: cube_model.to_cols_array_2d(),
        };
        self.queue.write_buffer(
            &self.dynamic_model_buffer,
            MODEL_STRIDE as u64,
            bytemuck::bytes_of(&player_model),
        );

        let output = self.surface.get_current_texture()?;
        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let screen_descriptor = ScreenDescriptor {
            size_in_pixels: [self.config.width, self.config.height],
            pixels_per_point: window.scale_factor() as f32,
        };
        let paint_jobs = egui_ctx.tessellate(full_output.shapes, full_output.pixels_per_point);

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Main Render Encoder"),
            });

        for (id, image_delta) in &full_output.textures_delta.set {
            self.egui_renderer
                .update_texture(&self.device, &self.queue, *id, image_delta);
        }
        self.egui_renderer.update_buffers(
            &self.device,
            &self.queue,
            &mut encoder,
            &paint_jobs,
            &screen_descriptor,
        );

        let mut draw_calls = 0usize;

        // 0. Compute Pass (Grama Procedural)
        if opt.grass_compute {
            let mut cpass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Grass Compute Pass"),
                timestamp_writes: None,
            });
            cpass.set_pipeline(&self.grass_compute_pipeline);
            cpass.set_bind_group(0, &self.grass_compute_bind_group, &[]);
            let wg = (GRASS_GRID_DIM + 7) / 8;
            cpass.dispatch_workgroups(wg, wg, 1);
        }

        // 1. Shadow Map Passes (3 Cascades ou 1 Cascata Global)
        for c in 0..active_cascades {
            let light_offset = (c * MODEL_STRIDE) as u32;
            let mut shadow_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Shadow Cascade Pass"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow_cascade_views[c],
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            shadow_pass.set_pipeline(&self.shadow_pipeline);
            shadow_pass.set_bind_group(0, &self.light_bind_group, &[light_offset]);

            shadow_pass.set_bind_group(1, &self.dynamic_model_bind_group, &[0]);
            shadow_pass.set_vertex_buffer(0, self.terrain_mesh.vertex_buffer.slice(..));
            shadow_pass.set_index_buffer(
                self.terrain_mesh.index_buffer.slice(..),
                wgpu::IndexFormat::Uint32,
            );
            shadow_pass.draw_indexed(0..self.terrain_mesh.num_indices, 0, 0..1);
            draw_calls += 1;

            if opt.gpu_instancing {
                if !shadow_nature_batches[c].is_empty() {
                    shadow_pass.set_pipeline(&self.textured_shadow_pipeline);
                    shadow_pass.set_bind_group(0, &self.light_bind_group, &[light_offset]);
                    shadow_pass.set_vertex_buffer(1, self.shadow_instance_buffers[c].slice(..));
                    for &(kind_idx, start, count) in &shadow_nature_batches[c] {
                        if let Some(Some(mesh)) = self.nature_meshes.get(kind_idx) {
                            shadow_pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                            shadow_pass.set_index_buffer(
                                mesh.index_buffer.slice(..),
                                wgpu::IndexFormat::Uint32,
                            );
                            shadow_pass.draw_indexed(
                                0..mesh.num_indices,
                                0,
                                start..(start + count),
                            );
                            draw_calls += 1;
                        }
                    }
                }
            } else {
                for &(kind_idx, model_slot) in main_nature_individual {
                    if let Some(Some(mesh)) = self.nature_meshes.get(kind_idx) {
                        shadow_pass.set_bind_group(
                            1,
                            &self.dynamic_model_bind_group,
                            &[model_slot * MODEL_STRIDE as u32],
                        );
                        shadow_pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                        shadow_pass.set_index_buffer(
                            mesh.index_buffer.slice(..),
                            wgpu::IndexFormat::Uint32,
                        );
                        shadow_pass.draw_indexed(0..mesh.num_indices, 0, 0..1);
                        draw_calls += 1;
                    }
                }
            }

            if !shadow_building_batches[c].is_empty() {
                shadow_pass.set_pipeline(&self.textured_shadow_pipeline);
                shadow_pass.set_bind_group(0, &self.light_bind_group, &[light_offset]);
                shadow_pass.set_vertex_buffer(1, self.building_shadow_buffers[c].slice(..));
                for &(mdl_idx, start, count) in &shadow_building_batches[c] {
                    if let Some(mesh) = self.village_meshes.get(mdl_idx) {
                        shadow_pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                        shadow_pass.set_index_buffer(
                            mesh.index_buffer.slice(..),
                            wgpu::IndexFormat::Uint32,
                        );
                        shadow_pass.draw_indexed(0..mesh.num_indices, 0, start..(start + count));
                        draw_calls += 1;
                    }
                }
            }

            if !shadow_pbr_batches[c].is_empty() {
                shadow_pass.set_pipeline(&self.pbr_shadow_pipeline);
                shadow_pass.set_bind_group(0, &self.light_bind_group, &[light_offset]);
                shadow_pass.set_vertex_buffer(1, self.pbr_shadow_buffers[c].slice(..));
                for &(mdl_idx, start, count) in &shadow_pbr_batches[c] {
                    if let Some(mesh) = self.pbr_meshes.get(mdl_idx) {
                        shadow_pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                        shadow_pass.set_index_buffer(
                            mesh.index_buffer.slice(..),
                            wgpu::IndexFormat::Uint32,
                        );
                        shadow_pass.draw_indexed(0..mesh.num_indices, 0, start..(start + count));
                        draw_calls += 1;
                    }
                }
            }

            if let Some(ref skinned_mesh) = self.skinned_player_mesh {
                shadow_pass.set_pipeline(&self.skinned_shadow_pipeline);
                shadow_pass.set_bind_group(0, &self.light_bind_group, &[light_offset]);
                shadow_pass.set_bind_group(1, &self.dynamic_model_bind_group, &[MODEL_STRIDE as u32]);
                shadow_pass.set_bind_group(2, &self.bones_bind_group, &[0]);
                shadow_pass.set_vertex_buffer(0, skinned_mesh.vertex_buffer.slice(..));
                shadow_pass.set_index_buffer(
                    skinned_mesh.index_buffer.slice(..),
                    wgpu::IndexFormat::Uint32,
                );
                shadow_pass.draw_indexed(0..skinned_mesh.num_indices, 0, 0..1);
                draw_calls += 1;

                let outfit_mesh = match equipped_armor {
                    Some(ItemType::PeasantArmor) => self.outfit_peasant_mesh.as_ref(),
                    Some(ItemType::RangerArmor) => self.outfit_ranger_mesh.as_ref(),
                    _ => None,
                };
                if let Some(outfit) = outfit_mesh {
                    shadow_pass.set_vertex_buffer(0, outfit.vertex_buffer.slice(..));
                    shadow_pass.set_index_buffer(outfit.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    shadow_pass.draw_indexed(0..outfit.num_indices, 0, 0..1);
                    draw_calls += 1;
                }
            } else {
                shadow_pass.set_pipeline(&self.shadow_pipeline);
                shadow_pass.set_bind_group(0, &self.light_bind_group, &[light_offset]);
                shadow_pass.set_bind_group(1, &self.dynamic_model_bind_group, &[MODEL_STRIDE as u32]);
                shadow_pass.set_vertex_buffer(0, self.cube_mesh.vertex_buffer.slice(..));
                shadow_pass.set_index_buffer(
                    self.cube_mesh.index_buffer.slice(..),
                    wgpu::IndexFormat::Uint32,
                );
                shadow_pass.draw_indexed(0..self.cube_mesh.num_indices, 0, 0..1);
                draw_calls += 1;
            }

            let enemy_shadow_max_cascade = if opt.shadow_cascades && opt.shadow_smart_culling {
                1
            } else {
                2
            };
            if !enemy_shadow_batches.is_empty() && c < enemy_shadow_max_cascade {
                shadow_pass.set_pipeline(&self.skinned_shadow_instanced_pipeline);
                shadow_pass.set_bind_group(0, &self.light_bind_group, &[light_offset]);
                shadow_pass.set_bind_group(1, &self.enemy_bones_bind_group, &[]);
                shadow_pass.set_vertex_buffer(1, self.enemy_shadow_instance_buffer.slice(..));
                for &(arch_idx, start, count) in enemy_shadow_batches {
                    if let Some(ref e_mesh) = self.enemy_meshes[arch_idx] {
                        shadow_pass.set_vertex_buffer(0, e_mesh.vertex_buffer.slice(..));
                        shadow_pass.set_index_buffer(
                            e_mesh.index_buffer.slice(..),
                            wgpu::IndexFormat::Uint32,
                        );
                        shadow_pass.draw_indexed(0..e_mesh.num_indices, 0, start..(start + count));
                        draw_calls += 1;
                    }
                }
            }
            if !npc_draws.is_empty() && c < enemy_shadow_max_cascade {
                shadow_pass.set_pipeline(&self.skinned_shadow_pipeline);
                shadow_pass.set_bind_group(0, &self.light_bind_group, &[light_offset]);
                for &(kind_u8, bone_slot, model_slot, pos, _) in npc_draws {
                    if opt.frustum_culling
                        && !cascade_frustums[c].intersects_sphere(pos + Vec3::Y, 2.2)
                    {
                        continue;
                    }
                    let base_opt = match kind_u8 {
                        0 | 1 | 3 => self.npc_female_mesh.as_ref().or(self.skinned_player_mesh.as_ref()),
                        _ => self.skinned_player_mesh.as_ref(),
                    };
                    let Some(base_mesh) = base_opt else { continue; };
                    shadow_pass.set_bind_group(
                        1,
                        &self.dynamic_model_bind_group,
                        &[model_slot * MODEL_STRIDE as u32],
                    );
                    shadow_pass.set_bind_group(
                        2,
                        &self.bones_bind_group,
                        &[bone_slot * BONE_STRIDE as u32],
                    );
                    shadow_pass.set_vertex_buffer(0, base_mesh.vertex_buffer.slice(..));
                    shadow_pass.set_index_buffer(base_mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    shadow_pass.draw_indexed(0..base_mesh.num_indices, 0, 0..1);
                    draw_calls += 1;

                    let outfit = match kind_u8 {
                        0 => self.outfit_female_ranger_mesh.as_ref(),
                        1 => self.outfit_female_peasant_mesh.as_ref(),
                        2 => self.outfit_ranger_mesh.as_ref(),
                        4 => self.outfit_peasant_mesh.as_ref(),
                        _ => None,
                    };
                    if let Some(o_mesh) = outfit {
                        shadow_pass.set_vertex_buffer(0, o_mesh.vertex_buffer.slice(..));
                        shadow_pass.set_index_buffer(o_mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                        shadow_pass.draw_indexed(0..o_mesh.num_indices, 0, 0..1);
                        draw_calls += 1;
                    }
                }
            }
        }

        // 2. Main 3D Pass
        {
            let mut main_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Main 3D Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.45,
                            g: 0.68,
                            b: 0.90,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            main_pass.set_pipeline(&self.main_pipeline);
            main_pass.set_bind_group(0, &self.scene_bind_group, &[]);

            main_pass.set_bind_group(1, &self.dynamic_model_bind_group, &[0]);
            main_pass.set_vertex_buffer(0, self.terrain_mesh.vertex_buffer.slice(..));
            main_pass.set_index_buffer(
                self.terrain_mesh.index_buffer.slice(..),
                wgpu::IndexFormat::Uint32,
            );
            main_pass.draw_indexed(0..self.terrain_mesh.num_indices, 0, 0..1);
            draw_calls += 1;

            for (i, &(mesh_idx, _)) in item_draws.iter().enumerate() {
                let mesh = &self.item_meshes[mesh_idx];
                main_pass.set_bind_group(
                    1,
                    &self.dynamic_model_bind_group,
                    &[((i + 2) * MODEL_STRIDE) as u32],
                );
                main_pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                main_pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                main_pass.draw_indexed(0..mesh.num_indices, 0, 0..1);
                draw_calls += 1;
            }

            if opt.gpu_instancing {
                if !main_nature_batches.is_empty() {
                    main_pass.set_pipeline(&self.textured_pipeline);
                    main_pass.set_bind_group(0, &self.scene_bind_group, &[]);
                    main_pass.set_bind_group(1, &self.nature_tex_bind_group, &[]);
                    main_pass.set_vertex_buffer(1, self.nature_instance_buffer.slice(..));
                    for &(kind_idx, start, count) in main_nature_batches {
                        if let Some(Some(mesh)) = self.nature_meshes.get(kind_idx) {
                            main_pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                            main_pass.set_index_buffer(
                                mesh.index_buffer.slice(..),
                                wgpu::IndexFormat::Uint32,
                            );
                            main_pass.draw_indexed(
                                0..mesh.num_indices,
                                0,
                                start..(start + count),
                            );
                            draw_calls += 1;
                        }
                    }
                }
            } else {
                for &(kind_idx, model_slot) in main_nature_individual {
                    if let Some(Some(mesh)) = self.nature_meshes.get(kind_idx) {
                        main_pass.set_bind_group(
                            1,
                            &self.dynamic_model_bind_group,
                            &[model_slot * MODEL_STRIDE as u32],
                        );
                        main_pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                        main_pass.set_index_buffer(
                            mesh.index_buffer.slice(..),
                            wgpu::IndexFormat::Uint32,
                        );
                        main_pass.draw_indexed(0..mesh.num_indices, 0, 0..1);
                        draw_calls += 1;
                    }
                }
            }

            if !main_building_batches.is_empty() {
                main_pass.set_pipeline(&self.textured_pipeline);
                main_pass.set_bind_group(0, &self.scene_bind_group, &[]);
                main_pass.set_bind_group(1, &self.village_tex_bind_group, &[]);
                main_pass.set_vertex_buffer(1, self.building_instance_buffer.slice(..));
                for &(mdl_idx, start, count) in main_building_batches {
                    if let Some(mesh) = self.village_meshes.get(mdl_idx) {
                        main_pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                        main_pass.set_index_buffer(
                            mesh.index_buffer.slice(..),
                            wgpu::IndexFormat::Uint32,
                        );
                        main_pass.draw_indexed(0..mesh.num_indices, 0, start..(start + count));
                        draw_calls += 1;
                    }
                }
            }

            if !main_pbr_batches.is_empty() {
                main_pass.set_pipeline(&self.pbr_pipeline);
                main_pass.set_bind_group(0, &self.scene_bind_group, &[]);
                main_pass.set_vertex_buffer(1, self.pbr_instance_buffer.slice(..));
                for &(mdl_idx, start, count) in main_pbr_batches {
                    if let (Some(mesh), Some(bg)) =
                        (self.pbr_meshes.get(mdl_idx), self.pbr_tex_bind_groups.get(mdl_idx))
                    {
                        main_pass.set_bind_group(1, bg, &[]);
                        main_pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                        main_pass.set_index_buffer(
                            mesh.index_buffer.slice(..),
                            wgpu::IndexFormat::Uint32,
                        );
                        main_pass.draw_indexed(0..mesh.num_indices, 0, start..(start + count));
                        draw_calls += 1;
                    }
                }
            }

            if let Some(ref skinned_mesh) = self.skinned_player_mesh {
                main_pass.set_pipeline(&self.skinned_pipeline);
                main_pass.set_bind_group(0, &self.scene_bind_group, &[]);
                main_pass.set_bind_group(1, &self.dynamic_model_bind_group, &[MODEL_STRIDE as u32]);
                main_pass.set_bind_group(2, &self.bones_bind_group, &[0]);
                main_pass.set_bind_group(3, &self.char_tex_bind_group, &[]);
                main_pass.set_vertex_buffer(0, skinned_mesh.vertex_buffer.slice(..));
                main_pass.set_index_buffer(
                    skinned_mesh.index_buffer.slice(..),
                    wgpu::IndexFormat::Uint32,
                );
                main_pass.draw_indexed(0..skinned_mesh.num_indices, 0, 0..1);
                draw_calls += 1;

                let outfit_mesh = match equipped_armor {
                    Some(ItemType::PeasantArmor) => self.outfit_peasant_mesh.as_ref(),
                    Some(ItemType::RangerArmor) => self.outfit_ranger_mesh.as_ref(),
                    _ => None,
                };
                if let Some(outfit) = outfit_mesh {
                    main_pass.set_vertex_buffer(0, outfit.vertex_buffer.slice(..));
                    main_pass.set_index_buffer(outfit.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    main_pass.draw_indexed(0..outfit.num_indices, 0, 0..1);
                    draw_calls += 1;
                }
            } else {
                main_pass.set_pipeline(&self.main_pipeline);
                main_pass.set_bind_group(0, &self.scene_bind_group, &[]);
                main_pass.set_bind_group(1, &self.dynamic_model_bind_group, &[MODEL_STRIDE as u32]);
                main_pass.set_vertex_buffer(0, self.cube_mesh.vertex_buffer.slice(..));
                main_pass.set_index_buffer(
                    self.cube_mesh.index_buffer.slice(..),
                    wgpu::IndexFormat::Uint32,
                );
                main_pass.draw_indexed(0..self.cube_mesh.num_indices, 0, 0..1);
                draw_calls += 1;
            }

            if !enemy_main_batches.is_empty() {
                main_pass.set_pipeline(&self.skinned_instanced_pipeline);
                main_pass.set_bind_group(0, &self.scene_bind_group, &[]);
                main_pass.set_bind_group(1, &self.enemy_bones_bind_group, &[]);
                main_pass.set_bind_group(2, &self.char_tex_bind_group, &[]);
                main_pass.set_vertex_buffer(1, self.enemy_instance_buffer.slice(..));
                for &(arch_idx, start, count) in enemy_main_batches {
                    if let Some(ref e_mesh) = self.enemy_meshes[arch_idx] {
                        main_pass.set_vertex_buffer(0, e_mesh.vertex_buffer.slice(..));
                        main_pass.set_index_buffer(
                            e_mesh.index_buffer.slice(..),
                            wgpu::IndexFormat::Uint32,
                        );
                        main_pass.draw_indexed(0..e_mesh.num_indices, 0, start..(start + count));
                        draw_calls += 1;
                    }
                }
            }

            if !npc_draws.is_empty() {
                main_pass.set_pipeline(&self.skinned_pipeline);
                main_pass.set_bind_group(0, &self.scene_bind_group, &[]);
                main_pass.set_bind_group(3, &self.char_tex_bind_group, &[]);
                for &(kind_u8, bone_slot, model_slot, _, in_cam) in npc_draws {
                    if !in_cam {
                        continue;
                    }
                    let base_opt = match kind_u8 {
                        0 | 1 | 3 => self.npc_female_mesh.as_ref().or(self.skinned_player_mesh.as_ref()),
                        _ => self.skinned_player_mesh.as_ref(),
                    };
                    let Some(base_mesh) = base_opt else { continue; };
                    main_pass.set_bind_group(
                        1,
                        &self.dynamic_model_bind_group,
                        &[model_slot * MODEL_STRIDE as u32],
                    );
                    main_pass.set_bind_group(
                        2,
                        &self.bones_bind_group,
                        &[bone_slot * BONE_STRIDE as u32],
                    );
                    main_pass.set_vertex_buffer(0, base_mesh.vertex_buffer.slice(..));
                    main_pass.set_index_buffer(base_mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    main_pass.draw_indexed(0..base_mesh.num_indices, 0, 0..1);
                    draw_calls += 1;

                    let outfit = match kind_u8 {
                        0 => self.outfit_female_ranger_mesh.as_ref(),
                        1 => self.outfit_female_peasant_mesh.as_ref(),
                        2 => self.outfit_ranger_mesh.as_ref(),
                        4 => self.outfit_peasant_mesh.as_ref(),
                        _ => None,
                    };
                    if let Some(o_mesh) = outfit {
                        main_pass.set_vertex_buffer(0, o_mesh.vertex_buffer.slice(..));
                        main_pass.set_index_buffer(o_mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                        main_pass.draw_indexed(0..o_mesh.num_indices, 0, 0..1);
                        draw_calls += 1;
                    }
                }
            }

            if opt.billboards && billboard_count > 0 {
                main_pass.set_pipeline(&self.billboard_pipeline);
                main_pass.set_bind_group(0, &self.scene_bind_group, &[]);
                let bb_bg = if opt.mipmaps {
                    &self.billboard_bind_group_mip
                } else {
                    &self.billboard_bind_group_nomip
                };
                main_pass.set_bind_group(1, bb_bg, &[]);
                main_pass.set_vertex_buffer(0, self.billboard_instance_buffer.slice(..));
                main_pass.draw(0..6, 0..billboard_count as u32);
                draw_calls += 1;
            }

            if opt.grass_compute {
                if let Some(ref grass_mesh) = self.grass_mesh {
                    main_pass.set_pipeline(&self.grass_render_pipeline);
                    main_pass.set_bind_group(0, &self.scene_bind_group, &[]);
                    main_pass.set_vertex_buffer(0, grass_mesh.vertex_buffer.slice(..));
                    main_pass.set_vertex_buffer(1, self.grass_instance_buffer.slice(..));
                    main_pass.set_index_buffer(
                        grass_mesh.index_buffer.slice(..),
                        wgpu::IndexFormat::Uint32,
                    );
                    main_pass.draw_indexed_indirect(&self.grass_indirect_buffer, 0);
                    draw_calls += 1;
                }
            }
        }

        // 3. UI Pass (egui)
        {
            let render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("UI Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            let mut render_pass = render_pass.forget_lifetime();
            self.egui_renderer
                .render(&mut render_pass, &paint_jobs, &screen_descriptor);
        }

        for id in &full_output.textures_delta.free {
            self.egui_renderer.free_texture(id);
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        output.present();

        Ok(RenderStats {
            draw_calls,
            ..Default::default()
        })
    }
}
