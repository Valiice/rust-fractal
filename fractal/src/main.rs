use clap::Parser;
mod color;
mod renderer;
use renderer::{RenderParams, render_to_rgb};

#[derive(Parser, Debug)]
#[command(name = "fractal", about = "GPU Mandelbrot renderer", allow_negative_numbers = true)]
struct Args {
    #[arg(long, default_value_t = 1024)]        width:    u32,
    #[arg(long, default_value_t = 1024)]        height:   u32,
    #[arg(long, default_value_t = 1000)]        max_iter: u32,
    #[arg(long, default_value_t = 50)]          samples:  u32,
    #[arg(long, default_value_t = -0.5)]        center_x: f32,
    #[arg(long, default_value_t = 0.0)]         center_y: f32,
    #[arg(long, default_value_t = 3.5)]         size:     f32,
    #[arg(long, default_value = "fractal.png")] output:   String,
}

fn main() {
    let args = Args::parse();
    println!("Rendering {}x{} Mandelbrot on GPU (cx={}, cy={}, size={})...",
        args.width, args.height, args.center_x, args.center_y, args.size);
    let pixels = render_to_rgb(RenderParams {
        width: args.width, height: args.height,
        max_iter: args.max_iter, nb_samples: args.samples,
        center_x: args.center_x, center_y: args.center_y,
        size: args.size, _pad: 0,
    });
    image::save_buffer(&args.output, &pixels, args.width, args.height,
        image::ColorType::Rgb8).unwrap();
    println!("Saved {}", args.output);
}
