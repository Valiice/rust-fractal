# fractal-gl

Interactive OpenGL Mandelbrot renderer with emulated double-precision zoom and multiple color palettes.

## Usage

```bash
cargo run --release
```

## Controls

### Navigation

| Key | Action |
|-----|--------|
| Mouse drag | Pan |
| Scroll wheel | Zoom (toward cursor) |
| `R` | Reset view to default position |
| `P` | Print current position and color state |

### Color Palettes

| Key | Palette |
|-----|---------|
| `1` | Classic HSL (default) |
| `2` | Neon |
| `3` | Fire |
| `4` | Ocean |
| `5` | Acid |
| `6` | Twilight |
| `7` | Rainbow Stripe |

### Color Tweaking

| Key | Action |
|-----|--------|
| `Q` / `A` | Shift hue offset +/- |
| `W` / `S` | Increase / decrease color frequency |
| `E` / `D` | Increase / decrease saturation (palette 1 only) |
| `F` / `G` | Increase / decrease lightness (palette 1 only) |
| `C` | Reset all color parameters to defaults |

### Color Cycling Animation

| Key | Action |
|-----|--------|
| `T` | Toggle color cycling on/off |
| `Z` / `X` | Speed up / slow down cycling |
