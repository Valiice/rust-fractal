struct Params {
    width: u32,
    height: u32,
    max_iter: u32,
    nb_samples: u32,
    center_x: f32,
    center_y: f32,
    size: f32,
    _pad: u32,
}

@group(0) @binding(0) var<uniform>             params: Params;
@group(0) @binding(1) var<storage, read_write> output: array<u32>;

// Simple integer hash → uniform float in [0, 1)
fn hash_f32(seed: u32) -> f32 {
    var s = seed ^ (seed >> 16u);
    s = s * 0x45d9f3bu;
    s = s ^ (s >> 16u);
    return f32(s) / f32(0xffffffffu);
}

// Returns (f32(escape_iter), |z|^2 at escape)
fn mandelbrot(cx: f32, cy: f32) -> vec2<f32> {
    var x = 0.0f;
    var y = 0.0f;
    var xx = 0.0f;
    var yy = 0.0f;
    var i = 0u;
    loop {
        if i >= params.max_iter { break; }
        xx = x * x;
        yy = y * y;
        if xx + yy > 4.0 { break; }
        let xy = x * y;
        x = xx - yy + cx;
        y = 2.0 * xy + cy;
        i += 1u;
    }
    return vec2<f32>(f32(i), xx + yy);
}

fn hue_to_rgb(p: f32, q: f32, t_in: f32) -> f32 {
    var t = t_in;
    if t < 0.0 { t += 1.0; }
    if t > 1.0 { t -= 1.0; }
    if t < (1.0 / 6.0) { return p + (q - p) * 6.0 * t; }
    if t < 0.5        { return q; }
    if t < (2.0 / 3.0) { return p + (q - p) * (2.0 / 3.0 - t) * 6.0; }
    return p;
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> vec3<f32> {
    if s == 0.0 { return vec3<f32>(l, l, l); }
    var q: f32;
    if l < 0.5 { q = l * (1.0 + s); } else { q = l + s - l * s; }
    let p = 2.0 * l - q;
    return vec3<f32>(
        hue_to_rgb(p, q, h + 1.0 / 3.0),
        hue_to_rgb(p, q, h),
        hue_to_rgb(p, q, h - 1.0 / 3.0)
    );
}

// r = |z|^2 at escape, n = iteration count
fn paint(r: f32, n: f32) -> vec3<f32> {
    if r > 4.0 { return hsl_to_rgb(n / 800.0 * r, 1.0, 0.5); }
    return vec3<f32>(0.0, 0.0, 0.0);
}

fn pack_rgba(c: vec3<f32>) -> u32 {
    let r = u32(clamp(c.r, 0.0, 1.0) * 255.0);
    let g = u32(clamp(c.g, 0.0, 1.0) * 255.0);
    let b = u32(clamp(c.b, 0.0, 1.0) * 255.0);
    // little-endian: bytes are [r, g, b, 0xff]
    return (255u << 24u) | (b << 16u) | (g << 8u) | r;
}

@compute @workgroup_size(16, 16, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    if gid.x >= params.width || gid.y >= params.height { return; }

    var acc = vec3<f32>(0.0, 0.0, 0.0);
    for (var s = 0u; s < params.nb_samples; s++) {
        let jx = hash_f32(gid.x * 1973u + gid.y * 9277u + s * 26699u);
        let jy = hash_f32(gid.x * 5417u + gid.y * 3851u + s * 10177u);
        // Map pixel to complex plane, centered at (center_x, center_y)
        let cx = params.size * ((f32(gid.x) + jx) / f32(params.width)  - 0.5) + params.center_x;
        let cy = params.size * ((f32(gid.y) + jy) / f32(params.height) - 0.5) + params.center_y;
        let res = mandelbrot(cx, cy);
        acc += paint(res.y, res.x);
    }
    output[gid.y * params.width + gid.x] = pack_rgba(acc / f32(params.nb_samples));
}
