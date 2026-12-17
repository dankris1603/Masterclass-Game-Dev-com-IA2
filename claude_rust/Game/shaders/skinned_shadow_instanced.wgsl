struct LightUniform {
    view_proj: mat4x4<f32>,
    wind: vec4<f32>,
};

@group(0) @binding(0) var<uniform> light: LightUniform;
@group(1) @binding(0) var<storage, read> all_bones: array<mat4x4<f32>>;

struct SkinnedVertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
    @location(3) joints: vec4<u32>,
    @location(4) weights: vec4<f32>,
};

struct InstanceInput {
    @location(7) model_0: vec4<f32>,
    @location(8) model_1: vec4<f32>,
    @location(9) model_2: vec4<f32>,
    @location(10) model_3: vec4<f32>,
    @location(11) bone_base: u32,
};

@vertex
fn vs_main(in: SkinnedVertexInput, inst: InstanceInput) -> @builtin(position) vec4<f32> {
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
    return light.view_proj * (model_mat * local_pos);
}
