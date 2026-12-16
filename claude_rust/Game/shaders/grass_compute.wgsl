struct GrassParams {
    half_extent: f32,
    grid_size: u32,
    grass_distance: f32,
    time: f32,
    cam_x: f32,
    cam_z: f32,
    grid_dim: u32,
    _pad: u32,
};

struct GrassInstance {
    pos_scale: vec4<f32>,
    rot_hue: vec4<f32>,
};

struct DrawIndirectArgs {
    index_count: u32,
    instance_count: atomic<u32>,
    first_index: u32,
    base_vertex: i32,
    first_instance: u32,
};

@group(0) @binding(0) var<uniform> params: GrassParams;
@group(0) @binding(1) var<storage, read> heights: array<f32>;
@group(0) @binding(2) var<storage, read_write> instances: array<GrassInstance>;
@group(0) @binding(3) var<storage, read_write> indirect: DrawIndirectArgs;

fn hash21(p: vec2<f32>) -> f32 {
    let h = dot(p, vec2<f32>(127.1, 311.7));
    return fract(sin(h) * 43758.5453123);
}

fn sample_height(wx: f32, wz: f32) -> f32 {
    let gs = f32(params.grid_size);
    let step = (params.half_extent * 2.0) / gs;
    let fx = clamp((wx + params.half_extent) / step, 0.0, gs);
    let fz = clamp((wz + params.half_extent) / step, 0.0, gs);

    let x0 = u32(floor(fx));
    let z0 = u32(floor(fz));
    let x1 = min(x0 + 1u, params.grid_size);
    let z1 = min(z0 + 1u, params.grid_size);
    let tx = fx - f32(x0);
    let tz = fz - f32(z0);

    let stride = params.grid_size + 1u;
    let h00 = heights[z0 * stride + x0];
    let h10 = heights[z0 * stride + x1];
    let h01 = heights[z1 * stride + x0];
    let h11 = heights[z1 * stride + x1];

    let hx0 = mix(h00, h10, tx);
    let hx1 = mix(h01, h11, tx);
    return mix(hx0, hx1, tz);
}

@compute @workgroup_size(8, 8, 1)
fn cs_main(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= params.grid_dim || gid.y >= params.grid_dim) {
        return;
    }

    let max_d = max(params.grass_distance, 10.0);
    let cell_size = (max_d * 2.0) / f32(params.grid_dim);

    let snap_x = floor(params.cam_x / cell_size) * cell_size;
    let snap_z = floor(params.cam_z / cell_size) * cell_size;

    let offset_x = (f32(gid.x) - f32(params.grid_dim) * 0.5) * cell_size;
    let offset_z = (f32(gid.y) - f32(params.grid_dim) * 0.5) * cell_size;

    let base_x = snap_x + offset_x;
    let base_z = snap_z + offset_z;

    let jx = (hash21(vec2<f32>(base_x, base_z)) - 0.5) * cell_size * 0.85;
    let jz = (hash21(vec2<f32>(base_z + 13.7, base_x - 5.3)) - 0.5) * cell_size * 0.85;
    let wx = base_x + jx;
    let wz = base_z + jz;

    let bound = params.half_extent - 1.5;
    if (abs(wx) > bound || abs(wz) > bound) {
        return;
    }

    let dx = wx - params.cam_x;
    let dz = wz - params.cam_z;
    let dist = sqrt(dx * dx + dz * dz);
    if (dist > max_d) {
        return;
    }

    let wy = sample_height(wx, wz);
    let hx = sample_height(wx + 0.6, wz) - sample_height(wx - 0.6, wz);
    let hz = sample_height(wx, wz + 0.6) - sample_height(wx, wz - 0.6);
    let normal = normalize(vec3<f32>(-hx, 1.2, -hz));
    if (normal.y < 0.84) {
        return;
    }

    let r0 = hash21(vec2<f32>(base_x * 1.3, base_z * 0.7));
    if (r0 < 0.18) {
        return;
    }

    let fade = clamp((max_d - dist) / max(max_d * 0.28, 4.0), 0.0, 1.0);
    let scale = 0.55 + r0 * 0.45;
    let yaw = hash21(vec2<f32>(base_x - 31.1, base_z + 19.4)) * 6.2831853;
    let hue = hash21(vec2<f32>(base_z * 2.1, base_x * 1.7));

    let slot = atomicAdd(&indirect.instance_count, 1u);
    if (slot < arrayLength(&instances)) {
        instances[slot] = GrassInstance(
            vec4<f32>(wx, wy - 0.03, wz, scale),
            vec4<f32>(yaw, hue, fade, params.time),
        );
    }
}
