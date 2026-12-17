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

@group(1) @binding(0) var<storage, read> all_bones: array<mat4x4<f32>>;
@group(2) @binding(0) var char_textures: texture_2d_array<f32>;
@group(2) @binding(1) var char_sampler: sampler;

struct SkinnedVertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) joints: vec4<u32>,
    @location(4) weights: vec4<f32>,
    @location(5) uv: vec2<f32>,
    @location(6) tex_layer: u32,
};

struct InstanceInput {
    @location(7) model_0: vec4<f32>,
    @location(8) model_1: vec4<f32>,
    @location(9) model_2: vec4<f32>,
    @location(10) model_3: vec4<f32>,
    @location(11) bone_base: u32,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) world_pos: vec3<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) @interpolate(flat) tex_layer: u32,
};

@vertex
fn vs_main(in: SkinnedVertexInput, inst: InstanceInput) -> VertexOutput {
    let b = inst.bone_base;
    let skin_mat =
        all_bones[b + in.joints.x] * in.weights.x +
        all_bones[b + in.joints.y] * in.weights.y +
        all_bones[b + in.joints.z] * in.weights.z +
        all_bones[b + in.joints.w] * in.weights.w;

    let model_mat = mat4x4<f32>(
        inst.model_0,
        inst.model_1,
        inst.model_2,
        inst.model_3,
    );

    let local_pos = skin_mat * vec4<f32>(in.position, 1.0);
    let local_norm = (skin_mat * vec4<f32>(in.normal, 0.0)).xyz;
    let world_pos = model_mat * local_pos;

    var out: VertexOutput;
    out.clip_position = scene.view_proj * world_pos;
    out.world_normal = normalize((model_mat * vec4<f32>(local_norm, 0.0)).xyz);
    out.color = in.color;
    out.world_pos = world_pos.xyz;
    out.uv = in.uv;
    out.tex_layer = in.tex_layer;
    return out;
}

fn sample_cascade(cascade_idx: i32, world_pos: vec3<f32>, ndotl: f32) -> f32 {
    let shadow_pos = scene.light_view_proj[cascade_idx] * vec4<f32>(world_pos, 1.0);
    let proj = shadow_pos.xyz / shadow_pos.w;
    let uv = vec2<f32>(proj.x * 0.5 + 0.5, -proj.y * 0.5 + 0.5);
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 || proj.z < 0.0 || proj.z > 1.0) {
        return -1.0;
    }

    let cascade_scale = select(1.0, 2.2, cascade_idx > 0);
    let bias = max(0.0022 * cascade_scale * (1.0 - ndotl), 0.0005 * cascade_scale);
    let texel_size = 1.0 / 2048.0;
    var visibility = 0.0;
    for (var y = -1; y <= 1; y = y + 1) {
        for (var x = -1; x <= 1; x = x + 1) {
            let offset = vec2<f32>(f32(x), f32(y)) * texel_size;
            visibility += textureSampleCompareLevel(
                shadow_map,
                shadow_sampler,
                uv + offset,
                cascade_idx,
                proj.z - bias
            );
        }
    }
    return visibility / 9.0;
}

fn sample_shadow(world_pos: vec3<f32>, ndotl: f32) -> f32 {
    if (scene.cascade_splits.w < 0.5) {
        let s0 = sample_cascade(0, world_pos, ndotl);
        return select(1.0, s0, s0 >= 0.0);
    }

    let dist = length(world_pos - scene.camera_pos.xyz);
    if (dist < scene.cascade_splits.x) {
        let s0 = sample_cascade(0, world_pos, ndotl);
        if (s0 >= 0.0) {
            return s0;
        }
    }
    if (dist < scene.cascade_splits.y) {
        let s1 = sample_cascade(1, world_pos, ndotl);
        if (s1 >= 0.0) {
            return s1;
        }
    }
    let s2 = sample_cascade(2, world_pos, ndotl);
    return select(1.0, s2, s2 >= 0.0);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    var base_col = in.color;
    if (in.tex_layer < 1024u) {
        let tex = textureSample(char_textures, char_sampler, in.uv, i32(in.tex_layer));
        if (tex.a < 0.25) {
            discard;
        }
        base_col = tex.rgb * in.color;
    }

    let n = normalize(in.world_normal);
    let l = normalize(-scene.light_dir.xyz);
    let ndotl = max(dot(n, l), 0.0);
    let shadow = sample_shadow(in.world_pos, ndotl);

    let hemi = n.y * 0.5 + 0.5;
    let ambient = mix(vec3<f32>(0.22, 0.24, 0.28), vec3<f32>(0.36, 0.40, 0.48), hemi);
    let sun_color = vec3<f32>(1.25, 1.18, 1.05);
    let lit = ambient + sun_color * ndotl * shadow;

    return vec4<f32>(base_col * lit, 1.0);
}
