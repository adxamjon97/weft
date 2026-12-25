//! Viewport3D: your own wgpu drawing inside a Weft layout (a spinning triangle).

use weft::gpu::{Frame3D, Renderer3D, register_renderer};
use weft::wgpu;

weft::weft!(
    Spin,
    r##"
    Window {
        title: "Viewport3D"
        width: 640; height: 420; padding: 12; spacing: 10
        property real speed: 1.0
        Row { spacing: 8; align: center
            Text { text: "Speed {round(speed * 10) / 10}"; font.bold: true }
            Slider { grow: 1; min: 0; max: 5; value <=> speed }
        }
        Rectangle { grow: 1; radius: 8; color: "#111827"; padding: 8
            Viewport3D { id: view; grow: 1; renderer: "spin" }
        }
    }"##
);

const WGSL: &str = r#"
@group(0) @binding(0) var<uniform> angle: vec4<f32>;
struct V { @builtin(position) pos: vec4<f32>, @location(0) color: vec3<f32> };
@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
    let a = angle.x + f32(i) * 2.0943951;
    var o: V;
    o.pos = vec4<f32>(0.7 * cos(a) * angle.y, 0.7 * sin(a), 0.0, 1.0);
    o.color = vec3<f32>(f32(i == 0u), f32(i == 1u), f32(i == 2u));
    return o;
}
@fragment fn fs(v: V) -> @location(0) vec4<f32> { return vec4<f32>(v.color, 1.0); }
"#;

struct Triangle {
    state: Option<(wgpu::RenderPipeline, wgpu::Buffer, wgpu::BindGroup)>,
    ui: Spin,
    angle: f32,
    last: f32,
}

impl Renderer3D for Triangle {
    fn render(&mut self, f: &mut Frame3D) {
        if self.state.is_none() {
            let module = f.device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: None,
                source: wgpu::ShaderSource::Wgsl(WGSL.into()),
            });
            let pipeline = f.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: None,
                layout: None,
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs"),
                    targets: &[Some(f.format.into())],
                    compilation_options: Default::default(),
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            });
            let buf = f.device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bg = f.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &pipeline.get_bind_group_layout(0),
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() }],
            });
            self.state = Some((pipeline, buf, bg));
        }
        // speed comes from the UI (typed getter generated from `property real speed`)
        self.angle += (f.time - self.last) * self.ui.speed() as f32;
        self.last = f.time;
        let aspect = f.viewport[3] / f.viewport[2];
        let (pipeline, buf, bg) = self.state.as_ref().unwrap();
        let data: Vec<u8> = [self.angle, aspect, 0.0, 0.0].iter().flat_map(|v: &f32| v.to_le_bytes()).collect();
        f.queue.write_buffer(buf, 0, &data);
        let mut pass = f.begin_pass();
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, bg, &[]);
        pass.draw(0..3, 0..1);
    }
}

fn main() {
    let ui = Spin::new();
    register_renderer("spin", Triangle { state: None, ui: ui.clone(), angle: 0.0, last: 0.0 });
    ui.run();
}
