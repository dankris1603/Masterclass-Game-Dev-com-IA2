struct SceneUniform {
    view_proj: mat4x4<f32>,
    light_view_proj: array<mat4x4<f32>, 3>,
    cascade_splits: vec4<f32>,
    light_dir: vec4<f32>,
    camera_pos: vec4<f32>,
};

@group(0) @binding(0) var<uniform> scene: SceneUniform;
@group(0) @binding(1) var shadow_map: texture_depth_2d_array;
@group(0) @binding(2) var shadow_sampler: sampler_comparison;

@group(1) @binding(0) var billboard_atlas: texture_2d_array<f32>;
@group(1) @binding(1) var billboard_sampler: sampler;

struct BillboardInstance {
    @location(0) pos_scale: vec4<f32>, // xyz = base world pos, w = scale
    @location(1) kind_yaw: vec4<f32>,  // x = tree kind (0..6), y = yaw, z = half_w, w = height
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) layer: i32,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32, inst: BillboardInstance) -> VertexOutput {
    var corner = vec2<f32>(0.0, 0.0);
    var uv = vec2<f32>(0.0, 0.0);
    switch (vid) {
        case 0u: { corner = vec2<f32>(-1.0, 0.0); uv = vec2<f32>(0.0, 1.0); }
        case 1u: { corner = vec2<f32>(1.0, 0.0);  uv = vec2<f32>(1.0, 1.0); }
        case 2u: { corner = vec2<f32>(1.0, 1.0);  uv = vec2<f32>(1.0, 0.0); }
        case 3u: { corner = vec2<f32>(-1.0, 0.0); uv = vec2<f32>(0.0, 1.0); }
        case 4u: { corner = vec2<f32>(1.0, 1.0);  uv = vec2<f32>(1.0, 0.0); }
        default: { corner = vec2<f32>(-1.0, 1.0); uv = vec2<f32>(0.0, 0.0); }
    }

    let to_cam = normalize(vec2<f32>(
        scene.camera_pos.x - inst.pos_scale.x,
        scene.camera_pos.z - inst.pos_scale.z
    ));
    let right = vec3<f32>(to_cam.y, 0.0, -to_cam.x);

    let half_w = inst.kind_yaw.z * inst.pos_scale.w;
    let height = inst.kind_yaw.w * inst.pos_scale.w;
    let time = scene.camera_pos.w;
    let sway = sin(time * 1.1 + inst.pos_scale.x * 0.16 + inst.pos_scale.z * 0.14)
        * 0.08
        * corner.y;

    let world_pos = inst.pos_scale.xyz
        + right * (corner.x * half_w + sway)
        + vec3<f32>(0.0, corner.y * height, 0.0);

    // Seleciona a vista mais próxima entre 4 ângulos (0°, 90°, 180°, 270°)
    let view_ang = atan2(to_cam.x, to_cam.y) - inst.kind_yaw.y;
    let norm_ang = fract((view_ang / 6.2831853) + 1.125);
    let view_idx = i32(floor(norm_ang * 4.0)) & 3;
    let kind_idx = i32(inst.kind_yaw.x);

    var out: VertexOutput;
    out.clip_position = scene.view_proj * vec4<f32>(world_pos, 1.0);
    out.uv = uv;
    out.layer = kind_idx * 4 + view_idx;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let tex = textureSample(billboard_atlas, billboard_sampler, in.uv, in.layer);
    if (tex.a < 0.45) {
        discard;
    }
    return vec4<f32>(tex.rgb, 1.0);
}
