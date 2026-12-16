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

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
};

struct GrassInstanceInput {
    @location(3) pos_scale: vec4<f32>,
    @location(4) rot_hue: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) world_pos: vec3<f32>,
    @location(3) fade: f32,
};

@vertex
fn vs_main(in: VertexInput, inst: GrassInstanceInput) -> VertexOutput {
    let yaw = inst.rot_hue.x;
    let hue = inst.rot_hue.y;
    let fade = inst.rot_hue.z;
    let time = inst.rot_hue.w;
    let scale = inst.pos_scale.w;

    let c = cos(yaw);
    let s = sin(yaw);

    let p = in.position * scale;
    let rx = p.x * c - p.z * s;
    let rz = p.x * s + p.z * c;

    let sway_h = max(p.y, 0.0);
    let sway = sin(time * 2.2 + inst.pos_scale.x * 0.42 + inst.pos_scale.z * 0.35) * 0.14 * sway_h;

    let world_pos = vec3<f32>(
        inst.pos_scale.x + rx + sway,
        inst.pos_scale.y + p.y,
        inst.pos_scale.z + rz + sway * 0.5,
    );

    let n = in.normal;
    let world_normal = normalize(vec3<f32>(n.x * c - n.z * s, n.y, n.x * s + n.z * c));
    let tint = mix(vec3<f32>(0.88, 0.96, 0.85), vec3<f32>(1.06, 1.04, 0.88), hue);

    var out: VertexOutput;
    out.clip_position = scene.view_proj * vec4<f32>(world_pos, 1.0);
    out.world_normal = world_normal;
    out.color = in.color * tint;
    out.world_pos = world_pos;
    out.fade = fade;
    return out;
}

fn bayer4x4(p: vec2<u32>) -> f32 {
    let idx = (p.y & 3u) * 4u + (p.x & 3u);
    var m = 0.0;
    switch (idx) {
        case 0u: { m = 0.0; }
        case 1u: { m = 8.0; }
        case 2u: { m = 2.0; }
        case 3u: { m = 10.0; }
        case 4u: { m = 12.0; }
        case 5u: { m = 4.0; }
        case 6u: { m = 14.0; }
        case 7u: { m = 6.0; }
        case 8u: { m = 3.0; }
        case 9u: { m = 11.0; }
        case 10u: { m = 1.0; }
        case 11u: { m = 9.0; }
        case 12u: { m = 15.0; }
        case 13u: { m = 7.0; }
        case 14u: { m = 13.0; }
        default: { m = 5.0; }
    }
    return (m + 0.5) / 16.0;
}

fn sample_cascade(cascade_idx: i32, world_pos: vec3<f32>, ndotl: f32) -> f32 {
    let shadow_pos = scene.light_view_proj[cascade_idx] * vec4<f32>(world_pos, 1.0);
    let proj = shadow_pos.xyz / shadow_pos.w;
    let uv = vec2<f32>(proj.x * 0.5 + 0.5, -proj.y * 0.5 + 0.5);
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 || proj.z < 0.0 || proj.z > 1.0) {
        return -1.0;
    }
    let bias = max(0.0025 * (1.0 - ndotl), 0.0008);
    return textureSampleCompareLevel(shadow_map, shadow_sampler, uv, cascade_idx, proj.z - bias);
}

fn sample_shadow(world_pos: vec3<f32>, ndotl: f32) -> f32 {
    if (scene.cascade_splits.w < 0.5) {
        let s0 = sample_cascade(0, world_pos, ndotl);
        return select(1.0, s0, s0 >= 0.0);
    }
    let dist = length(world_pos - scene.camera_pos.xyz);
    if (dist < scene.cascade_splits.x) {
        let s0 = sample_cascade(0, world_pos, ndotl);
        if (s0 >= 0.0) { return s0; }
    }
    if (dist < scene.cascade_splits.y) {
        let s1 = sample_cascade(1, world_pos, ndotl);
        if (s1 >= 0.0) { return s1; }
    }
    let s2 = sample_cascade(2, world_pos, ndotl);
    return select(1.0, s2, s2 >= 0.0);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    if (in.fade < 0.99 && in.fade <= bayer4x4(vec2<u32>(in.clip_position.xy))) {
        discard;
    }

    let n = normalize(in.world_normal);
    let l = normalize(-scene.light_dir.xyz);
    let ndotl = max(dot(n, l), 0.0);
    let shadow = sample_shadow(in.world_pos, ndotl);

    let hemi = n.y * 0.5 + 0.5;
    let ambient = mix(vec3<f32>(0.24, 0.28, 0.30), vec3<f32>(0.36, 0.42, 0.46), hemi);
    let sun_color = vec3<f32>(1.20, 1.15, 1.02);
    let lit = ambient + sun_color * ndotl * shadow;

    return vec4<f32>(in.color * lit, 1.0);
}
