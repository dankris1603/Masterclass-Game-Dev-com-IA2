const PI: f32 = 3.14159265;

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

@group(1) @binding(0) var albedo_tex: texture_2d<f32>;
@group(1) @binding(1) var normal_tex: texture_2d<f32>;
@group(1) @binding(2) var arm_tex: texture_2d<f32>;
@group(1) @binding(3) var pbr_sampler: sampler;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) tangent: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) flags: u32,
};

struct InstanceInput {
    @location(5) model_0: vec4<f32>,
    @location(6) model_1: vec4<f32>,
    @location(7) model_2: vec4<f32>,
    @location(8) model_3: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) world_tangent: vec4<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) world_pos: vec3<f32>,
    @location(4) @interpolate(flat) flags: u32,
};

@vertex
fn vs_main(in: VertexInput, inst: InstanceInput) -> VertexOutput {
    let model_mat = mat4x4<f32>(inst.model_0, inst.model_1, inst.model_2, inst.model_3);
    var world_pos = model_mat * vec4<f32>(in.position, 1.0);
    let h = max(in.position.y, 0.0);
    if ((in.flags & 1u) != 0u && h > 0.15) {
        let time = scene.camera_pos.w;
        let orig = inst.model_3.xyz;
        let sway = sin(time * 1.6 + orig.x * 0.4 + orig.z * 0.3) * 0.025 * min(h, 2.5);
        let flutter = sin(time * 2.8 + in.position.x * 2.0 + in.position.z * 2.0) * 0.015;
        world_pos.x += sway + flutter;
        world_pos.z += (sway + flutter) * 0.5;
    }

    var out: VertexOutput;
    out.clip_position = scene.view_proj * world_pos;
    out.world_normal = normalize((model_mat * vec4<f32>(in.normal, 0.0)).xyz);
    out.world_tangent = vec4<f32>(normalize((model_mat * vec4<f32>(in.tangent.xyz, 0.0)).xyz), in.tangent.w);
    out.uv = in.uv;
    out.world_pos = world_pos.xyz;
    out.flags = in.flags;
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
            visibility += textureSampleCompareLevel(
                shadow_map,
                shadow_sampler,
                uv + vec2<f32>(f32(x), f32(y)) * texel_size,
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
        if (s0 >= 0.0) { return s0; }
    }
    if (dist < scene.cascade_splits.y) {
        let s1 = sample_cascade(1, world_pos, ndotl);
        if (s1 >= 0.0) { return s1; }
    }
    let s2 = sample_cascade(2, world_pos, ndotl);
    return select(1.0, s2, s2 >= 0.0);
}

fn distribution_ggx(ndoth: f32, roughness: f32) -> f32 {
    let a = roughness * roughness;
    let a2 = a * a;
    let denom = ndoth * ndoth * (a2 - 1.0) + 1.0;
    return a2 / max(PI * denom * denom, 0.0001);
}

fn geometry_schlick_ggx(ndotv: f32, roughness: f32) -> f32 {
    let r = roughness + 1.0;
    let k = (r * r) / 8.0;
    return ndotv / (ndotv * (1.0 - k) + k);
}

fn geometry_smith(ndotv: f32, ndotl: f32, roughness: f32) -> f32 {
    return geometry_schlick_ggx(ndotv, roughness) * geometry_schlick_ggx(ndotl, roughness);
}

fn fresnel_schlick(cos_theta: f32, f0: vec3<f32>) -> vec3<f32> {
    return f0 + (vec3<f32>(1.0) - f0) * pow(clamp(1.0 - cos_theta, 0.0, 1.0), 5.0);
}

fn fresnel_schlick_roughness(cos_theta: f32, f0: vec3<f32>, roughness: f32) -> vec3<f32> {
    return f0 + (max(vec3<f32>(1.0 - roughness), f0) - f0) * pow(clamp(1.0 - cos_theta, 0.0, 1.0), 5.0);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let albedo_s = textureSample(albedo_tex, pbr_sampler, in.uv);
    if (albedo_s.a < 0.35) {
        discard;
    }
    let albedo = albedo_s.rgb;

    let map_n = textureSample(normal_tex, pbr_sampler, in.uv).xyz * 2.0 - 1.0;
    let ng = normalize(in.world_normal);
    let t_proj = in.world_tangent.xyz - ng * dot(ng, in.world_tangent.xyz);
    var n = ng;
    if (length(t_proj) > 1e-4) {
        let tg = normalize(t_proj);
        let bg = cross(ng, tg) * in.world_tangent.w;
        n = normalize(tg * map_n.x + bg * map_n.y + ng * map_n.z);
    }

    let arm = textureSample(arm_tex, pbr_sampler, in.uv);
    let ao = arm.r;
    let roughness = clamp(arm.g, 0.24, 1.0);
    let metallic = clamp(arm.b, 0.0, 1.0);

    let v = normalize(scene.camera_pos.xyz - in.world_pos);
    let l = normalize(-scene.light_dir.xyz);
    let h = normalize(v + l);

    let ndotv = max(dot(n, v), 0.05);
    let ndotl = max(dot(n, l), 0.0);
    let ndoth = max(dot(n, h), 0.0);
    let hdov = max(dot(h, v), 0.0);

    let f0 = mix(vec3<f32>(0.04), albedo, metallic);
    let ndf = distribution_ggx(ndoth, roughness);
    let g = geometry_smith(ndotv, ndotl, roughness);
    let f = fresnel_schlick(hdov, f0);

    let spec = min((ndf * g * f) / max(4.0 * ndotv * ndotl, 0.08), vec3<f32>(0.65));
    let kd = (vec3<f32>(1.0) - f) * (1.0 - metallic);

    let sun_radiance = vec3<f32>(1.35, 1.28, 1.15);
    let shadow = sample_shadow(in.world_pos, ndotl);

    // Quando Reflexos PBR estão desligados (scene.light_dir.w < 0.5),
    // renderiza albedo puro + normal map + AO + sombra, sem especular/IBL lavando as cores.
    if (scene.light_dir.w < 0.5) {
        let hemi = n.y * 0.5 + 0.5;
        let sky_amb = mix(vec3<f32>(0.24, 0.26, 0.28), vec3<f32>(0.38, 0.44, 0.52), hemi);
        let sun_lit = vec3<f32>(1.20, 1.14, 1.02) * ndotl * shadow;
        var lit_col = albedo * (sky_amb + sun_lit) * ao;
        if ((in.flags & 1u) != 0u) {
            let back_lit = pow(max(dot(v, -l), 0.0), 3.0) * 0.35;
            lit_col += albedo * sun_radiance * back_lit * (0.4 + 0.6 * shadow);
        }
        return vec4<f32>(lit_col, 1.0);
    }

    var lo = (kd * albedo * 0.85 + spec) * sun_radiance * ndotl * shadow;

    // Translucidez suave para folhas (SSS aproximado)
    if ((in.flags & 1u) != 0u) {
        let back_lit = pow(max(dot(v, -l), 0.0), 3.0) * 0.45;
        lo += albedo * sun_radiance * back_lit * (0.4 + 0.6 * shadow);
    }

    // IBL procedural com fresnel_schlick_roughness (sem lavar cores em ângulos rasantes)
    let hemi = n.y * 0.5 + 0.5;
    let sky_amb = mix(vec3<f32>(0.20, 0.22, 0.24), vec3<f32>(0.34, 0.40, 0.50), hemi);
    let r_dir = reflect(-v, n);
    let r_up = clamp(r_dir.y * 0.5 + 0.5, 0.0, 1.0);
    let env_sky = mix(vec3<f32>(0.14, 0.18, 0.12), vec3<f32>(0.30, 0.44, 0.64), r_up);
    let sun_refl_pow = mix(48.0, 6.0, roughness);
    let sun_refl = pow(max(dot(r_dir, l), 0.0), sun_refl_pow) * (1.0 - roughness * 0.75) * (0.35 + 0.65 * shadow);
    let env_refl = (env_sky + sun_radiance * sun_refl * 0.22) * mix(vec3<f32>(1.0), albedo, metallic);
    let f_env = fresnel_schlick_roughness(ndotv, f0, roughness);
    let metal_tint = albedo * (0.28 * metallic * (0.35 + 0.65 * ndotl));
    let ambient = (kd * albedo * sky_amb + f_env * env_refl * (1.0 - roughness * 0.65) + metal_tint) * ao;

    // Soft-clip para preservar detalhes da textura nos highlights sem estourar para branco
    let final_col = ambient + lo;
    let mapped = final_col / (vec3<f32>(1.0) + max(final_col - vec3<f32>(0.35), vec3<f32>(0.0)) * 0.85);
    return vec4<f32>(mapped, 1.0);
}
