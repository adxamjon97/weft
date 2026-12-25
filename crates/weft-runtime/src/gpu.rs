//! GPU presentation (feature `gpu`): the UI, drawn by the GPU itself (`gpu_ui.rs`) or painted by the
//! CPU and uploaded, together with `Shader` elements (WGSL) and `Viewport3D` elements (your Rust +
//! wgpu code) in their rectangles.

use crate::damage::Frame;
use crate::gpu_ui::Scene;
use crate::ui::Ui;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

pub use wgpu;
use winit::window::Window;

use crate::node::{NodeRc, Rect};

/// What a `Viewport3D` renderer gets each frame.
pub struct Frame3D<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub encoder: &'a mut wgpu::CommandEncoder,
    pub target: &'a wgpu::TextureView,
    pub format: wgpu::TextureFormat,
    /// Area of the element in device pixels: x, y, width, height.
    pub viewport: [f32; 4],
    /// Seconds since the window opened.
    pub time: f32,
}

impl Frame3D<'_> {
    /// A render pass limited to the element's rectangle (keeps what is already drawn).
    pub fn begin_pass(&mut self) -> wgpu::RenderPass<'_> {
        let [x, y, w, h] = self.viewport;
        let mut pass = self.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("weft viewport3d"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: self.target,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_viewport(x, y, w, h, 0.0, 1.0);
        pass.set_scissor_rect(x as u32, y as u32, w as u32, h as u32);
        pass
    }
}

/// Your 3D/game code for a `Viewport3D { renderer: "name" }`.
pub trait Renderer3D {
    fn render(&mut self, frame: &mut Frame3D);
}

thread_local! {
    static RENDERERS: RefCell<HashMap<String, Box<dyn Renderer3D>>> = RefCell::new(HashMap::new());
}

/// Register the renderer used by `Viewport3D { renderer: "<name>" }`.
pub fn register_renderer(name: &str, r: impl Renderer3D + 'static) {
    RENDERERS.with(|m| m.borrow_mut().insert(name.to_string(), Box::new(r)));
}

/// Wraps the user's `fn shade(in: ShadeIn) -> vec4<f32>`.
const SHADER_PRELUDE: &str = r#"
struct U { size: vec2<f32>, time: f32, pad: f32, params: vec4<f32> };
/// uv: 0..1 inside the element (y down); size: pixels; time: seconds; params: p1..p4.
struct ShadeIn { uv: vec2<f32>, size: vec2<f32>, time: f32, params: vec4<f32> };
@group(0) @binding(0) var<uniform> u: U;
struct V { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: V; o.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0); o.uv = vec2<f32>(p.x, 1.0 - p.y); return o;
}
@fragment fn fs(v: V) -> @location(0) vec4<f32> {
    var i: ShadeIn; i.uv = v.uv; i.size = u.size; i.time = u.time; i.params = u.params; return shade(i);
}
"#;

struct ShaderProgram {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

/// Draws `Shader` and `Viewport3D`.
struct Elements {
    device: wgpu::Device,
    queue: wgpu::Queue,
    format: wgpu::TextureFormat,
    shaders: HashMap<String, Result<ShaderProgram, String>>,
    uniforms: HashMap<usize, (wgpu::Buffer, wgpu::BindGroup, String)>,
    start: std::time::Instant,
}

pub struct Gpu {
    /// The window; `None` when drawing into pictures only.
    surface: Option<(wgpu::Surface<'static>, wgpu::SurfaceConfiguration)>,
    /// Of the window, without conversion to sRGB.
    ui_format: wgpu::TextureFormat,
    scene: Scene,
    elements: Elements,
    /// The GPU draws the whole UI, not only the GPU elements.
    whole: bool,
}

impl Gpu {
    /// Create a GPU surface for `window`; `None` if no usable adapter (the caller falls back to CPU).
    pub fn new(window: Arc<Window>) -> Option<Gpu> {
        let instance = wgpu::Instance::default();
        let surface = instance.create_surface(window.clone()).ok()?;
        let adapter = find_adapter(&instance, Some(&surface))?;
        let caps = surface.get_capabilities(&adapter);
        // The UI is mixed without sRGB conversion, GPU elements with it, so the window is seen as
        // both. Where that cannot be, GPU elements get a texture of their own.
        let both = adapter.get_downlevel_capabilities().flags.contains(wgpu::DownlevelFlags::SURFACE_VIEW_FORMATS);
        let srgb = caps.formats.iter().copied().find(|f| both && *f != f.remove_srgb_suffix());
        let plain = [wgpu::TextureFormat::Bgra8Unorm, wgpu::TextureFormat::Rgba8Unorm];
        let plain = plain.into_iter().find(|f| caps.formats.contains(f));
        let format = srgb.or(plain).unwrap_or(*caps.formats.first()?);
        let ui_format = format.remove_srgb_suffix();
        let size = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0],
            view_formats: if format == ui_format { vec![] } else { vec![ui_format] },
            color_space: Default::default(),
        };
        // Without a graphics card, painting only what changed is faster.
        let software = adapter.get_info().device_type == wgpu::DeviceType::Cpu;
        let whole = match std::env::var("WEFT_GPU").as_deref() {
            Ok("ui") => true,
            Ok("elements") => false,
            _ => !software,
        };
        let gpu = Gpu::with(&adapter, ui_format, srgb, whole)?;
        surface.configure(&gpu.elements.device, &config);
        Some(Gpu { surface: Some((surface, config)), ..gpu })
    }

    /// Without a window, for `snapshot`. `whole`: the GPU draws the UI, not only the GPU elements.
    pub fn headless(whole: bool) -> Option<Gpu> {
        let adapter = find_adapter(&wgpu::Instance::default(), None)?;
        Gpu::with(&adapter, wgpu::TextureFormat::Rgba8Unorm, Some(wgpu::TextureFormat::Rgba8UnormSrgb), whole)
    }

    /// `direct`: the format in which GPU elements see the window, if they can.
    fn with(
        adapter: &wgpu::Adapter,
        ui_format: wgpu::TextureFormat,
        direct: Option<wgpu::TextureFormat>,
        whole: bool,
    ) -> Option<Gpu> {
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()?;
        let format = direct.unwrap_or(wgpu::TextureFormat::Rgba8UnormSrgb);
        Some(Gpu {
            surface: None,
            ui_format,
            scene: Scene::new(&device, &queue, ui_format, format, direct.is_some()),
            elements: Elements {
                device,
                queue,
                format,
                shaders: HashMap::new(),
                uniforms: HashMap::new(),
                start: std::time::Instant::now(),
            },
            whole,
        })
    }

    /// Drop per-element GPU state (after a hot reload replaced the tree).
    pub fn forget_nodes(&mut self) {
        self.elements.uniforms.clear();
        self.scene.forget_pictures();
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        let Some((surface, config)) = &mut self.surface else { return };
        if w == 0 || h == 0 || (w == config.width && h == config.height) {
            return;
        }
        (config.width, config.height) = (w, h);
        surface.configure(&self.elements.device, config);
    }

    /// Lay out `ui` and take in how it looks now. `frame` keeps the picture if the CPU paints it.
    pub fn update(&mut self, ui: &mut Ui, frame: &mut Frame, (w, h): (u32, u32), scale: f32) {
        if self.whole {
            ui.update();
            return self.scene.record(&ui.root, (w, h), scale);
        }
        let changed = ui.render_changes(frame, w, h, scale);
        if let Some(pm) = frame.pixmap() {
            self.scene.record_cpu(pm, &changed, &gpu_nodes(&ui.root), scale);
        }
    }

    /// A GPU element on screen needs a new frame all the time.
    pub fn animated(&self) -> bool {
        self.scene.elements().any(|n| n.kind() == "Viewport3D" || n.get("animate").as_bool())
    }

    /// Draw a frame: what the last `update` took in, with GPU elements as they are now.
    pub fn frame(&mut self) {
        let Some((surface, config)) = &self.surface else { return };
        let frame = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            _ => {
                surface.configure(&self.elements.device, config);
                return;
            }
        };
        let commands = self.draw(&frame.texture);
        self.elements.queue.submit([commands]);
        self.elements.queue.present(frame);
    }

    fn draw(&mut self, target: &wgpu::Texture) -> wgpu::CommandBuffer {
        let view =
            |format| target.create_view(&wgpu::TextureViewDescriptor { format: Some(format), ..Default::default() });
        let (ui, window) = (view(self.ui_format), view(target.format()));
        let e = &mut self.elements;
        let mut enc = e.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("weft") });
        let time = e.start.elapsed().as_secs_f32();
        self.scene.draw(&mut enc, &ui, |enc, n, layer, at| e.draw(enc, layer.unwrap_or(&window), n, at, time));
        enc.finish()
    }

    /// Lay out `ui` and draw it into a picture, as `Ui::snapshot` does without the GPU.
    pub fn snapshot(&mut self, ui: &mut Ui, scale: f32) -> Option<tiny_skia::Pixmap> {
        let mut pm = tiny_skia::Pixmap::new((ui.width * scale).ceil() as u32, (ui.height * scale).ceil() as u32)?;
        let (w, h) = (pm.width(), pm.height());
        self.prepare(&gpu_nodes(&ui.root));
        self.update(ui, &mut Frame::default(), (w, h), scale);
        let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        let device = self.elements.device.clone();
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("weft snapshot"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.elements.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[self.ui_format],
            texture_binding_view_dimension: None,
        });
        let commands = self.draw(&target);
        // Rows in a buffer start at multiples of 256 bytes.
        let stride = (4 * w).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let out = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("weft snapshot"),
            size: stride as u64 * h as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = device.create_command_encoder(&Default::default());
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: None };
        enc.copy_texture_to_buffer(target.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &out, layout }, size);
        self.elements.queue.submit([commands, enc.finish()]);
        out.map_async(wgpu::MapMode::Read, .., |_| {});
        device.poll(wgpu::PollType::wait_indefinitely()).ok()?;
        let rows = out.get_mapped_range(..).ok()?;
        for (to, from) in pm.data_mut().chunks_exact_mut(4 * w as usize).zip(rows.chunks_exact(stride as usize)) {
            to.copy_from_slice(&from[..4 * w as usize]);
        }
        Some(pm)
    }

    /// Compile every shader in the tree that is not compiled yet. Returns true when a new error
    /// appeared (the UI must be painted again to show it in place of the shader).
    pub fn prepare(&mut self, gpu_nodes: &[(NodeRc, Rect)]) -> bool {
        self.elements.prepare(gpu_nodes)
    }
}

fn find_adapter(instance: &wgpu::Instance, surface: Option<&wgpu::Surface>) -> Option<wgpu::Adapter> {
    let options = wgpu::RequestAdapterOptions { compatible_surface: surface, ..Default::default() };
    pollster::block_on(instance.request_adapter(&options)).ok()
}

impl Elements {
    /// Draw the element `n` at `vp` (x, y, width, height) of `view`.
    fn draw(&mut self, enc: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, n: &NodeRc, vp: [f32; 4], time: f32) {
        if n.kind() == "Shader" {
            return self.draw_shader(enc, view, n, vp, time);
        }
        let name = n.text("renderer");
        RENDERERS.with(|m| {
            if let Some(rd) = m.borrow_mut().get_mut(&name) {
                rd.render(&mut Frame3D {
                    device: &self.device,
                    queue: &self.queue,
                    encoder: enc,
                    target: view,
                    format: self.format,
                    viewport: vp,
                    time,
                });
            }
        });
    }

    fn draw_shader(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        n: &NodeRc,
        vp: [f32; 4],
        time: f32,
    ) {
        let src = n.text("source");
        let Some(Ok(prog)) = self.shaders.get(&src) else { return };
        let key = std::rc::Rc::as_ptr(n) as usize;
        let need_new = self.uniforms.get(&key).is_none_or(|(_, _, s)| *s != src);
        if need_new {
            let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("weft shader uniforms"),
                size: 32,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &prog.layout,
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() }],
            });
            self.uniforms.insert(key, (buf, bg, src.clone()));
        }
        let (buf, bg, _) = &self.uniforms[&key];
        let data: [f32; 8] = [vp[2], vp[3], time, 0.0, n.real("p1"), n.real("p2"), n.real("p3"), n.real("p4")];
        let bytes: Vec<u8> = data.iter().flat_map(|f| f.to_le_bytes()).collect();
        self.queue.write_buffer(buf, 0, &bytes);
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("weft shader"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_viewport(vp[0], vp[1], vp[2], vp[3], 0.0, 1.0);
        pass.set_scissor_rect(vp[0] as u32, vp[1] as u32, vp[2] as u32, vp[3] as u32);
        pass.set_pipeline(&prog.pipeline);
        pass.set_bind_group(0, bg, &[]);
        pass.draw(0..3, 0..1);
    }

    fn prepare(&mut self, gpu_nodes: &[(NodeRc, Rect)]) -> bool {
        let mut new_error = false;
        for (n, _) in gpu_nodes {
            if n.kind() != "Shader" {
                continue;
            }
            let src = n.text("source");
            if self.shaders.contains_key(&src) {
                continue;
            }
            let prog = self.compile_shader(&src);
            if let Err(e) = &prog {
                eprintln!("[weft] shader error: {e}");
                crate::paint::SHADER_ERRORS.with(|m| m.borrow_mut().insert(src.clone(), e.clone()));
                new_error = true;
            }
            self.shaders.insert(src, prog);
        }
        new_error
    }

    fn compile_shader(&self, user: &str) -> Result<ShaderProgram, String> {
        let code = format!("{SHADER_PRELUDE}\n{user}");
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = self.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("weft user shader"),
            source: wgpu::ShaderSource::Wgsl(code.into()),
        });
        let layout = self.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let pipeline = pipeline(
            &self.device,
            &module,
            "fs",
            &[&layout],
            self.format,
            wgpu::BlendState::ALPHA_BLENDING,
            "weft user shader",
        );
        if let Some(e) = pollster::block_on(scope.pop()) {
            // Point at the line in the user's shader (the prelude and a newline come first).
            let skip = SHADER_PRELUDE.lines().count() as u32 + 1;
            let info = pollster::block_on(module.get_compilation_info());
            let first = info.messages.iter().find(|m| m.message_type == wgpu::CompilationMessageType::Error);
            let Some(m) = first else { return Err(e.to_string()) };
            // naga's text: "\nShader '...' parsing error: <what>\n   ┌─ ..."; keep <what>.
            let what = m
                .message
                .lines()
                .find(|l| !l.trim().is_empty())
                .map(|l| l.rsplit_once("error: ").map_or(l, |(_, w)| w).trim().to_string())
                .unwrap_or_default();
            return Err(match m.location {
                Some(loc) if loc.line_number > skip => {
                    let line = loc.line_number - skip;
                    let text = user.lines().nth(line as usize - 1).unwrap_or("").trim();
                    format!("line {line}: {what}\n    {text}")
                }
                _ if what.contains("`shade`") => "the shader must define `fn shade(in: ShadeIn) -> vec4<f32>`".into(),
                _ => what,
            });
        }
        Ok(ShaderProgram { pipeline, layout })
    }
}

pub(crate) fn pipeline(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    fragment: &str,
    groups: &[&wgpu::BindGroupLayout],
    format: wgpu::TextureFormat,
    blend: wgpu::BlendState,
    label: &str,
) -> wgpu::RenderPipeline {
    let groups: Vec<_> = groups.iter().map(|g| Some(*g)).collect();
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &groups,
        ..Default::default()
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fragment),
            targets: &[Some(wgpu::ColorTargetState { format, blend: Some(blend), write_mask: wgpu::ColorWrites::ALL })],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

/// Visible GPU elements and their rectangles, in paint order.
pub fn gpu_nodes(root: &NodeRc) -> Vec<(NodeRc, Rect)> {
    let mut out = Vec::new();
    root.walk_kinds(&["Shader", "Viewport3D"], &mut |n| out.push((n.clone(), n.geom.get())));
    out
}
