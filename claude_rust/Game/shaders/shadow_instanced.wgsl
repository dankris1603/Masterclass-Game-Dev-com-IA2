struct LightUniform {
    view_proj: mat4x4<f32>,
    wind: vec4<f32>,
};

@group(0) @binding(0) var<uniform> light: LightUniform;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
};

struct InstanceInput {
    @location(3) model_0: vec4<f32>,
    @location(4) model_1: vec4<f32>,
    @location(5) model_2: vec4<f32>,
    @location(6) model_3: vec4<f32>,
};

@vertex
fn vs_main(in: VertexInput, inst: InstanceInput) -> @builtin(position) vec4<f32> {
    let model_mat = mat4x4<f32>(
        inst.model_0,
        inst.model_1,
        inst.model_2,
        inst.model_3,
    );
    var world_pos = model_mat * vec4<f32>(in.position, 1.0);
    let time = light.wind.x;
    let orig = inst.model_3.xyz;
    let h = max(in.position.y, 0.0);
    let is_green_leaf = step(in.color.r * 1.28, in.color.g) * step(in.color.b * 1.35, in.color.g);
    let is_red_leaf = step(in.color.g * 2.60, in.color.r)
        * step(in.color.b * 2.60, in.color.r)
        * step(0.15, in.color.r);
    let is_foliage = clamp(is_green_leaf + is_red_leaf, 0.0, 1.0);
    if (h > 0.08 && is_foliage > 0.01) {
        let sway = sin(time * 1.8 + orig.x * 0.35 + orig.z * 0.30) * 0.030 * min(h, 2.2);
        let flutter = sin(time * 2.5 + orig.x * 1.1 + in.position.x * 1.4 + in.position.z * 1.4) * 0.025;
        let offset = (sway + flutter) * is_foliage;
        world_pos.x += offset;
        world_pos.z += offset * 0.55;
    }
    return light.view_proj * world_pos;
}
