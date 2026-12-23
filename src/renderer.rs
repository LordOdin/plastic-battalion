use crate::camera::{Camera, FOV};
use crate::gpu::{Arena, Buffer, Gpu, Image, ImageInfo, Result, vk_error};
use crate::battle::Battle;
use crate::effects::{Effects, FIXTURES, MAX_PIECES, MAX_SPARKS, Spark};
use crate::scene::{FIGURES, FIRST_FIGURE, Instance, MESHES, SOLDIERS, Scene};
use crate::ui::{Ui, ATLAS, MAX_POINTS, Point};
use crate::text::{MAX_GLYPHS, Text};
use ash::vk::{self, Format, ImageLayout as Layout, ImageUsageFlags as Usage};
use kit::math::{Mat4, Vec3, vec3};

const FRAMES: usize = 2;
const BONES: usize = 10;
const MAX_UNITS: usize = sim::MAX_UNITS;
pub const MAX_PROPS: usize = 256;
const LEVELS: usize = 4;
const BUCKETS: usize = FIGURES * LEVELS * 2;
const LISTS: u64 = 16384; // Matches the word offset in cull.slang.
const _: () = assert!(BUCKETS * 20 <= LISTS as usize);

#[test]
fn figure_detail_never_increases_with_distance() {
    for (figure, data) in MESHES[FIRST_FIGURE..].iter().enumerate() {
        let mesh = kit::mesh::read(data);
        assert_eq!(mesh.lods.len(), LEVELS, "figure {figure}");
        for (level, pair) in mesh.lods.windows(2).enumerate() {
            assert!(pair[0].index_count >= pair[1].index_count, "figure {figure} gains triangles after LOD {level}");
        }
    }
}

const SHADOW_SIZE: u32 = 2048;
const WOOD_SIZE: u32 = 2048;
const WOOD_LEVELS: u32 = 12;
const NEAR: f32 = 0.5;
const SAMPLES: vk::SampleCountFlags = vk::SampleCountFlags::TYPE_4;
const HDR_FORMAT: Format = Format::B10G11R11_UFLOAT_PACK32;
const DEPTH_FORMAT: Format = Format::D32_SFLOAT;
const SHADOW_FORMAT: Format = Format::D16_UNORM;
pub const PASSES: [&str; 7] = ["sort", "shadow", "depth", "contact", "scene", "lens", "final"];

mod slot {
    pub const WOOD_COLOR: u32 = 0;
    pub const SHADOW: u32 = 2;
    pub const DEPTH: u32 = 3;
    pub const AO_RAW: u32 = 4;
    pub const AO: u32 = 5;
    pub const HDR: u32 = 6;
    pub const LENS_SHARP: u32 = 7;
    pub const LENS: u32 = 8;
    pub const BLOOM: u32 = 9;
    pub const BLOOM_LEVELS: u32 = 5;
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Globals {
    bones: u64,
    poses: u64,
    view_projection: Mat4,
    sun_projection: Mat4,
    eye: Vec3,
    near: f32,
    right: Vec3,
    time: f32,
    up: Vec3,
    focus: f32,
    forward: Vec3,
    aperture: f32,
    sun_direction: Vec3,
    sun_texel: f32,
    sun_color: Vec3,
    sun_range: f32,
    resolution: [f32; 2],
    half_resolution: [f32; 2],
    irradiance: [[f32; 4]; 9],
    tick_blend: f32,
    unit_count: u32,
    prop_count: u32,
    side_slope: f32,
    up_slope: f32,
    shadow_reach: f32,
    marker: [f32; 2],
    marker_age: f32,
    marker_kind: f32,
    chosen: [f32; 2],
    chosen_radius: f32,
    map_sun: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Push {
    globals: u64,
    vertices: u64,
    instances: u64,
    list: u64,
    center: Vec3,
    extent: f32,
    source: u32,
    target: u32,
    size: [f32; 2],
}

struct Lod {
    vertices: u64,
    index_offset: u64,
    index_count: u32,
}

struct Mesh {
    center: Vec3,
    extent: f32,
    lods: Vec<Lod>,
}

struct Frame {
    pool: vk::CommandPool,
    cmd: vk::CommandBuffer,
    fence: vk::Fence,
    acquired: vk::Semaphore,
    queries: vk::QueryPool,
    timed: bool,
    globals: Buffer,
    units: Buffer,
    counts: Buffer,
    version: u64,
    pieces: Buffer,
    pieces_version: u64,
    sparks: Buffer,
    glyphs: Buffer,
    ui: Buffer,
    upload: Buffer,
}

struct Pipelines {
    layout: vk::PipelineLayout,
    cull: vk::Pipeline,
    shadow: vk::Pipeline,
    depth: vk::Pipeline,
    scene: vk::Pipeline,
    brick: vk::Pipeline,
    sky: vk::Pipeline,
    ring: vk::Pipeline,
    spark: vk::Pipeline,
    last: vk::Pipeline,
    text: vk::Pipeline,
    ui: vk::Pipeline,
    wood: vk::Pipeline,
    ao: vk::Pipeline,
    ao_blur: vk::Pipeline,
    lens_prepare: vk::Pipeline,
    lens_blur: vk::Pipeline,
    bloom_down: vk::Pipeline,
    bloom_up: vk::Pipeline,
}

struct Targets {
    width: u32,
    height: u32,
    depth_ms: Image,
    depth: Image,
    color_ms: Image,
    color: Image,
    ao_raw: Image,
    ao: Image,
    lens_sharp: Image,
    lens: Image,
    bloom: Image,
}

struct Swapchain {
    raw: vk::SwapchainKHR,
    images: Vec<Image>,
    done: Vec<vk::Semaphore>,
}

pub struct Stats {
    pub passes: [f32; 7],
    pub gpu: f32,
    pub triangles: u64,
    pub units: usize,
    pub video_memory: u64,
}

pub struct Renderer {
    frames: Vec<Frame>,
    frame: usize,
    fixed: Arena,
    sized: Arena,
    meshes: Vec<Mesh>,
    geometry: Buffer,
    bones: Buffer,
    poses: u64,
    workshop: Arena,
    models: Option<Buffer>,
    pub overhead: bool,
    irradiance: [[f32; 4]; 9],
    shadow: Image,
    atlas: Image,
    atlas_revision: u32,
    samplers: [vk::Sampler; 4],
    set_layout: vk::DescriptorSetLayout,
    set_pool: vk::DescriptorPool,
    set: vk::DescriptorSet,
    pipelines: Pipelines,
    targets: Option<Targets>,
    swapchain: Option<Swapchain>,
    vsync: bool,
    pub blur: bool,
    stale: bool,
    instances: Buffer,
    draws: Buffer,
    template: Vec<vk::DrawIndexedIndirectCommand>,
    pub stats: Stats,
    gpu: Gpu,
}

fn bytes<T>(v: &T) -> &[u8] {
    unsafe { std::slice::from_raw_parts(v as *const T as *const u8, size_of::<T>()) }
}

fn half(v: u32) -> u32 {
    v.div_ceil(2).max(1)
}

macro_rules! spirv {
    ($name:literal) => {
        include_bytes!(concat!("../assets/shaders/", $name, ".spv"))
    };
}

struct Raster<'a> {
    vertex: &'a [u8],
    fragment: Option<&'a [u8]>,
    color: Option<Format>,
    depth: Option<Format>,
    samples: vk::SampleCountFlags,
    compare: vk::CompareOp,
    write: bool,
    bias: bool,
    blend: bool,
    cull: vk::CullModeFlags,
}

fn raster(gpu: &Gpu, layout: vk::PipelineLayout, r: &Raster) -> Result<vk::Pipeline> {
    unsafe {
        let vertex = gpu.shader(r.vertex)?;
        let fragment = r.fragment.map(|f| gpu.shader(f)).transpose()?;
        let mut stages = vec![vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::VERTEX).module(vertex).name(c"main")];
        if let Some(f) = fragment {
            stages.push(vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::FRAGMENT).module(f).name(c"main"));
        }
        let input = vk::PipelineVertexInputStateCreateInfo::default();
        let assembly = vk::PipelineInputAssemblyStateCreateInfo::default().topology(vk::PrimitiveTopology::TRIANGLE_LIST);
        let viewport = vk::PipelineViewportStateCreateInfo::default().viewport_count(1).scissor_count(1);
        let mut solid = vk::PipelineRasterizationStateCreateInfo::default()
            .cull_mode(r.cull)
            .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
            .line_width(1.0);
        if r.bias {
            solid = solid.depth_bias_enable(true).depth_bias_constant_factor(1.0).depth_bias_slope_factor(1.6);
        }
        let samples = vk::PipelineMultisampleStateCreateInfo::default().rasterization_samples(r.samples);
        let depth = vk::PipelineDepthStencilStateCreateInfo::default()
            .depth_test_enable(r.depth.is_some())
            .depth_write_enable(r.write)
            .depth_compare_op(r.compare);
        let mut attachment = vk::PipelineColorBlendAttachmentState::default().color_write_mask(vk::ColorComponentFlags::RGBA);
        if r.blend {
            attachment = attachment
                .blend_enable(true)
                .src_color_blend_factor(vk::BlendFactor::SRC_ALPHA)
                .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA);
        }
        let attachments = [attachment];
        let formats = [r.color.unwrap_or_default()];
        let count = r.color.is_some() as usize;
        let blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(&attachments[..count]);
        let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&[vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR]);
        let mut rendering = vk::PipelineRenderingCreateInfo::default()
            .color_attachment_formats(&formats[..count])
            .depth_attachment_format(r.depth.unwrap_or_default());
        let info = vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages)
            .vertex_input_state(&input)
            .input_assembly_state(&assembly)
            .viewport_state(&viewport)
            .rasterization_state(&solid)
            .multisample_state(&samples)
            .depth_stencil_state(&depth)
            .color_blend_state(&blend)
            .dynamic_state(&dynamic)
            .layout(layout)
            .push_next(&mut rendering);
        let made = gpu.device.create_graphics_pipelines(vk::PipelineCache::null(), &[info], None).map_err(|e| vk_error(e.1));
        gpu.device.destroy_shader_module(vertex, None);
        if let Some(f) = fragment {
            gpu.device.destroy_shader_module(f, None);
        }
        Ok(made?[0])
    }
}

fn compute(gpu: &Gpu, layout: vk::PipelineLayout, code: &[u8]) -> Result<vk::Pipeline> {
    unsafe {
        let module = gpu.shader(code)?;
        let stage = vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::COMPUTE).module(module).name(c"main");
        let info = vk::ComputePipelineCreateInfo::default().stage(stage).layout(layout);
        let made = gpu.device.create_compute_pipelines(vk::PipelineCache::null(), &[info], None).map_err(|e| vk_error(e.1));
        gpu.device.destroy_shader_module(module, None);
        Ok(made?[0])
    }
}

impl Pipelines {
    fn new(gpu: &Gpu, set: vk::DescriptorSetLayout, screen: Format) -> Result<Pipelines> {
        let sets = [set];
        let ranges = [vk::PushConstantRange { stage_flags: vk::ShaderStageFlags::ALL, offset: 0, size: size_of::<Push>() as u32 }];
        let info = vk::PipelineLayoutCreateInfo::default().set_layouts(&sets).push_constant_ranges(&ranges);
        let layout = unsafe { gpu.device.create_pipeline_layout(&info, None) }.map_err(vk_error)?;
        let shadow = Raster {
            vertex: spirv!("shadow"),
            fragment: None,
            color: None,
            depth: Some(SHADOW_FORMAT),
            samples: vk::SampleCountFlags::TYPE_1,
            compare: vk::CompareOp::LESS_OR_EQUAL,
            write: true,
            bias: true,
            blend: false,
            cull: vk::CullModeFlags::NONE,
        };
        let depth = Raster {
            vertex: spirv!("depth"),
            depth: Some(DEPTH_FORMAT),
            samples: SAMPLES,
            compare: vk::CompareOp::GREATER,
            bias: false,
            cull: vk::CullModeFlags::BACK,
            ..shadow
        };
        let scene = Raster {
            vertex: spirv!("scene_vs"),
            fragment: Some(spirv!("scene_fs")),
            color: Some(HDR_FORMAT),
            compare: vk::CompareOp::EQUAL,
            write: false,
            ..depth
        };
        let sky = Raster { vertex: spirv!("screen_vs"), fragment: Some(spirv!("sky_fs")), cull: vk::CullModeFlags::NONE, ..scene };
        let ring = Raster {
            vertex: spirv!("ring_vs"),
            fragment: Some(spirv!("ring_fs")),
            compare: vk::CompareOp::GREATER,
            blend: true,
            cull: vk::CullModeFlags::NONE,
            ..scene
        };
        let spark = Raster { vertex: spirv!("spark_vs"), fragment: Some(spirv!("spark_fs")), ..ring };
        let last = Raster { fragment: Some(spirv!("final_fs")), color: Some(screen), depth: None, samples: vk::SampleCountFlags::TYPE_1, ..sky };
        let text = Raster { vertex: spirv!("text_vs"), fragment: Some(spirv!("text_fs")), blend: true, ..last };
        Ok(Pipelines {
            layout,
            cull: compute(gpu, layout, spirv!("cull"))?,
            shadow: raster(gpu, layout, &shadow)?,
            depth: raster(gpu, layout, &depth)?,
            scene: raster(gpu, layout, &scene)?,
            brick: raster(gpu, layout, &Raster { compare: vk::CompareOp::GREATER, blend: true, ..scene })?,
            sky: raster(gpu, layout, &sky)?,
            ring: raster(gpu, layout, &ring)?,
            spark: raster(gpu, layout, &spark)?,
            last: raster(gpu, layout, &last)?,
            text: raster(gpu, layout, &text)?,
            ui: raster(gpu, layout, &Raster { vertex: spirv!("ui_vs"), fragment: Some(spirv!("ui_fs")), ..text })?,
            wood: compute(gpu, layout, spirv!("wood"))?,
            ao: compute(gpu, layout, spirv!("ao"))?,
            ao_blur: compute(gpu, layout, spirv!("ao_blur"))?,
            lens_prepare: compute(gpu, layout, spirv!("lens_prepare"))?,
            lens_blur: compute(gpu, layout, spirv!("lens_blur"))?,
            bloom_down: compute(gpu, layout, spirv!("bloom_down"))?,
            bloom_up: compute(gpu, layout, spirv!("bloom_up"))?,
        })
    }

    fn all(&self) -> [vk::Pipeline; 18] {
        [
            self.cull, self.shadow, self.depth, self.scene, self.brick, self.sky, self.ring, self.spark, self.last, self.text, self.ui, self.wood, self.ao, self.ao_blur,
            self.lens_prepare, self.lens_blur, self.bloom_down, self.bloom_up,
        ]
    }
}

fn write_slot(gpu: &Gpu, set: vk::DescriptorSet, binding: u32, slot: u32, view: vk::ImageView, layout: Layout) {
    let info = [vk::DescriptorImageInfo { sampler: vk::Sampler::null(), image_view: view, image_layout: layout }];
    let kind = if binding == 2 { vk::DescriptorType::STORAGE_IMAGE } else { vk::DescriptorType::SAMPLED_IMAGE };
    let write = vk::WriteDescriptorSet::default().dst_set(set).dst_binding(binding).dst_array_element(slot).descriptor_type(kind).image_info(&info);
    unsafe { gpu.device.update_descriptor_sets(&[write], &[]) };
}

fn target(width: u32, height: u32, format: Format, usage: Usage, samples: vk::SampleCountFlags) -> ImageInfo {
    ImageInfo { width, height, format, usage, samples, levels: 1, cube: false }
}

impl Renderer {
    pub fn new(gpu: Gpu, vsync: bool, custom: &[&[u8]]) -> Result<Renderer> {
        unsafe {
            let mut fixed = Arena::default();
            let one = vk::SampleCountFlags::TYPE_1;

            let sampler = |filter, address, anisotropy: f32, compare: bool| {
                let info = vk::SamplerCreateInfo::default()
                    .mag_filter(filter)
                    .min_filter(filter)
                    .mipmap_mode(vk::SamplerMipmapMode::LINEAR)
                    .address_mode_u(address)
                    .address_mode_v(address)
                    .address_mode_w(address)
                    .anisotropy_enable(anisotropy > 1.0)
                    .max_anisotropy(anisotropy)
                    .compare_enable(compare)
                    .compare_op(vk::CompareOp::LESS_OR_EQUAL)
                    .max_lod(vk::LOD_CLAMP_NONE);
                gpu.device.create_sampler(&info, None).map_err(vk_error)
            };
            let (clamp, repeat) = (vk::SamplerAddressMode::CLAMP_TO_EDGE, vk::SamplerAddressMode::REPEAT);
            let samplers = [
                sampler(vk::Filter::LINEAR, clamp, 1.0, false)?,
                sampler(vk::Filter::LINEAR, repeat, 8.0, false)?,
                sampler(vk::Filter::LINEAR, clamp, 1.0, true)?,
                sampler(vk::Filter::NEAREST, clamp, 1.0, false)?,
            ];

            let kinds = [
                (vk::DescriptorType::SAMPLED_IMAGE, 32),
                (vk::DescriptorType::SAMPLED_IMAGE, 2),
                (vk::DescriptorType::STORAGE_IMAGE, 32),
                (vk::DescriptorType::SAMPLER, 1),
                (vk::DescriptorType::SAMPLER, 1),
                (vk::DescriptorType::SAMPLER, 1),
                (vk::DescriptorType::SAMPLER, 1),
            ];
            let bindings: Vec<_> = kinds.iter().enumerate().map(|(i, (kind, count))| {
                vk::DescriptorSetLayoutBinding::default()
                    .binding(i as u32)
                    .descriptor_type(*kind)
                    .descriptor_count(*count)
                    .stage_flags(vk::ShaderStageFlags::ALL)
            }).collect();
            let partial = [vk::DescriptorBindingFlags::PARTIALLY_BOUND; 7];
            let mut flags = vk::DescriptorSetLayoutBindingFlagsCreateInfo::default().binding_flags(&partial);
            let info = vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings).push_next(&mut flags);
            let set_layout = gpu.device.create_descriptor_set_layout(&info, None).map_err(vk_error)?;
            let sizes = kinds.map(|(ty, descriptor_count)| vk::DescriptorPoolSize { ty, descriptor_count });
            let info = vk::DescriptorPoolCreateInfo::default().max_sets(1).pool_sizes(&sizes);
            let set_pool = gpu.device.create_descriptor_pool(&info, None).map_err(vk_error)?;
            let layouts = [set_layout];
            let info = vk::DescriptorSetAllocateInfo::default().descriptor_pool(set_pool).set_layouts(&layouts);
            let set = gpu.device.allocate_descriptor_sets(&info).map_err(vk_error)?[0];
            for (i, s) in samplers.iter().enumerate() {
                let info = [vk::DescriptorImageInfo { sampler: *s, ..Default::default() }];
                let write = vk::WriteDescriptorSet::default()
                    .dst_set(set)
                    .dst_binding(3 + i as u32)
                    .descriptor_type(vk::DescriptorType::SAMPLER)
                    .image_info(&info);
                gpu.device.update_descriptor_sets(&[write], &[]);
            }

            let mut frames = Vec::new();
            for _ in 0..FRAMES {
                let pool = gpu.device.create_command_pool(&vk::CommandPoolCreateInfo::default().queue_family_index(gpu.family), None).map_err(vk_error)?;
                let info = vk::CommandBufferAllocateInfo::default().command_pool(pool).command_buffer_count(1);
                let signaled = vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED);
                let queries = vk::QueryPoolCreateInfo::default().query_type(vk::QueryType::TIMESTAMP).query_count(PASSES.len() as u32 + 1);
                let storage = vk::BufferUsageFlags::STORAGE_BUFFER;
                frames.push(Frame {
                    pool,
                    cmd: gpu.device.allocate_command_buffers(&info).map_err(vk_error)?[0],
                    fence: gpu.device.create_fence(&signaled, None).map_err(vk_error)?,
                    acquired: gpu.device.create_semaphore(&Default::default(), None).map_err(vk_error)?,
                    queries: gpu.device.create_query_pool(&queries, None).map_err(vk_error)?,
                    timed: false,
                    globals: gpu.buffer(&mut fixed, size_of::<Globals>() as u64, storage, true)?,
                    units: gpu.buffer(&mut fixed, (MAX_UNITS * size_of::<sim::UnitView>()) as u64, storage, true)?,
                    counts: gpu.buffer(&mut fixed, (BUCKETS * 20) as u64, vk::BufferUsageFlags::TRANSFER_DST, true)?,
                    version: u64::MAX,
                    pieces: gpu.buffer(&mut fixed, ((FIXTURES + MAX_PIECES) * size_of::<Instance>()) as u64, storage, true)?,
                    pieces_version: 0,
                    sparks: gpu.buffer(&mut fixed, (MAX_SPARKS * size_of::<Spark>()) as u64, storage, true)?,
                    ui: gpu.buffer(&mut fixed, (MAX_POINTS * size_of::<Point>()) as u64, storage, true)?,
                    upload: gpu.buffer(&mut fixed, (ATLAS * ATLAS * 4) as u64, vk::BufferUsageFlags::TRANSFER_SRC, true)?,
                    glyphs: gpu.buffer(&mut fixed, (MAX_GLYPHS * 16) as u64, storage, true)?,
                });
            }

            let sampled = Usage::SAMPLED | Usage::TRANSFER_DST;
            let atlas = gpu.image(&mut fixed, &target(ATLAS, ATLAS, Format::R8G8B8A8_UNORM, sampled, one))?;
            let shadow = gpu.image(&mut fixed, &target(SHADOW_SIZE, SHADOW_SIZE, SHADOW_FORMAT, Usage::DEPTH_STENCIL_ATTACHMENT | Usage::SAMPLED, one))?;
            let wood_usage = sampled | Usage::STORAGE | Usage::TRANSFER_SRC;
            let wood_info = ImageInfo { levels: WOOD_LEVELS, ..target(WOOD_SIZE, WOOD_SIZE, Format::R8G8B8A8_UNORM, wood_usage, one) };
            let wood = [gpu.image(&mut fixed, &wood_info)?, gpu.image(&mut fixed, &wood_info)?];
            let light_format = Format::E5B9G9R9_UFLOAT_PACK32;
            let lit = gpu.image(&mut fixed, &ImageInfo { levels: 7, cube: true, ..target(128, 128, light_format, sampled, one) })?;
            let room = gpu.image(&mut fixed, &ImageInfo { cube: true, ..target(256, 256, light_format, sampled, one) })?;

            let pipelines = Pipelines::new(&gpu, set_layout, screen_format(&gpu)?.format)?;
            let ready = Layout::SHADER_READ_ONLY_OPTIMAL;
            write_slot(&gpu, set, 0, 14, atlas.view, ready);
            write_slot(&gpu, set, 0, slot::SHADOW, shadow.view, ready);
            write_slot(&gpu, set, 1, 0, lit.view, ready);
            write_slot(&gpu, set, 1, 1, room.view, ready);
            for (i, image) in wood.iter().enumerate() {
                let level = gpu.view(&mut fixed, image, wood_info.format, false, 0, 1)?;
                write_slot(&gpu, set, 0, slot::WOOD_COLOR + i as u32, image.view, ready);
                write_slot(&gpu, set, 2, slot::WOOD_COLOR + i as u32, level, Layout::GENERAL);
            }

            let mut data: Vec<u8> = Vec::new();
            let mut meshes = Vec::new();
            for file in MESHES.into_iter().chain(custom.iter().copied()) {
                let mesh = kit::mesh::read(file);
                let mut lods = Vec::new();
                for lod in &mesh.lods {
                    let vertices = data.len() as u64;
                    data.extend(lod.vertices);
                    let index_offset = data.len() as u64;
                    data.extend(lod.indices);
                    data.resize(data.len().next_multiple_of(4), 0);
                    lods.push(Lod { vertices, index_offset, index_count: lod.index_count });
                }
                meshes.push(Mesh { center: mesh.center, extent: mesh.extent, lods });
            }
            data.resize(data.len().next_multiple_of(16), 0);
            let poses_at = data.len() as u64;
            data.extend(include_bytes!("../assets/poses.bin"));
            let geometry_size = data.len() as u64;
            let light: &[u8] = include_bytes!("../assets/room.bin");
            let mut irradiance = [[0f32; 4]; 9];
            for (i, v) in irradiance.iter_mut().flatten().enumerate() {
                *v = f32::from_le_bytes(light[i * 4..i * 4 + 4].try_into().unwrap());
            }
            data.extend(&light[144..]);
            use vk::BufferUsageFlags as B;
            let geometry = gpu.buffer(&mut fixed, geometry_size, B::STORAGE_BUFFER | B::INDEX_BUFFER | B::TRANSFER_DST, false)?;
            for lod in meshes.iter_mut().flat_map(|m| &mut m.lods) {
                lod.vertices += geometry.address;
            }
            let bones = gpu.buffer(&mut fixed, (MAX_UNITS * BONES * 32) as u64, B::STORAGE_BUFFER, false)?;
            let instances = gpu.buffer(&mut fixed, ((MAX_PROPS + MAX_UNITS + FIXTURES + MAX_PIECES) * size_of::<Instance>()) as u64, B::STORAGE_BUFFER | B::TRANSFER_DST, false)?;
            let draws_use = B::STORAGE_BUFFER | B::INDIRECT_BUFFER | B::TRANSFER_DST | B::TRANSFER_SRC;
            let draws = gpu.buffer(&mut fixed, LISTS + (BUCKETS * MAX_UNITS * 4) as u64, draws_use, false)?;
            let template = (0..BUCKETS).map(|b| {
                let mesh = &meshes[FIRST_FIGURE + b / LEVELS % FIGURES];
                let lod = &mesh.lods[b % LEVELS];
                vk::DrawIndexedIndirectCommand { index_count: lod.index_count, first_index: (lod.index_offset / 2) as u32, ..Default::default() }
            }).collect();
            let mut staging_arena = Arena::default();
            let staging = gpu.buffer(&mut staging_arena, data.len() as u64, B::TRANSFER_SRC, true)?;
            std::ptr::copy_nonoverlapping(data.as_ptr(), staging.mapped, data.len());

            let cmd = frames[0].cmd;
            let begin = vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
            gpu.device.begin_command_buffer(cmd, &begin).map_err(vk_error)?;
            gpu.device.cmd_copy_buffer(cmd, staging.raw, geometry.raw, &[vk::BufferCopy { src_offset: 0, dst_offset: 0, size: geometry_size }]);
            let to_copy = Layout::TRANSFER_DST_OPTIMAL;
            gpu.barrier(cmd, &[(lit, Layout::UNDEFINED, to_copy), (room, Layout::UNDEFINED, to_copy)]);
            let mut offset = geometry_size;
            for (image, size, level) in (0..7).map(|l| (lit, 128u32 >> l, l)).chain([(room, 256, 0)]) {
                let region = vk::BufferImageCopy {
                    buffer_offset: offset,
                    image_subresource: layers(level, 6),
                    image_extent: vk::Extent3D { width: size, height: size, depth: 1 },
                    ..Default::default()
                };
                gpu.device.cmd_copy_buffer_to_image(cmd, staging.raw, image.raw, to_copy, &[region]);
                offset += size as u64 * size as u64 * 24;
            }
            gpu.barrier(cmd, &[(lit, to_copy, ready), (room, to_copy, ready)]);

            gpu.barrier(cmd, &[(wood[0], Layout::UNDEFINED, Layout::GENERAL), (wood[1], Layout::UNDEFINED, Layout::GENERAL)]);
            gpu.device.cmd_bind_descriptor_sets(cmd, vk::PipelineBindPoint::COMPUTE, pipelines.layout, 0, &[set], &[]);
            gpu.device.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::COMPUTE, pipelines.wood);
            let push = Push { target: slot::WOOD_COLOR, size: [WOOD_SIZE as f32; 2], ..Default::default() };
            gpu.device.cmd_push_constants(cmd, pipelines.layout, vk::ShaderStageFlags::ALL, 0, bytes(&push));
            gpu.device.cmd_dispatch(cmd, WOOD_SIZE / 8, WOOD_SIZE / 8, 1);
            for image in wood {
                shrink(&gpu, cmd, &image, WOOD_SIZE, WOOD_LEVELS);
            }
            gpu.device.end_command_buffer(cmd).map_err(vk_error)?;
            let buffers = [cmd];
            gpu.device.queue_submit(gpu.queue, &[vk::SubmitInfo::default().command_buffers(&buffers)], vk::Fence::null()).map_err(vk_error)?;
            gpu.device.queue_wait_idle(gpu.queue).map_err(vk_error)?;
            staging_arena.free(&gpu);

            Ok(Renderer {
                frames,
                frame: 0,
                fixed,
                sized: Arena::default(),
                meshes,
                bones,
                poses: geometry.address + poses_at,
                geometry,
                workshop: Arena::default(), models: None, overhead:false,
                irradiance,
                shadow,
                atlas,
                atlas_revision: 0,
                samplers,
                set_layout,
                set_pool,
                set,
                pipelines,
                targets: None,
                swapchain: None,
                vsync,
                blur: true,
                stale: true,
                instances,
                draws,
                template,
                stats: Stats { passes: [0.0; 7], gpu: 0.0, triangles: 0, units: 0, video_memory: 0 },
                gpu,
            })
        }
    }

    pub fn reset_atlas(&mut self) {
        self.atlas_revision = 0;
    }

    // Vertex and index counts stay constant during a transform.
    pub fn patch_models(&mut self, first: usize, files: &[Vec<u8>]) -> Result<()> {
        let Some(buffer) = self.models else { return Ok(()) };
        unsafe {
            self.gpu.device.device_wait_idle().map_err(vk_error)?;
        }
        for (model, file) in self.meshes[MESHES.len() + first..].iter_mut().zip(files) {
            let src = kit::mesh::read(file);
            let data = &src.lods[0];
            let dest = &model.lods[0];
            let offset = dest.vertices - buffer.address;
            if data.vertices.len() as u64 != dest.index_offset - offset || data.index_count != dest.index_count {
                return Err("Workshop mesh topology changed during transform".into());
            }
            unsafe {
                std::ptr::copy_nonoverlapping(data.vertices.as_ptr(), buffer.mapped.add(offset as usize), data.vertices.len());
                std::ptr::copy_nonoverlapping(
                    data.indices.as_ptr(),
                    buffer.mapped.add(dest.index_offset as usize),
                    data.indices.len(),
                );
            }
            model.center = src.center;
            model.extent = src.extent;
        }
        Ok(())
    }

    // Workshop geometry has an independent lifetime. Never invalidate the embedded LOD tables.
    pub fn replace_models(&mut self, chunks: &[impl AsRef<[u8]>]) -> Result<()> {
        use vk::BufferUsageFlags as B;
        if chunks.len() > MAX_PROPS {
            return Err("More than 256 mesh chunks".into());
        }
        let mut bytes = Vec::new();
        let mut models = Vec::new();
        for file in chunks {
            let mesh = kit::mesh::read(file.as_ref());
            let l = &mesh.lods[0];
            let vertices = bytes.len() as u64;
            bytes.extend_from_slice(l.vertices);
            let index_offset = bytes.len() as u64;
            bytes.extend_from_slice(l.indices);
            bytes.resize(bytes.len().next_multiple_of(4), 0);
            models.push(Mesh {
                center: mesh.center,
                extent: mesh.extent,
                lods: vec![Lod { vertices, index_offset, index_count: l.index_count }],
            });
        }
        let mut arena = Arena::default();
        let gpu = &self.gpu;
        unsafe {
            gpu.device.device_wait_idle().map_err(vk_error)?;
        }
        self.models = if bytes.is_empty() {
            None
        } else {
            let buf = match gpu.buffer(&mut arena, bytes.len() as u64, B::STORAGE_BUFFER | B::INDEX_BUFFER, true) {
                Ok(b) => b,
                Err(e) => {
                    arena.free(gpu);
                    return Err(e);
                }
            };
            unsafe {
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), buf.mapped, bytes.len());
            }
            for m in &mut models {
                m.lods[0].vertices += buf.address;
            }
            Some(buf)
        };
        self.workshop.free(gpu);
        self.workshop = arena;
        self.meshes.truncate(MESHES.len());
        self.meshes.extend(models);
        Ok(())
    }

    pub fn name(&self) -> &str {
        &self.gpu.name
    }

    pub fn vsync(&self) -> bool {
        self.vsync
    }

    pub fn set_vsync(&mut self, on: bool) {
        self.vsync = on;
        self.stale = true;
    }

    fn resize(&mut self, width: u32, height: u32) -> Result<()> {
        unsafe {
            let gpu = &self.gpu;
            gpu.device.device_wait_idle().map_err(vk_error)?;
            let caps = gpu.surfaces.get_physical_device_surface_capabilities(gpu.physical, gpu.surface).map_err(vk_error)?;
            let modes = gpu.surfaces.get_physical_device_surface_present_modes(gpu.physical, gpu.surface).map_err(vk_error)?;
            let fast = [vk::PresentModeKHR::IMMEDIATE, vk::PresentModeKHR::MAILBOX].into_iter().find(|m| modes.contains(m));
            let mode = if self.vsync { vk::PresentModeKHR::FIFO } else { fast.unwrap_or(vk::PresentModeKHR::FIFO) };
            let extent = if caps.current_extent.width != u32::MAX { caps.current_extent } else {
                vk::Extent2D {
                    width: width.clamp(caps.min_image_extent.width, caps.max_image_extent.width),
                    height: height.clamp(caps.min_image_extent.height, caps.max_image_extent.height),
                }
            };
            if extent.width == 0 || extent.height == 0 {
                return Ok(());
            }
            let most = if caps.max_image_count == 0 { u32::MAX } else { caps.max_image_count };
            let format = screen_format(gpu)?;
            let old = self.swapchain.take();
            let info = vk::SwapchainCreateInfoKHR::default()
                .surface(gpu.surface)
                .min_image_count((caps.min_image_count + 1).max(3).min(most))
                .image_format(format.format)
                .image_color_space(format.color_space)
                .image_extent(extent)
                .image_array_layers(1)
                .image_usage(Usage::COLOR_ATTACHMENT | (caps.supported_usage_flags & Usage::TRANSFER_SRC))
                .pre_transform(caps.current_transform)
                .composite_alpha(vk::CompositeAlphaFlagsKHR::OPAQUE)
                .present_mode(mode)
                .clipped(true)
                .old_swapchain(old.as_ref().map_or(vk::SwapchainKHR::null(), |s| s.raw));
            let raw = gpu.swapchains.create_swapchain(&info, None).map_err(vk_error)?;
            if let Some(old) = old {
                drop_swapchain(gpu, &old);
            }
            self.sized.free(gpu);
            let mut images = Vec::new();
            let mut done = Vec::new();
            for image in gpu.swapchains.get_swapchain_images(raw).map_err(vk_error)? {
                let mut image = Image { raw: image, view: vk::ImageView::null(), aspect: vk::ImageAspectFlags::COLOR };
                image.view = gpu.view(&mut self.sized, &image, format.format, false, 0, 1)?;
                images.push(image);
                done.push(gpu.device.create_semaphore(&Default::default(), None).map_err(vk_error)?);
            }
            self.swapchain = Some(Swapchain { raw, images, done });

            let (w, h) = (extent.width, extent.height);
            let (hw, hh) = (half(w), half(h));
            let one = vk::SampleCountFlags::TYPE_1;
            let arena = &mut self.sized;
            let (storage, sampled) = (Usage::STORAGE | Usage::SAMPLED, Usage::SAMPLED);
            let transient = Usage::TRANSIENT_ATTACHMENT;
            let wide = Format::R16G16B16A16_SFLOAT;
            let bloom_info = ImageInfo { levels: slot::BLOOM_LEVELS, ..target(half(hw).max(16), half(hh).max(16), wide, storage, one) };
            let targets = Targets {
                width: w,
                height: h,
                color_ms: gpu.image(arena, &target(w, h, HDR_FORMAT, Usage::COLOR_ATTACHMENT | transient, SAMPLES))?,
                depth_ms: gpu.image(arena, &target(w, h, DEPTH_FORMAT, Usage::DEPTH_STENCIL_ATTACHMENT, SAMPLES))?,
                depth: gpu.image(arena, &target(w, h, DEPTH_FORMAT, Usage::DEPTH_STENCIL_ATTACHMENT | sampled, one))?,
                color: gpu.image(arena, &target(w, h, HDR_FORMAT, Usage::COLOR_ATTACHMENT | sampled, one))?,
                ao_raw: gpu.image(arena, &target(hw, hh, Format::R16G16_SFLOAT, storage, one))?,
                ao: gpu.image(arena, &target(hw, hh, Format::R16G16_SFLOAT, storage, one))?,
                lens_sharp: gpu.image(arena, &target(hw, hh, wide, storage, one))?,
                lens: gpu.image(arena, &target(hw, hh, wide, storage, one))?,
                bloom: gpu.image(arena, &bloom_info)?,
            };
            let ready = Layout::SHADER_READ_ONLY_OPTIMAL;
            for (slot, image) in [(slot::DEPTH, targets.depth), (slot::HDR, targets.color)] {
                write_slot(gpu, self.set, 0, slot, image.view, ready);
            }
            let both = [(slot::AO_RAW, targets.ao_raw), (slot::AO, targets.ao), (slot::LENS_SHARP, targets.lens_sharp), (slot::LENS, targets.lens)];
            for (slot, image) in both {
                write_slot(gpu, self.set, 0, slot, image.view, ready);
                write_slot(gpu, self.set, 2, slot, image.view, Layout::GENERAL);
            }
            for level in 0..slot::BLOOM_LEVELS {
                let view = gpu.view(arena, &targets.bloom, wide, false, level, 1)?;
                write_slot(gpu, self.set, 0, slot::BLOOM + level, view, Layout::GENERAL);
                write_slot(gpu, self.set, 2, slot::BLOOM + level, view, Layout::GENERAL);
            }
            self.targets = Some(targets);
            self.stale = false;
            self.stats.video_memory = self.fixed.total() + self.sized.total();
            Ok(())
        }
    }

    pub fn draw(&mut self, size: (u32, u32), scene: &Scene, battle: &Battle, effects: &Effects, camera: &Camera, marker: ([f32; 2], f32, bool), text: &Text, ui: &Ui, time: f32, capture: Option<&str>) -> Result<bool> {
        if self.stale || self.targets.as_ref().is_none_or(|t| (t.width, t.height) != size) {
            self.resize(size.0, size.1)?;
        }
        let (Some(t), Some(chain)) = (&self.targets, &self.swapchain) else { return Ok(false) };
        let gpu = &self.gpu;
        let d = &gpu.device;
        let frame = &mut self.frames[self.frame];
        unsafe {
            d.wait_for_fences(&[frame.fence], true, u64::MAX).map_err(vk_error)?;
            if frame.timed {
                let mut ticks = [0u64; PASSES.len() + 1];
                if d.get_query_pool_results(frame.queries, 0, &mut ticks, vk::QueryResultFlags::TYPE_64).is_ok() {
                    let ms = |a: u64, b: u64| b.saturating_sub(a) as f32 * gpu.tick * 1e-6;
                    for (i, p) in self.stats.passes.iter_mut().enumerate() {
                        *p += (ms(ticks[i], ticks[i + 1]) - *p) * 0.08;
                    }
                    self.stats.gpu += (ms(ticks[0], ticks[PASSES.len()]) - self.stats.gpu) * 0.08;
                }
            }
            let index = match gpu.swapchains.acquire_next_image(chain.raw, u64::MAX, frame.acquired, vk::Fence::null()) {
                Ok((i, _)) => i as usize,
                Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => {
                    self.stale = true;
                    return Ok(false);
                }
                Err(e) => return Err(vk_error(e)),
            };
            d.reset_fences(&[frame.fence]).map_err(vk_error)?;

            let (w, h) = (t.width as f32, t.height as f32);
            let aspect = w / h;
            let (eye, forward) = (camera.eye(), camera.forward());
            let right = forward.cross(Vec3::UP).normalize();
            let up = right.cross(forward);
            let tan = (FOV * 0.5).tan();
            let sun = scene.map_sun.unwrap_or_else(|| vec3(-0.85, 0.42, -0.31).normalize());
            let reach = (camera.now.distance * 0.75 * aspect.max(1.0)).clamp(12.0, 175.0 * camera.map_size.scale() as f32);
            let texel = reach * 2.0 / SHADOW_SIZE as f32;
            // Directly overhead lights need a different reference for the shadow camera.
            let reference = if sun.y > 0.9999 { vec3(0., 0., 1.) } else { Vec3::UP };
            let sun_right = (-sun).cross(reference).normalize();
            let sun_up = sun_right.cross(-sun);
            let center = vec3(camera.now.focus.x, 0.0, camera.now.focus.z);
            let snap = |v: f32| (v / texel).round() * texel;
            let center = sun_right * snap(center.dot(sun_right)) + sun_up * snap(center.dot(sun_up)) + sun * center.dot(sun);
            let range = 520.0 * camera.map_size.scale() as f32;
            let globals = Globals {
                bones: self.bones.address,
                poses: self.poses,
                view_projection: if self.overhead {
                    let mut m=Mat4::ortho(camera.now.distance*tan, 20000.0);
                    m.c[0][0]/=aspect;
                    // The color pass uses reverse-Z, unlike the shadow pass.
                    m.c[2][2]*=-1.;
                    m.c[3][2]=1.;
                    m*Mat4::view(camera.now.focus+Vec3::UP*10000.,-Vec3::UP,vec3(0.,0.,-1.))
                } else {Mat4::perspective(FOV, aspect, NEAR) * Mat4::view(eye, forward, Vec3::UP)},
                sun_projection: Mat4::ortho(reach, range) * Mat4::view(center + sun * (range * 0.5), -sun, reference),
                eye,
                near: NEAR,
                right: right * (tan * aspect),
                time: time % 60.0,
                up: up * tan,
                focus: (camera.now.focus - eye).dot(forward).max(1.0),
                forward,
                aperture: if self.blur { 1.5 - 0.95 * kit::math::smoothstep(15.0, 70.0, camera.now.distance) } else { 0.0 },
                sun_direction: sun,
                sun_texel: texel,
                sun_color: vec3(9.6, 7.3, 4.9),
                sun_range: range,
                resolution: [w, h],
                half_resolution: [half(t.width) as f32, half(t.height) as f32],
                irradiance: self.irradiance,
                tick_blend: battle.blend(),
                unit_count: battle.units.len().min(MAX_UNITS) as u32,
                prop_count: scene.props.len() as u32,
                side_slope: tan * aspect,
                up_slope: tan,
                shadow_reach: reach,
                marker: marker.0,
                marker_age: marker.1,
                marker_kind: marker.2 as u32 as f32,
                chosen: [effects.chosen[0], effects.chosen[1]],
                chosen_radius: effects.chosen[2],
                map_sun: if scene.map_sun.is_some() { 1.0 } else { 0.0 },
            };
            (frame.globals.mapped as *mut Globals).write(globals);
            if frame.version != battle.version {
                let count = battle.units.len().min(MAX_UNITS);
                let units = std::slice::from_raw_parts_mut(frame.units.mapped as *mut sim::UnitView, count);
                units.copy_from_slice(&battle.units[..count]);
                // During unloading the individual cargo fixtures replace the baked load.
                // Keep the simulation and HUD loaded until the actual credit tick.
                for unit in battle.board.deliveries.iter().map(|d| d.unit).chain(battle.board.salvage.iter().map(|s| s.unit)) {
                    if let Some(truck) = units.get_mut(unit as usize)
                        && truck.figure == crate::scene::TRUCK as u8 + 1 {
                        truck.figure = crate::scene::TRUCK as u8;
                    }
                }
                frame.version = battle.version;
            }
            if frame.pieces_version != effects.version {
                std::ptr::copy_nonoverlapping(effects.pieces.as_ptr(), (frame.pieces.mapped as *mut Instance).add(FIXTURES), effects.pieces.len().min(MAX_PIECES));
                frame.pieces_version = effects.version;
            }
            // Place active fixtures directly before the cached debris in the same buffer.
            let fixture_slots = effects.fixtures.len().min(FIXTURES);
            let first_fixture = FIXTURES - fixture_slots;
            let fixtures = (frame.pieces.mapped as *mut Instance).add(first_fixture);
            std::ptr::copy_nonoverlapping(effects.fixtures.as_ptr(), fixtures, fixture_slots);
            std::ptr::copy_nonoverlapping(effects.sparks.as_ptr(), frame.sparks.mapped as *mut Spark, effects.sparks.len().min(MAX_SPARKS));
            if frame.timed {
                let counts = std::slice::from_raw_parts(frame.counts.mapped as *const vk::DrawIndexedIndirectCommand, BUCKETS);
                let seen = &counts[..BUCKETS / 2];
                self.stats.units = seen[..SOLDIERS * LEVELS].iter()
                    .chain(&seen[crate::scene::SPECIALIST * LEVELS..(crate::scene::SPECIALIST + sim::Kind::SPECIALISTS.len()) * LEVELS])
                    .map(|c| c.instance_count as usize).sum();
                self.stats.triangles = seen.iter().map(|c| c.instance_count as u64 * c.index_count as u64 / 3).sum();
            }
            std::ptr::copy_nonoverlapping(text.glyphs.as_ptr() as *const u8, frame.glyphs.mapped, text.glyphs.len() * 16);
            let cmd = frame.cmd;
            d.reset_command_pool(frame.pool, vk::CommandPoolResetFlags::empty()).map_err(vk_error)?;
            d.begin_command_buffer(cmd, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT)).map_err(vk_error)?;
            let (points, revision) = ui.upload(frame.ui.mapped, frame.upload.mapped, self.atlas_revision)?;
            if revision != self.atlas_revision {
                let ready = Layout::SHADER_READ_ONLY_OPTIMAL;
                let old = if self.atlas_revision == 0 { Layout::UNDEFINED } else { ready };
                let dst = Layout::TRANSFER_DST_OPTIMAL;
                gpu.barrier(cmd, &[(self.atlas, old, dst)]);
                let region = vk::BufferImageCopy {
                    image_subresource: layers(0, 1),
                    image_extent: vk::Extent3D { width: ATLAS, height: ATLAS, depth: 1 },
                    ..Default::default()
                };
                d.cmd_copy_buffer_to_image(cmd, frame.upload.raw, self.atlas.raw, dst, &[region]);
                gpu.barrier(cmd, &[(self.atlas, dst, ready)]);
                self.atlas_revision = revision;
            }
            d.cmd_reset_query_pool(cmd, frame.queries, 0, PASSES.len() as u32 + 1);
            for point in [vk::PipelineBindPoint::GRAPHICS, vk::PipelineBindPoint::COMPUTE] {
                d.cmd_bind_descriptor_sets(cmd, point, self.pipelines.layout, 0, &[self.set], &[]);
            }
            d.cmd_bind_index_buffer(cmd, self.geometry.raw, 0, vk::IndexType::UINT16);
            let stamp = |i: u32| d.cmd_write_timestamp2(cmd, vk::PipelineStageFlags2::ALL_COMMANDS, frame.queries, i);
            let base = Push { globals: frame.globals.address, instances: self.instances.address, ..Default::default() };
            let send = |p: &Push| d.cmd_push_constants(cmd, self.pipelines.layout, vk::ShaderStageFlags::ALL, 0, bytes(p));
            let bind = |p: vk::Pipeline| d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, p);
            let props = |skip: usize| {
                // Benchmarks draw the embedded tabletop even when a custom map is loaded.
                let external = self.models.filter(|_| scene.props.first().is_some_and(|(model, _)| *model >= MESHES.len()));
                if let Some(b) = external { d.cmd_bind_index_buffer(cmd, b.raw, 0, vk::IndexType::UINT16); }
                for (i, (model, _)) in scene.props.iter().enumerate().skip(skip) {
                    let mesh = &self.meshes[*model];
                    let lod = &mesh.lods[0];
                    send(&Push { vertices: lod.vertices, center: mesh.center, extent: mesh.extent, ..base });
                    d.cmd_draw_indexed(cmd, lod.index_count, 1, (lod.index_offset / 2) as u32, 0, i as u32);
                }
                if external.is_some() { d.cmd_bind_index_buffer(cmd, self.geometry.raw, 0, vk::IndexType::UINT16); }
            };
            let units = |shadow: bool| {
                let start = if shadow { BUCKETS / 2 } else { 0 };
                for b in start..start + BUCKETS / 2 {
                    let mesh = &self.meshes[FIRST_FIGURE + b / LEVELS % FIGURES];
                    let list = self.draws.address + LISTS + (b * MAX_UNITS * 4) as u64;
                    // Direct draws use source 0. Indirect draws carry the one-based LOD
                    // so shading follows the exact mesh selected by the cull pass.
                    let level = b % LEVELS;
                    send(&Push { vertices: mesh.lods[level].vertices, center: mesh.center, extent: mesh.extent, source: level as u32 + 1, list, ..base });
                    d.cmd_draw_indexed_indirect(cmd, self.draws.raw, (b * 20) as u64, 1, 20);
                }
            };
            let memory = |src: (vk::PipelineStageFlags2, vk::AccessFlags2), dst: (vk::PipelineStageFlags2, vk::AccessFlags2)| {
                let barrier = [vk::MemoryBarrier2::default().src_stage_mask(src.0).src_access_mask(src.1).dst_stage_mask(dst.0).dst_access_mask(dst.1)];
                d.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().memory_barriers(&barrier));
            };
            let area = |w: u32, h: u32| {
                d.cmd_set_viewport(cmd, 0, &[vk::Viewport { x: 0.0, y: 0.0, width: w as f32, height: h as f32, min_depth: 0.0, max_depth: 1.0 }]);
                d.cmd_set_scissor(cmd, 0, &[vk::Rect2D { offset: Default::default(), extent: vk::Extent2D { width: w, height: h } }]);
            };
            let dispatch = |p: vk::Pipeline, source: u32, target: u32, w: u32, h: u32| {
                d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::COMPUTE, p);
                send(&Push { source, target, size: [w as f32, h as f32], ..base });
                d.cmd_dispatch(cmd, w.div_ceil(8), h.div_ceil(8), 1);
            };
            let (none, ready, general) = (Layout::UNDEFINED, Layout::SHADER_READ_ONLY_OPTIMAL, Layout::GENERAL);
            let (color_out, depth_out) = (Layout::COLOR_ATTACHMENT_OPTIMAL, Layout::DEPTH_ATTACHMENT_OPTIMAL);

            stamp(0);
            {
                use vk::{AccessFlags2 as A, PipelineStageFlags2 as S};
                let readers = S::VERTEX_SHADER | S::FRAGMENT_SHADER | S::DRAW_INDIRECT | S::ALL_TRANSFER | S::COMPUTE_SHADER;
                memory((readers, A::SHADER_WRITE), (S::ALL_TRANSFER, A::TRANSFER_WRITE));
                let mut fixed_props = [std::mem::zeroed::<Instance>(); MAX_PROPS];
                let count = scene.props.len().min(MAX_PROPS);
                for (slot, (_, p)) in fixed_props.iter_mut().zip(&scene.props) {
                    *slot = *p;
                }
                if count>0 {d.cmd_update_buffer(cmd, self.instances.raw, 0, std::slice::from_raw_parts(fixed_props.as_ptr() as *const u8, count * size_of::<Instance>()));}
                d.cmd_update_buffer(cmd, self.draws.raw, 0, std::slice::from_raw_parts(self.template.as_ptr() as *const u8, BUCKETS * 20));
                memory((S::ALL_TRANSFER, A::TRANSFER_WRITE), (S::COMPUTE_SHADER, A::SHADER_READ | A::SHADER_WRITE));
                d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::COMPUTE, self.pipelines.cull);
                send(&Push { vertices: frame.units.address, list: self.draws.address, ..base });
                d.cmd_dispatch(cmd, (battle.units.len() as u32).div_ceil(64), 1, 1);
                let pieces = (fixture_slots + effects.pieces.len().min(MAX_PIECES)) as u32;
                if pieces != 0 {
                    let vertices = frame.pieces.address + (first_fixture * size_of::<Instance>()) as u64;
                    send(&Push { vertices, list: self.draws.address, source: 1, target: pieces, ..base });
                    d.cmd_dispatch(cmd, pieces.div_ceil(64), 1, 1);
                }
                let uses = S::VERTEX_SHADER | S::FRAGMENT_SHADER | S::DRAW_INDIRECT | S::ALL_TRANSFER;
                memory((S::COMPUTE_SHADER | S::ALL_TRANSFER, A::SHADER_WRITE | A::TRANSFER_WRITE), (uses, A::SHADER_READ | A::INDIRECT_COMMAND_READ | A::TRANSFER_READ));
                let copy = vk::BufferCopy { src_offset: 0, dst_offset: 0, size: (BUCKETS * 20) as u64 };
                d.cmd_copy_buffer(cmd, self.draws.raw, frame.counts.raw, &[copy]);
            }
            stamp(1);
            gpu.barrier(cmd, &[(self.shadow, none, depth_out)]);
            let depth_clear = |v: f32| vk::ClearValue { depth_stencil: vk::ClearDepthStencilValue { depth: v, stencil: 0 } };
            let shadow = attach(self.shadow.view, depth_out, vk::AttachmentLoadOp::CLEAR, vk::AttachmentStoreOp::STORE).clear_value(depth_clear(1.0));
            begin(gpu, cmd, SHADOW_SIZE, SHADOW_SIZE, None, Some(shadow));
            area(SHADOW_SIZE, SHADOW_SIZE);
            bind(self.pipelines.shadow);
            props(usize::from(scene.props.first().is_some_and(|(_, p)| p.kind == 1)));
            units(true);
            d.cmd_end_rendering(cmd);
            gpu.barrier(cmd, &[(self.shadow, depth_out, ready)]);
            stamp(2);

            gpu.barrier(cmd, &[(t.depth_ms, none, depth_out), (t.depth, none, depth_out)]);
            let depth = attach(t.depth_ms.view, depth_out, vk::AttachmentLoadOp::CLEAR, vk::AttachmentStoreOp::STORE)
                .clear_value(depth_clear(0.0))
                .resolve_mode(vk::ResolveModeFlags::SAMPLE_ZERO)
                .resolve_image_view(t.depth.view)
                .resolve_image_layout(depth_out);
            begin(gpu, cmd, t.width, t.height, None, Some(depth));
            area(t.width, t.height);
            bind(self.pipelines.depth);
            props(0);
            units(false);
            d.cmd_end_rendering(cmd);
            gpu.barrier(cmd, &[(t.depth, depth_out, ready), (t.ao_raw, none, general), (t.depth_ms, depth_out, depth_out)]);
            stamp(3);

            let (hw, hh) = (half(t.width), half(t.height));
            dispatch(self.pipelines.ao, 0, slot::AO_RAW, hw, hh);
            gpu.barrier(cmd, &[(t.ao_raw, general, ready), (t.ao, none, general)]);
            dispatch(self.pipelines.ao_blur, 0, slot::AO, hw, hh);
            gpu.barrier(cmd, &[(t.ao, general, ready), (t.color_ms, none, color_out), (t.color, none, color_out)]);
            stamp(4);

            let color = attach(t.color_ms.view, color_out, vk::AttachmentLoadOp::DONT_CARE, vk::AttachmentStoreOp::DONT_CARE)
                .resolve_mode(vk::ResolveModeFlags::AVERAGE)
                .resolve_image_view(t.color.view)
                .resolve_image_layout(color_out);
            let depth = attach(t.depth_ms.view, depth_out, vk::AttachmentLoadOp::LOAD, vk::AttachmentStoreOp::DONT_CARE);
            begin(gpu, cmd, t.width, t.height, Some(color), Some(depth));
            bind(self.pipelines.scene);
            props(0);
            units(false);
            bind(self.pipelines.sky);
            send(&base);
            d.cmd_draw(cmd, 3, 1, 0, 0);
            bind(self.pipelines.ring);
            d.cmd_draw(cmd, 6, globals.unit_count + 2, 0, 0);
            // Draw just the falling brick over the opaque scene, testing depth
            // without writing it. The cull pass has already placed its building.
            if !effects.drops.is_empty() {
                bind(self.pipelines.brick);
                for drop in &effects.drops {
                    let figure = (effects.fixtures[drop.fixture].kind & 255) as usize;
                    let mesh = &self.meshes[FIRST_FIGURE + figure];
                    let lod = &mesh.lods[0];
                    let slot = globals.prop_count + MAX_UNITS as u32 + drop.fixture as u32;
                    send(&Push {
                        vertices: lod.vertices, center: mesh.center, extent: mesh.extent,
                        target: 1, size: [drop.lift, drop.opacity], ..base
                    });
                    d.cmd_draw_indexed(cmd, drop.count, 1, (lod.index_offset / 2) as u32 + drop.first, 0, slot);
                }
            }
            if !effects.sparks.is_empty() {
                bind(self.pipelines.spark);
                send(&Push { instances: frame.sparks.address, ..base });
                d.cmd_draw(cmd, effects.sparks.len().min(MAX_SPARKS) as u32 * 6, 1, 0, 0);
            }
            d.cmd_end_rendering(cmd);
            gpu.barrier(cmd, &[(t.color, color_out, ready), (t.lens_sharp, none, general), (t.bloom, none, general)]);
            stamp(5);

            dispatch(self.pipelines.lens_prepare, 0, slot::LENS_SHARP, hw, hh);
            gpu.barrier(cmd, &[(t.lens_sharp, general, ready), (t.lens, none, general)]);
            if self.blur {
                dispatch(self.pipelines.lens_blur, 0, slot::LENS, hw, hh);
            }
            let level = |l: u32| ((half(hw).max(16) >> l).max(1), (half(hh).max(16) >> l).max(1));
            for l in 0..slot::BLOOM_LEVELS {
                let (w, h) = level(l);
                let source = if l == 0 { slot::LENS_SHARP } else { slot::BLOOM + l - 1 };
                dispatch(self.pipelines.bloom_down, source, slot::BLOOM + l, w, h);
                gpu.barrier(cmd, &[(t.bloom, general, general)]);
            }
            for l in (0..slot::BLOOM_LEVELS - 1).rev() {
                let (w, h) = level(l);
                dispatch(self.pipelines.bloom_up, slot::BLOOM + l + 1, slot::BLOOM + l, w, h);
                gpu.barrier(cmd, &[(t.bloom, general, general)]);
            }
            let screen = chain.images[index];
            gpu.barrier(cmd, &[(t.lens, general, ready), (screen, none, color_out)]);
            stamp(6);

            let output = attach(screen.view, color_out, vk::AttachmentLoadOp::DONT_CARE, vk::AttachmentStoreOp::STORE);
            begin(gpu, cmd, t.width, t.height, Some(output), None);
            bind(self.pipelines.last);
            send(&base);
            d.cmd_draw(cmd, 3, 1, 0, 0);
            if !text.glyphs.is_empty() {
                bind(self.pipelines.text);
                send(&Push { instances: frame.glyphs.address, extent: text.scale, ..base });
                d.cmd_draw(cmd, text.glyphs.len() as u32 * 6, 1, 0, 0);
            }
            if points != 0 {
                bind(self.pipelines.ui);
                send(&Push { instances: frame.ui.address, size: ui.size, ..base });
                d.cmd_draw(cmd, points, 1, 0, 0);
            }
            d.cmd_end_rendering(cmd);

            let mut shot = Arena::default();
            let mut picture = None;
            if capture.is_some() {
                let size = t.width as u64 * t.height as u64 * 4;
                let buffer = gpu.buffer(&mut shot, size, vk::BufferUsageFlags::TRANSFER_DST, true)?;
                let source = Layout::TRANSFER_SRC_OPTIMAL;
                gpu.barrier(cmd, &[(screen, color_out, source)]);
                let region = vk::BufferImageCopy {
                    image_subresource: layers(0, 1),
                    image_extent: vk::Extent3D { width: t.width, height: t.height, depth: 1 },
                    ..Default::default()
                };
                d.cmd_copy_image_to_buffer(cmd, screen.raw, source, buffer.raw, &[region]);
                gpu.barrier(cmd, &[(screen, source, Layout::PRESENT_SRC_KHR)]);
                picture = Some((buffer, size));
            } else {
                gpu.barrier(cmd, &[(screen, color_out, Layout::PRESENT_SRC_KHR)]);
            }
            stamp(7);
            d.end_command_buffer(cmd).map_err(vk_error)?;

            let waits = [vk::SemaphoreSubmitInfo::default().semaphore(frame.acquired).stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)];
            let signals = [vk::SemaphoreSubmitInfo::default().semaphore(chain.done[index]).stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)];
            let commands = [vk::CommandBufferSubmitInfo::default().command_buffer(cmd)];
            let submit = vk::SubmitInfo2::default().wait_semaphore_infos(&waits).signal_semaphore_infos(&signals).command_buffer_infos(&commands);
            d.queue_submit2(gpu.queue, &[submit], frame.fence).map_err(vk_error)?;
            frame.timed = true;
            let (swapchains, indices, semaphores) = ([chain.raw], [index as u32], [chain.done[index]]);
            let present = vk::PresentInfoKHR::default().wait_semaphores(&semaphores).swapchains(&swapchains).image_indices(&indices);
            match gpu.swapchains.queue_present(gpu.queue, &present) {
                Ok(false) => {}
                Ok(true) | Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => self.stale = true,
                Err(e) => return Err(vk_error(e)),
            }
            self.frame = (self.frame + 1) % FRAMES;
            if let (Some((buffer, size)), Some(path)) = (picture, capture) {
                d.device_wait_idle().map_err(vk_error)?;
                let pixels = std::slice::from_raw_parts(buffer.mapped, size as usize).to_vec();
                crate::png::save(path, t.width, t.height, &pixels).map_err(|e| e.to_string())?;
                shot.free(gpu);
            }
            Ok(true)
        }
    }
}

fn layers(level: u32, count: u32) -> vk::ImageSubresourceLayers {
    vk::ImageSubresourceLayers { aspect_mask: vk::ImageAspectFlags::COLOR, mip_level: level, base_array_layer: 0, layer_count: count }
}

fn attach<'a>(view: vk::ImageView, layout: Layout, load: vk::AttachmentLoadOp, store: vk::AttachmentStoreOp) -> vk::RenderingAttachmentInfo<'a> {
    vk::RenderingAttachmentInfo::default().image_view(view).image_layout(layout).load_op(load).store_op(store)
}

fn begin(gpu: &Gpu, cmd: vk::CommandBuffer, w: u32, h: u32, color: Option<vk::RenderingAttachmentInfo>, depth: Option<vk::RenderingAttachmentInfo>) {
    let extent = vk::Extent2D { width: w, height: h };
    let mut info = vk::RenderingInfo::default().render_area(vk::Rect2D { offset: Default::default(), extent }).layer_count(1);
    if let Some(c) = &color {
        info = info.color_attachments(std::slice::from_ref(c));
    }
    if let Some(z) = &depth {
        info = info.depth_attachment(z);
    }
    unsafe { gpu.device.cmd_begin_rendering(cmd, &info) };
}

fn shrink(gpu: &Gpu, cmd: vk::CommandBuffer, image: &Image, size: u32, levels: u32) {
    let (from, to) = (Layout::TRANSFER_SRC_OPTIMAL, Layout::TRANSFER_DST_OPTIMAL);
    let shift = |level: u32, old: Layout, new: Layout| {
        let barrier = [vk::ImageMemoryBarrier2::default()
            .image(image.raw)
            .old_layout(old)
            .new_layout(new)
            .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
            .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
            .dst_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE)
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: level,
                level_count: 1,
                base_array_layer: 0,
                layer_count: 1,
            })];
        unsafe { gpu.device.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().image_memory_barriers(&barrier)) };
    };
    shift(0, Layout::GENERAL, from);
    for level in 1..levels {
        shift(level, Layout::GENERAL, to);
        let corner = |l: u32| vk::Offset3D { x: (size >> l).max(1) as i32, y: (size >> l).max(1) as i32, z: 1 };
        let region = vk::ImageBlit {
            src_subresource: layers(level - 1, 1),
            src_offsets: [Default::default(), corner(level - 1)],
            dst_subresource: layers(level, 1),
            dst_offsets: [Default::default(), corner(level)],
        };
        unsafe { gpu.device.cmd_blit_image(cmd, image.raw, from, image.raw, to, &[region], vk::Filter::LINEAR) };
        shift(level, to, from);
    }
    gpu.barrier(cmd, &[(*image, from, Layout::SHADER_READ_ONLY_OPTIMAL)]);
}

fn screen_format(gpu: &Gpu) -> Result<vk::SurfaceFormatKHR> {
    let formats = unsafe { gpu.surfaces.get_physical_device_surface_formats(gpu.physical, gpu.surface) }.map_err(vk_error)?;
    let wanted = [Format::B8G8R8A8_UNORM, Format::R8G8B8A8_UNORM];
    wanted.iter().find_map(|w| formats.iter().find(|f| f.format == *w)).copied().ok_or("The screen has no usable colour format".into())
}

fn drop_swapchain(gpu: &Gpu, chain: &Swapchain) {
    unsafe {
        for s in &chain.done {
            gpu.device.destroy_semaphore(*s, None);
        }
        gpu.swapchains.destroy_swapchain(chain.raw, None);
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        unsafe {
            let d = &self.gpu.device;
            let _ = d.device_wait_idle();
            self.sized.free(&self.gpu);
            if let Some(chain) = self.swapchain.take() {
                drop_swapchain(&self.gpu, &chain);
            }
            for f in &self.frames {
                d.destroy_command_pool(f.pool, None);
                d.destroy_fence(f.fence, None);
                d.destroy_semaphore(f.acquired, None);
                d.destroy_query_pool(f.queries, None);
            }
            for p in self.pipelines.all() {
                d.destroy_pipeline(p, None);
            }
            d.destroy_pipeline_layout(self.pipelines.layout, None);
            d.destroy_descriptor_pool(self.set_pool, None);
            d.destroy_descriptor_set_layout(self.set_layout, None);
            for s in self.samplers {
                d.destroy_sampler(s, None);
            }
            self.workshop.free(&self.gpu);
            self.fixed.free(&self.gpu);
        }
    }
}
