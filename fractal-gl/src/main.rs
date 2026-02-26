use gl::types::*;
use glutin::event::{
    ElementState, Event, MouseButton, MouseScrollDelta, VirtualKeyCode, WindowEvent,
};
use glutin::event_loop::{ControlFlow, EventLoop};
use glutin::window::{Fullscreen, WindowBuilder};
use std::ffi::CString;
use std::mem;
use std::os::raw::c_void;
use std::time::Instant;

fn compile_shader(source: &str, shader_type: GLenum) -> GLuint {
    let shader = unsafe { gl::CreateShader(shader_type) };
    let c_str = CString::new(source.as_bytes()).unwrap();
    unsafe {
        gl::ShaderSource(shader, 1, &c_str.as_ptr(), std::ptr::null());
        gl::CompileShader(shader);
    }
    let mut success = i32::from(gl::FALSE);
    unsafe { gl::GetShaderiv(shader, gl::COMPILE_STATUS, &mut success) };
    if success != i32::from(gl::TRUE) {
        let mut len = 0;
        unsafe { gl::GetShaderiv(shader, gl::INFO_LOG_LENGTH, &mut len) };
        let error = create_whitespace_cstring_with_len(len as usize);
        unsafe {
            gl::GetShaderInfoLog(shader, len, std::ptr::null_mut(), error.as_ptr() as *mut GLchar);
        }
        panic!("Failed to compile shader: {}", error.to_string_lossy());
    }
    shader
}

fn link_program(vertex_shader: GLuint, fragment_shader: GLuint) -> GLuint {
    let program = unsafe { gl::CreateProgram() };
    unsafe {
        gl::AttachShader(program, vertex_shader);
        gl::AttachShader(program, fragment_shader);
        gl::LinkProgram(program);
        gl::DeleteShader(vertex_shader);
        gl::DeleteShader(fragment_shader);
    }
    let mut success = i32::from(gl::FALSE);
    unsafe { gl::GetProgramiv(program, gl::LINK_STATUS, &mut success) };
    if success != i32::from(gl::TRUE) {
        let mut len: GLint = 0;
        unsafe { gl::GetProgramiv(program, gl::INFO_LOG_LENGTH, &mut len) };
        let error = create_whitespace_cstring_with_len(len as usize);
        unsafe {
            gl::GetProgramInfoLog(program, len, std::ptr::null_mut(), error.as_ptr() as *mut GLchar);
        }
        panic!("Failed to link program: {}", error.to_string_lossy());
    }
    program
}

fn create_whitespace_cstring_with_len(len: usize) -> CString {
    let mut buffer: Vec<u8> = Vec::with_capacity(len + 1);
    buffer.extend([b' '].iter().cycle().take(len));
    unsafe { CString::from_vec_unchecked(buffer) }
}

fn df(x: f64) -> (f32, f32) {
    let hi = x as f32;
    let lo = (x - hi as f64) as f32;
    (hi, lo)
}

fn main() {
    const WIDTH: u32 = 800;
    const HEIGHT: u32 = 600;

    let event_loop = EventLoop::new();
    let window_builder = WindowBuilder::new()
        .with_title("Mandelbrot Set")
        .with_inner_size(glutin::dpi::PhysicalSize::new(WIDTH, HEIGHT));
    let context = unsafe {
        let windowed_context = glutin::ContextBuilder::new()
            .with_vsync(true)
            .with_gl(glutin::GlRequest::Specific(glutin::Api::OpenGl, (4, 0)))
            .with_gl_profile(glutin::GlProfile::Core)
            .build_windowed(window_builder, &event_loop)
            .unwrap();
        let context = windowed_context.make_current().expect("Failed to make context current");
        gl::load_with(|symbol| context.get_proc_address(symbol) as *const _);
        context
    };

    let vertex_shader_source = r#"
        #version 400 core
        layout (location = 0) in vec2 position;
        out vec2 tex_coords;
        void main() {
            gl_Position = vec4(position, 0.0, 1.0);
            tex_coords = (position + 1.0) / 2.0;
        }
    "#;

    let fragment_shader_source = r#"
        #version 400 core
        in vec2 tex_coords;
        out vec4 frag_color;
        uniform vec2 center_x;
        uniform vec2 center_y;
        uniform vec2 zoom;
        uniform float aspect;
        uniform int max_iter;
        uniform int palette;
        uniform float hue_offset;
        uniform float color_freq;
        uniform float u_saturation;
        uniform float u_lightness;
        uniform float time;

        float hue_to_rgb(float p, float q, float t) {
            if (t < 0.0) t += 1.0;
            if (t > 1.0) t -= 1.0;
            if (t < 1.0/6.0) return p + (q - p) * 6.0 * t;
            if (t < 0.5)     return q;
            if (t < 2.0/3.0) return p + (q - p) * (2.0/3.0 - t) * 6.0;
            return p;
        }

        vec3 hsl_to_rgb(float h, float s, float l) {
            if (s == 0.0) return vec3(l, l, l);
            float q = l < 0.5 ? l * (1.0 + s) : l + s - l * s;
            float p = 2.0 * l - q;
            return vec3(
                hue_to_rgb(p, q, h + 1.0/3.0),
                hue_to_rgb(p, q, h),
                hue_to_rgb(p, q, h - 1.0/3.0)
            );
        }

        vec3 cosine_palette(float t, vec3 a, vec3 b, vec3 c, vec3 d) {
            return a + b * cos(6.28318 * (c * t + d));
        }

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
            float smooth_n = float(n) + 1.0 - log(log(length(vec2(x.x, y.x))))/log(2.0);
            float t = smooth_n / float(max_iter);
            t = fract(t * color_freq + hue_offset + time);
            vec3 col;
            if (palette == 0) {
                col = hsl_to_rgb(t, u_saturation, u_lightness);
            } else if (palette == 1) {
                col = cosine_palette(t, vec3(0.5), vec3(0.5), vec3(1.0), vec3(0.0, 0.33, 0.67));
            } else if (palette == 2) {
                col = cosine_palette(t, vec3(0.5,0.5,0.5), vec3(0.5,0.5,0.5), vec3(1.0,1.0,1.0), vec3(0.0,0.10,0.20));
            } else if (palette == 3) {
                col = cosine_palette(t, vec3(0.5,0.5,0.5), vec3(0.5,0.5,0.5), vec3(1.0,1.0,1.0), vec3(0.30,0.20,0.20));
            } else if (palette == 4) {
                col = cosine_palette(t, vec3(0.5,0.5,0.5), vec3(0.5,0.5,0.5), vec3(2.0,1.0,0.0), vec3(0.50,0.20,0.25));
            } else if (palette == 5) {
                col = cosine_palette(t, vec3(0.5,0.5,0.5), vec3(0.5,0.5,0.5), vec3(1.0,0.7,0.4), vec3(0.0,0.15,0.20));
            } else {
                col = cosine_palette(t, vec3(0.5), vec3(0.5), vec3(3.0,3.0,3.0), vec3(0.0,0.33,0.67));
            }
            frag_color = vec4(col, 1.0);
        }
    "#;

    let vertex_shader = compile_shader(vertex_shader_source, gl::VERTEX_SHADER);
    let fragment_shader = compile_shader(fragment_shader_source, gl::FRAGMENT_SHADER);
    let shader_program = link_program(vertex_shader, fragment_shader);

    // Full-screen quad (two triangles)
    let vertices: [f32; 12] = [
        -1.0, -1.0,  1.0, -1.0,  1.0,  1.0,
        -1.0, -1.0,  1.0,  1.0, -1.0,  1.0,
    ];
    let mut vao: GLuint = 0;
    let mut vbo: GLuint = 0;
    unsafe {
        gl::GenVertexArrays(1, &mut vao);
        gl::BindVertexArray(vao);
        gl::GenBuffers(1, &mut vbo);
        gl::BindBuffer(gl::ARRAY_BUFFER, vbo);
        gl::BufferData(
            gl::ARRAY_BUFFER,
            (vertices.len() * mem::size_of::<GLfloat>()) as GLsizeiptr,
            vertices.as_ptr() as *const c_void,
            gl::STATIC_DRAW,
        );
        gl::VertexAttribPointer(
            0, 2, gl::FLOAT, gl::FALSE,
            2 * mem::size_of::<GLfloat>() as GLsizei,
            std::ptr::null(),
        );
        gl::EnableVertexAttribArray(0);
        gl::BindBuffer(gl::ARRAY_BUFFER, 0);
        gl::BindVertexArray(0);
    }

    // Look up uniform locations once, before the event loop
    let loc_center_x = unsafe { gl::GetUniformLocation(shader_program, b"center_x\0".as_ptr() as *const i8) };
    let loc_center_y = unsafe { gl::GetUniformLocation(shader_program, b"center_y\0".as_ptr() as *const i8) };
    let loc_zoom     = unsafe { gl::GetUniformLocation(shader_program, b"zoom\0".as_ptr()     as *const i8) };
    let loc_aspect   = unsafe { gl::GetUniformLocation(shader_program, b"aspect\0".as_ptr()   as *const i8) };
    let loc_max_iter = unsafe { gl::GetUniformLocation(shader_program, b"max_iter\0".as_ptr() as *const i8) };
    let loc_palette     = unsafe { gl::GetUniformLocation(shader_program, b"palette\0".as_ptr()     as *const i8) };
    let loc_hue_offset  = unsafe { gl::GetUniformLocation(shader_program, b"hue_offset\0".as_ptr()  as *const i8) };
    let loc_color_freq  = unsafe { gl::GetUniformLocation(shader_program, b"color_freq\0".as_ptr()  as *const i8) };
    let loc_saturation  = unsafe { gl::GetUniformLocation(shader_program, b"u_saturation\0".as_ptr() as *const i8) };
    let loc_lightness   = unsafe { gl::GetUniformLocation(shader_program, b"u_lightness\0".as_ptr()  as *const i8) };
    let loc_time        = unsafe { gl::GetUniformLocation(shader_program, b"time\0".as_ptr()        as *const i8) };

    let mut saved = false;

    let mut center_x: f64 = -0.5;
    let mut center_y: f64 =  0.0;
    let mut zoom:     f64 =  3.5;
    let mut mouse_pressed  = false;
    let mut last_cursor: (f64, f64) = (0.0, 0.0);
    let mut palette: i32 = 0;
    let mut hue_offset: f32 = 0.0;
    let mut color_freq: f32 = 1.0;
    let mut saturation: f32 = 1.0;
    let mut lightness: f32 = 0.5;
    let mut cycling = false;
    let mut cycle_speed: f32 = 1.0;
    let start_time = Instant::now();
    let mut win_width: u32 = 800;
    let mut win_height: u32 = 600;
    let mut is_fullscreen = false;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Poll;

        match event {
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::CloseRequested => *control_flow = ControlFlow::Exit,
                WindowEvent::Resized(size) => {
                    context.resize(size);
                    win_width = size.width;
                    win_height = size.height;
                    unsafe {
                        gl::Viewport(0, 0, size.width as i32, size.height as i32);
                    }
                }
                WindowEvent::CursorMoved { position, .. } => {
                    if mouse_pressed {
                        let dx = position.x - last_cursor.0;
                        let dy = position.y - last_cursor.1;
                        let aspect = win_width as f64 / win_height as f64;
                        center_x -= (dx / win_width  as f64) * zoom * aspect;
                        center_y += (dy / win_height as f64) * zoom;
                        context.window().request_redraw();
                    }
                    last_cursor = (position.x, position.y);
                }
                WindowEvent::MouseInput { state, button, .. } => {
                    if button == MouseButton::Left {
                        mouse_pressed = state == ElementState::Pressed;
                    }
                }
                WindowEvent::MouseWheel { delta, .. } => {
                    let scroll = match delta {
                        MouseScrollDelta::LineDelta(_, y) => y as f64,
                        MouseScrollDelta::PixelDelta(p)   => p.y * 0.01,
                    };
                    let aspect   = win_width as f64 / win_height as f64;
                    let zoom_old = zoom;
                    zoom        *= if scroll > 0.0 { 0.85_f64 } else { 1.0 / 0.85_f64 };
                    let dz       = zoom_old - zoom;
                    center_x += (last_cursor.0 / win_width  as f64 - 0.5) * aspect * dz;
                    center_y += (0.5 - last_cursor.1 / win_height as f64) * dz;
                    context.window().request_redraw();
                }
                WindowEvent::KeyboardInput { input, .. } => {
                    if input.state == ElementState::Pressed {
                        match input.virtual_keycode {
                            Some(VirtualKeyCode::R) => {
                                center_x = -0.5; center_y = 0.0; zoom = 3.5;
                                context.window().request_redraw();
                            }
                            Some(VirtualKeyCode::P) => {
                                println!("--center-x {:.17} --center-y {:.17} --size {:.17}",
                                    center_x, center_y, zoom);
                                println!("  palette={} hue_offset={:.3} color_freq={:.3} saturation={:.3} lightness={:.3} cycling={} cycle_speed={:.3}",
                                    palette, hue_offset, color_freq, saturation, lightness, cycling, cycle_speed);
                            }
                            Some(VirtualKeyCode::Key1) => { palette = 0; context.window().request_redraw(); }
                            Some(VirtualKeyCode::Key2) => { palette = 1; context.window().request_redraw(); }
                            Some(VirtualKeyCode::Key3) => { palette = 2; context.window().request_redraw(); }
                            Some(VirtualKeyCode::Key4) => { palette = 3; context.window().request_redraw(); }
                            Some(VirtualKeyCode::Key5) => { palette = 4; context.window().request_redraw(); }
                            Some(VirtualKeyCode::Key6) => { palette = 5; context.window().request_redraw(); }
                            Some(VirtualKeyCode::Key7) => { palette = 6; context.window().request_redraw(); }
                            Some(VirtualKeyCode::Q) => { hue_offset += 0.02; context.window().request_redraw(); }
                            Some(VirtualKeyCode::A) => { hue_offset -= 0.02; context.window().request_redraw(); }
                            Some(VirtualKeyCode::W) => { color_freq = (color_freq * 1.1).min(50.0); context.window().request_redraw(); }
                            Some(VirtualKeyCode::S) => { color_freq = (color_freq / 1.1).max(0.1); context.window().request_redraw(); }
                            Some(VirtualKeyCode::E) => { saturation = (saturation + 0.05).min(1.0); context.window().request_redraw(); }
                            Some(VirtualKeyCode::D) => { saturation = (saturation - 0.05).max(0.0); context.window().request_redraw(); }
                            Some(VirtualKeyCode::F) => { lightness = (lightness + 0.05).min(1.0); context.window().request_redraw(); }
                            Some(VirtualKeyCode::G) => { lightness = (lightness - 0.05).max(0.0); context.window().request_redraw(); }
                            Some(VirtualKeyCode::T) => { cycling = !cycling; context.window().request_redraw(); }
                            Some(VirtualKeyCode::Z) => { cycle_speed = (cycle_speed * 1.2).min(10.0); }
                            Some(VirtualKeyCode::X) => { cycle_speed = (cycle_speed / 1.2).max(0.1); }
                            Some(VirtualKeyCode::C) => {
                                palette = 0; hue_offset = 0.0; color_freq = 1.0;
                                saturation = 1.0; lightness = 0.5;
                                cycling = false; cycle_speed = 1.0;
                                context.window().request_redraw();
                            }
                            Some(VirtualKeyCode::F11) => {
                                is_fullscreen = !is_fullscreen;
                                if is_fullscreen {
                                    context.window().set_fullscreen(Some(Fullscreen::Borderless(None)));
                                } else {
                                    context.window().set_fullscreen(None);
                                }
                            }
                            _ => {}
                        }
                    }
                }
                _ => (),
            },
            Event::MainEventsCleared => {
                context.window().request_redraw();
            }
            Event::RedrawRequested(_) => {
                unsafe {
                    gl::ClearColor(0.0, 0.0, 0.0, 1.0);
                    gl::Clear(gl::COLOR_BUFFER_BIT);

                    gl::UseProgram(shader_program);
                    let (hi, lo) = df(center_x); gl::Uniform2f(loc_center_x, hi, lo);
                    let (hi, lo) = df(center_y); gl::Uniform2f(loc_center_y, hi, lo);
                    let (hi, lo) = df(zoom);     gl::Uniform2f(loc_zoom,     hi, lo);
                    gl::Uniform1f(loc_aspect,   win_width as f32 / win_height as f32);
                    gl::Uniform1i(loc_max_iter, 256);
                    gl::Uniform1i(loc_palette,     palette);
                    gl::Uniform1f(loc_hue_offset,  hue_offset);
                    gl::Uniform1f(loc_color_freq,  color_freq);
                    gl::Uniform1f(loc_saturation,  saturation);
                    gl::Uniform1f(loc_lightness,   lightness);
                    let elapsed = if cycling {
                        start_time.elapsed().as_secs_f32() * cycle_speed
                    } else {
                        0.0
                    };
                    gl::Uniform1f(loc_time, elapsed);

                    gl::BindVertexArray(vao);
                    gl::DrawArrays(gl::TRIANGLES, 0, 6);

                    // Save one frame to PNG via ReadPixels (before swap)
                    if !saved {
                        saved = true;
                        let row_size = (WIDTH * 3) as usize;
                        let mut pixels = vec![0u8; (WIDTH * HEIGHT * 3) as usize];
                        gl::ReadPixels(
                            0, 0, WIDTH as i32, HEIGHT as i32,
                            gl::RGB, gl::UNSIGNED_BYTE,
                            pixels.as_mut_ptr() as *mut c_void,
                        );
                        // OpenGL origin is bottom-left; flip vertically for PNG
                        for row in 0..(HEIGHT as usize / 2) {
                            let top = row * row_size;
                            let bot = (HEIGHT as usize - 1 - row) * row_size;
                            for i in 0..row_size {
                                pixels.swap(top + i, bot + i);
                            }
                        }
                        image::save_buffer("mandelbrot.png", &pixels, WIDTH, HEIGHT, image::ColorType::Rgb8)
                            .expect("Failed to save mandelbrot.png");
                        println!("Saved mandelbrot.png");
                    }

                    gl::BindVertexArray(0);
                }
                context.swap_buffers().unwrap();
            }
            Event::LoopDestroyed => unsafe {
                gl::DeleteProgram(shader_program);
                gl::DeleteVertexArrays(1, &vao);
                gl::DeleteBuffers(1, &vbo);
            },
            _ => (),
        }
    });
}
