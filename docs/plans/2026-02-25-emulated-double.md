# Emulated Double-Float Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Replace native GPU `double` (f64) uniforms and shader arithmetic with emulated double-float (two `float`s per value) to get ~4× better performance at the same precision depth.

**Architecture:** All high-precision values are represented as `vec2 (hi, lo)` in GLSL where `hi + lo = true value`. The Rust side splits each `f64` state variable into two `f32`s before upload. The GLSL df library (five small functions) replaces all `double` arithmetic in the fragment shader.

**Tech Stack:** Rust, OpenGL 4.0, GLSL 4.0 (fma() required), gl crate 0.13.0

---

### Task 1: Add `df()` Rust helper and update uniform uploads

**Files:**
- Modify: `fractal-gl/src/main.rs`

**Context:** The Rust side currently uploads `center_x`, `center_y`, `zoom` as `gl::Uniform1d` (f64). We need to split each f64 into `(hi, lo)` and upload as `gl::Uniform2f`. The state variables themselves stay `f64`.

**Step 1: Add `df()` helper before `fn main()`**

Insert this function between `create_whitespace_cstring_with_len` and `fn main()` (after line 59):

```rust
fn df(x: f64) -> (f32, f32) {
    let hi = x as f32;
    let lo = (x - hi as f64) as f32;
    (hi, lo)
}
```

**Step 2: Replace uniform upload calls**

Find (around line 246):
```rust
                    gl::Uniform1d(loc_center_x, center_x);
                    gl::Uniform1d(loc_center_y, center_y);
                    gl::Uniform1d(loc_zoom,     zoom);
```

Replace with:
```rust
                    let (hi, lo) = df(center_x); gl::Uniform2f(loc_center_x, hi, lo);
                    let (hi, lo) = df(center_y); gl::Uniform2f(loc_center_y, hi, lo);
                    let (hi, lo) = df(zoom);     gl::Uniform2f(loc_zoom,     hi, lo);
```

**Step 3: Build to check Rust compiles**

```bash
cd fractal-gl && cargo build --release 2>&1
```

Expected: compile error about mismatched GLSL uniforms (shader still declares `double`) — that's fine, we fix the shader in the next tasks. If there's a Rust-only error, fix it first.

**Step 4: Commit**

```bash
git add fractal-gl/src/main.rs
git commit -m "feat: add df() helper and switch uploads to Uniform2f"
```

---

### Task 2: Update fragment shader uniform declarations

**Files:**
- Modify: `fractal-gl/src/main.rs` (fragment shader string, around line 95)

**Context:** The fragment shader currently declares `uniform double center_x/y/zoom`. These must become `uniform vec2` to match the `Uniform2f` uploads. `aspect` and `max_iter` are unchanged.

**Step 1: Replace the three uniform declarations**

Find:
```glsl
        uniform double center_x;
        uniform double center_y;
        uniform double zoom;
```

Replace with:
```glsl
        uniform vec2 center_x;
        uniform vec2 center_y;
        uniform vec2 zoom;
```

**Step 2: Build**

```bash
cd fractal-gl && cargo build --release 2>&1
```

Expected: compile succeeds (Rust compiles fine; GLSL is a runtime string, not checked at compile time).

**Step 3: Commit**

```bash
git add fractal-gl/src/main.rs
git commit -m "feat: change shader uniforms from double to vec2 for df encoding"
```

---

### Task 3: Add double-float arithmetic library to fragment shader

**Files:**
- Modify: `fractal-gl/src/main.rs` (fragment shader string)

**Context:** We need five GLSL helper functions that implement correctly-rounded double-float arithmetic using only `float` ops and `fma()`. Insert them after `hsl_to_rgb` and before `void main()` (around line 118 in the current file).

**Step 1: Insert df library functions**

Find the exact text:
```glsl
        void main() {
            double cx = (double(tex_coords.x) - 0.5lf) * zoom * double(aspect) + center_x;
```

Insert before `void main()`:
```glsl
        vec2 two_sum(float a, float b) {
            float s = a + b;
            float bb = s - a;
            return vec2(s, (a - (s - bb)) + (b - bb));
        }

        vec2 two_product(float a, float b) {
            float p = a * b;
            return vec2(p, fma(a, b, -p));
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

**Step 2: Build**

```bash
cd fractal-gl && cargo build --release 2>&1
```

Expected: success (GLSL errors only show at runtime).

**Step 3: Commit**

```bash
git add fractal-gl/src/main.rs
git commit -m "feat: add two_sum/two_product/df_add/df_sub/df_mul to fragment shader"
```

---

### Task 4: Rewrite fragment shader `main()` using df arithmetic

**Files:**
- Modify: `fractal-gl/src/main.rs` (fragment shader `void main()` body)

**Context:** This is the core change. Replace the entire body of `void main()` — coordinate reconstruction and Mandelbrot loop — with df equivalents. `cx`, `cy`, `x`, `y`, `xx`, `yy`, `xy` all become `vec2`. The coloring and escape logic at the bottom stay identical.

**Step 1: Replace `void main()` body**

Find the entire `void main()` body (from `void main() {` to its closing `}`):
```glsl
        void main() {
            double cx = (double(tex_coords.x) - 0.5lf) * zoom * double(aspect) + center_x;
            double cy = (double(tex_coords.y) - 0.5lf) * zoom + center_y;
            double x = 0.0lf, y = 0.0lf;
            int n = max_iter;
            for (int i = 0; i < max_iter; i++) {
                double xx = x*x, yy = y*y, xy = x*y;
                if (xx + yy > 4.0lf) { n = i; break; }
                x = xx - yy + cx;
                y = 2.0lf*xy + cy;
            }
            if (n == max_iter) { frag_color = vec4(0.0, 0.0, 0.0, 1.0); return; }
            float r = float(n) / float(max_iter);
            frag_color = vec4(hsl_to_rgb(r, 1.0, 0.5), 1.0);
        }
```

Replace with:
```glsl
        void main() {
            float tx = tex_coords.x - 0.5;
            float ty = tex_coords.y - 0.5;
            vec2 cx = df_add(df_mul(df_mul(vec2(tx, 0.0), zoom), vec2(aspect, 0.0)), center_x);
            vec2 cy = df_add(df_mul(vec2(ty, 0.0), zoom), center_y);
            vec2 x = vec2(0.0, 0.0);
            vec2 y = vec2(0.0, 0.0);
            int n = max_iter;
            for (int i = 0; i < max_iter; i++) {
                vec2 xx = df_mul(x, x);
                vec2 yy = df_mul(y, y);
                if (xx.x + yy.x > 4.0) { n = i; break; }
                vec2 xy = df_mul(x, y);
                x = df_add(df_sub(xx, yy), cx);
                y = df_add(df_add(xy, xy), cy);
            }
            if (n == max_iter) { frag_color = vec4(0.0, 0.0, 0.0, 1.0); return; }
            float r = float(n) / float(max_iter);
            frag_color = vec4(hsl_to_rgb(r, 1.0, 0.5), 1.0);
        }
```

**Step 2: Build**

```bash
cd fractal-gl && cargo build --release 2>&1
```

Expected: clean compile, zero warnings about unused `double` types.

**Step 3: Commit**

```bash
git add fractal-gl/src/main.rs
git commit -m "feat: rewrite shader main() with df arithmetic — emulated double precision"
```

---

### Task 5: Run and verify

**Files:** none

**Step 1: Run the renderer**

```bash
cd fractal-gl && cargo run --release
```

Expected: window opens, default Mandelbrot view renders correctly (no black screen, no shader compile errors printed).

**Step 2: Verify shallow zoom looks correct**

At startup, the default view (zoom = 3.5) should look identical to the f32 version — full Mandelbrot set visible, colored correctly.

**Step 3: Verify deep zoom works**

Scroll in with the mouse wheel until zoom drops well below 1e-4. Detail should keep increasing rather than collapsing into solid-color blocks. Compare visually — the image should stay sharp and complex.

**Step 4: Verify pan is smooth**

At deep zoom, left-click drag to pan. Should move fluidly without snapping or jitter.

**Step 5: Check P key output**

Press P to print state. Zoom in very deep (zoom ≈ 1e-10), press P again — coordinates should show full f64 precision in the output (Rust state is still f64).

**Step 6: If shader fails to compile at runtime**

The window will be black and the terminal will print a shader error. Common issues:
- `fma` not available: check that the context actually created a 4.0 Core context (glutin may fall back). Look for `GL_VERSION` in the error message.
- Syntax error in inserted functions: check indentation and braces in the shader string carefully — it's a raw Rust string literal so the GLSL indentation doesn't matter, only correctness.
