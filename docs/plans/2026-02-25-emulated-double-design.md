# Design: Emulated Double-Float for Deep-Zoom Precision

Date: 2026-02-25
Branch: feature/zoom-and-resolution

## Problem

The current f64 shader fixes deep-zoom pixelation but runs ~32× slower than f32 on consumer GPUs (1:32 f64:f32 throughput ratio). Goal: f64-quality precision at near-f32 speed.

## Approach: Double-Float (df) Arithmetic

A double-float represents one high-precision value as two `float`s: `(hi, lo)` where `hi + lo = true value`. `hi` is the f32 approximation; `lo` is the correction/error term.

- **Precision:** ~48 bits ≈ 14.5 decimal digits (vs f64's 15.9). Zoom limit ~1e-13.
- **Speed:** All arithmetic stays f32. ~8× more ops than pure f32, vs 32× throughput penalty for native f64. Net: ~4× faster than current f64 implementation on consumer GPUs.
- **Compatibility:** Only requires OpenGL 4.0 (already set) for `fma()`. No `GL_ARB_gpu_shader_fp64` needed.

## Only File Modified

`fractal-gl/src/main.rs`

## GLSL Changes

### Uniforms
```glsl
// before
uniform double center_x;
uniform double center_y;
uniform double zoom;

// after
uniform vec2 center_x;  // (hi, lo)
uniform vec2 center_y;
uniform vec2 zoom;
```

### Double-Float Primitives
```glsl
vec2 two_sum(float a, float b) {
    float s = a + b;
    float bb = s - a;
    return vec2(s, (a - (s - bb)) + (b - bb));
}

vec2 two_product(float a, float b) {
    float p = a * b;
    return vec2(p, fma(a, b, -p));  // requires GLSL 4.0
}

vec2 df_add(vec2 a, vec2 b) {
    vec2 s = two_sum(a.x, b.x);
    return two_sum(s.x, a.y + b.y + s.y);
}

vec2 df_sub(vec2 a, vec2 b) {
    return df_add(a, vec2(-b.x, -b.y));
}

vec2 df_mul(vec2 a, vec2 b) {
    vec2 p = two_product(a.x, b.x);
    return two_sum(p.x, p.y + a.x*b.y + a.y*b.x);
}
```

### Coordinate Reconstruction
```glsl
float tx = tex_coords.x - 0.5;
float ty = tex_coords.y - 0.5;
vec2 cx = df_add(df_mul(df_mul(vec2(tx, 0.0), zoom), vec2(aspect, 0.0)), center_x);
vec2 cy = df_add(df_mul(vec2(ty, 0.0), zoom), center_y);
```

### Mandelbrot Loop
`cx`, `cy`, `x`, `y`, `xx`, `yy`, `xy` all become `vec2`. Escape check uses `.x` (hi part) only.

## Rust Changes

### f64 → (f32, f32) Split Helper
```rust
fn df(x: f64) -> (f32, f32) {
    let hi = x as f32;
    let lo = (x - hi as f64) as f32;
    (hi, lo)
}
```

### Uniform Upload
```rust
// before
gl::Uniform1d(loc_center_x, center_x);

// after
let (hi, lo) = df(center_x);
gl::Uniform2f(loc_center_x, hi, lo);
```

Rust state variables (`center_x`, `center_y`, `zoom`) stay `f64`. All pan/zoom/reset logic unchanged.

## Performance Estimate

| Approach       | Ops per pixel-iteration | Relative speed (consumer GPU) |
|----------------|------------------------|-------------------------------|
| f32            | ~7                     | 1× (baseline)                 |
| double-float   | ~57                    | ~0.12× (8× slower than f32)   |
| native f64     | ~7 (f64 throughput)    | ~0.03× (32× slower than f32)  |

Double-float is approximately **4× faster** than the current native f64 implementation.
