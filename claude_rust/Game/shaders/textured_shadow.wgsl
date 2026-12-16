struct LightUniform {
    view_proj: mat4x4<f32>,
    wind: vec4<f32>,
};

@group(0) @binding(0) var<uniform> light: LightUniform;

struct VertexInput {
    @location(0) position: vec3<f32>,
};

struct InstanceInput {
    @location(5) model_0: vec4<f32>,
    @location(6) model_1: vec4<f32>,
    @location(7) model_2: vec4<f32>,
    @location(8) model_3: vec4<f32>,
};

@vertex
fn vs_main(in: VertexInput, inst: InstanceInput) -> @builtin(position) vec4<f32> {
    let model_mat = mat4x4<f32>(
        inst.model_0,
        inst.model_1,
        inst.model_2,
        inst.model_3,
    );
    let world_pos = model_mat * vec4<f32>(in.position, 1.0);
    return light.view_proj * world_pos;
}
