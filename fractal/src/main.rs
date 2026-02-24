mod color;
mod renderer;
use renderer::{RenderParams, render_to_rgb};

const WIDTH: u32 = 1024;
const HEIGHT: u32 = 1024;
const MAX_ITER: u32 = 1000;
const NB_SAMPLES: u32 = 50;
const CENTER_X: f32 = -0.5;
const CENTER_Y: f32 = 0.0;
const SIZE: f32 = 3.5;

fn main() {
    println!("Rendering {WIDTH}x{HEIGHT} Mandelbrot on GPU...");
    let pixels = render_to_rgb(RenderParams {
        width: WIDTH,
        height: HEIGHT,
        max_iter: MAX_ITER,
        nb_samples: NB_SAMPLES,
        center_x: CENTER_X,
        center_y: CENTER_Y,
        size: SIZE,
        _pad: 0,
    });
    image::save_buffer("fractal.png", &pixels, WIDTH, HEIGHT, image::ColorType::Rgb8).unwrap();
    println!("Saved fractal.png");
}
