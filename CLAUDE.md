# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

A Rust Mandelbrot fractal renderer with two separate packages:

- `fractal/` — GPU compute renderer (wgpu) that outputs a 1024×1024 PNG
- `fractal-gl/` — OpenGL interactive window renderer (glutin) that saves one frame as mandelbrot.png

## Commands

Each package has its own `Cargo.lock` and must be built/run from its directory:

```bash
# GPU compute renderer (outputs fractal.png)
cd fractal && cargo run --release

# OpenGL window renderer (outputs mandelbrot.png, opens a window)
cd fractal-gl && cargo run --release
```

There are no tests in this project (`cargo test` will find nothing).

## Architecture

### `fractal/` — GPU Compute Renderer

- `main.rs`: Defines render parameters, calls `renderer::render_to_rgb()`, saves PNG.
- `renderer.rs`: All wgpu setup (instance → adapter → device → pipeline → dispatch → readback). Headless, no window needed.
- `color.rs`: Reference copy of the HSL→RGB algorithm (mirrored in the WGSL shader). Kept for documentation.
- `shaders/mandelbrot.wgsl`: Compute shader — Mandelbrot iteration, hash-based PRNG jitter, HSL coloring. Workgroup size 16×16.

### `fractal-gl/` — OpenGL Window Renderer

- `main.rs`: Opens an 800×600 glutin window. Mandelbrot is computed entirely in the GLSL fragment shader (no CPU math). Saves one frame via `gl::ReadPixels` on first redraw.

### Key Constants (`fractal/src/main.rs`)

| Constant     | Value  | Purpose                          |
|---|---|---|
| `WIDTH/HEIGHT` | 1024 | Output image dimensions         |
| `MAX_ITER`   | 1000   | Mandelbrot iteration cap         |
| `NB_SAMPLES` | 50     | Supersampling per pixel          |
| `CENTER_X/Y` | -0.5, 0.0 | View center (complex plane)   |
| `SIZE`       | 3.5    | View width (standard full view)  |
