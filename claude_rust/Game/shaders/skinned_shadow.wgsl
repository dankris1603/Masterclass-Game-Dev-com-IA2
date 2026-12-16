struct LightUniform {
    view_proj: mat4x4<f32>,
};

struct ModelUniform {
    model: mat4x4<f32>,
};

struct BonesUniform {
    bones: array<mat4x4<f32>, 128>,
};

@group(0) @binding(0) var<uniform> light: LightUniform;
@group(1) @binding(0) var<uniform> model: ModelUniform;
@group(2) @binding(0) var<uniform> skin: BonesUniform;

struct SkinnedVertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) joints: vec4<u32>,
    @location(4) weights: vec4<f32>,
};

@vertex
fn vs_main(in: SkinnedVertexInput) -> @builtin(position) vec4<f32> {
    let skin_mat =
        skin.bones[in.joints.x] * in.weights.x +
        skin.bones[in.joints.y] * in.weights.y +
        skin.bones[in.joints.z] * in.weights.z +
        skin.bones[in.joints.w] * in.weights.w;
    let local_pos = skin_mat * vec4<f32>(in.position, 1.0);
    return light.view_proj * model.model * local_pos;
}
