//! Drawing the UI on the GPU (feature `gpu`).
//!
//! `Painter` hands every call to a `Scene` instead of tiny-skia. A call becomes one quad: a rounded
//! box, a border, a line, a gradient, a glyph or a picture, whose shape the shader computes. Clips
//! are in the shader too, so a whole window is usually a single draw. Glyphs are kept in an atlas,
//! pictures (images, SVG drawn once by the CPU, emoji) in textures of their own.
//!
//! Colors are mixed as the CPU does it, without going through linear light.

use crate::damage::Area;
use crate::node::{NodeRc, Rect};
use crate::paint::Painter;
use cosmic_text::{CacheKey, SwashContent};
use std::any::Any;
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use tiny_skia::{Pixmap, PixmapPaint, Transform};

const SHADER: &str = r#"
struct Quad {
    rect: vec4<f32>,  // x, y, width, height in pixels
    shape: vec4<f32>, // box: corner radii; line: its ends; shadow: offset, inside; glyph, picture: place in the texture
    color: u32,       // gradient, shadow: where it is in `data`
    border: f32,      // box: border width, 0 fills; line: width; gradient: number of colors; shadow: blur
    kind: u32,
    clip: u32,        // where it is in `data`, 0: none
};
@group(0) @binding(0) var<storage, read> quads: array<Quad>;
// First the size of the window. A clip: whole pixels it touches (x0 y0 x1 y1), box, radii, outer clip.
@group(0) @binding(1) var<storage, read> data: array<vec4<f32>>;
@group(0) @binding(2) var atlas: texture_2d<f32>;
@group(0) @binding(3) var samp: sampler;
@group(1) @binding(0) var picture: texture_2d<f32>;

struct V { @builtin(position) pos: vec4<f32>, @location(0) @interpolate(flat) quad: u32 };
@vertex fn vs(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> V {
    let q = quads[i];
    var a = floor(q.rect.xy);
    var b = ceil(q.rect.xy + q.rect.zw);
    if q.clip != 0u {
        let c = data[q.clip];
        a = max(a, c.xy);
        b = max(a, min(b, c.zw));
    }
    let p = select(a, b, vec2(v == 1u || v == 2u || v == 4u, v == 2u || v == 4u || v == 5u));
    let n = p / data[0].xy * 2.0 - 1.0;
    return V(vec4(n.x, -n.y, 0.0, 1.0), i);
}

// How much of the pixel around `p` is inside the box.
fn cover(p: vec2<f32>, r: vec4<f32>, radii: vec4<f32>) -> f32 {
    let part = clamp(min(p + 0.5, r.xy + r.zw) - max(p - 0.5, r.xy), vec2(0.0), vec2(1.0));
    let d = p - r.xy - r.zw * 0.5;
    let side = select(radii.xw, radii.yz, d.x > 0.0);
    let radius = select(side.x, side.y, d.y > 0.0);
    let q = abs(d) - r.zw * 0.5 + radius;
    if q.x > 0.0 && q.y > 0.0 {
        return min(part.x * part.y, clamp(radius + 0.5 - length(q), 0.0, 1.0));
    }
    return part.x * part.y;
}

// The integral of a bell curve of width 1 up to `x`.
fn upto(x: f32) -> f32 {
    let v = abs(x) * 0.70710678;
    var d = 1.0 + (0.278393 + (0.230389 + (0.000972 + 0.078108 * v) * v) * v) * v;
    d *= d;
    let half = 0.5 - 0.5 / (d * d);
    return 0.5 + sign(x) * half;
}

// How dark the blurred box is at `p`: exact along x, eight samples along y.
fn shade(p: vec2<f32>, r: vec4<f32>, radii: vec4<f32>, sigma: f32) -> f32 {
    if sigma < 0.2 {
        return cover(p, r, radii);
    }
    let half = r.zw * 0.5;
    let d = p - r.xy - half;
    let from_y = clamp(-3.0 * sigma, d.y - half.y, d.y + half.y);
    let step = (clamp(3.0 * sigma, d.y - half.y, d.y + half.y) - from_y) / 8.0;
    var sum = 0.0;
    for (var i = 0; i < 8; i++) {
        let off = from_y + step * (f32(i) + 0.5);
        let y = d.y - off;
        // The corners cut this row on the left and on the right.
        let c = select(radii.xy, radii.wz, y > 0.0);
        let into = min(vec2(half.y - abs(y)) - c, vec2(0.0));
        let ends = half.x - c + sqrt(max(c * c - into * into, vec2(0.0)));
        let row = upto((d.x + ends.x) / sigma) - upto((d.x - ends.y) / sigma);
        sum += row * exp(-off * off / (2.0 * sigma * sigma));
    }
    return clamp(sum * step / (sigma * 2.50662827), 0.0, 1.0);
}

// Only the picture as it is: what the CPU painted.
@fragment fn copy(v: V) -> @location(0) vec4<f32> {
    return textureLoad(picture, vec2<u32>(v.pos.xy), 0);
}

@fragment fn fs(v: V) -> @location(0) vec4<f32> {
    let q = quads[v.quad];
    let p = v.pos.xy;
    var c = unpack4x8unorm(q.color).wzyx;
    var a = 1.0;
    let uv = q.shape.xy + (p - q.rect.xy) * q.shape.zw / q.rect.zw;
    switch q.kind {
        case 0u: { // box
            a = cover(p, q.rect, q.shape);
            let b = q.border;
            if b > 0.0 && min(q.rect.z, q.rect.w) > 2.0 * b {
                let inner = vec4(q.rect.xy + b, q.rect.zw - 2.0 * b);
                a -= cover(p, inner, max(q.shape - b, vec4(0.0)));
            }
        }
        case 1u: { // line with round ends
            let along = q.shape.zw - q.shape.xy;
            let from_start = p - q.shape.xy;
            let t = clamp(dot(from_start, along) / max(dot(along, along), 1e-6), 0.0, 1.0);
            a = clamp(q.border * 0.5 + 0.5 - length(from_start - along * t), 0.0, min(q.border, 1.0));
        }
        case 2u: { // glyph
            a = textureSampleLevel(atlas, samp, uv / vec2<f32>(textureDimensions(atlas)), 0.0).r;
            a *= cover(p, q.rect, vec4(0.0));
        }
        case 3u: { // gradient
            a = cover(p, q.rect, q.shape);
            let line = data[q.color];
            let last = q.border - 1.0;
            let t = clamp(dot(p - line.xy, line.zw), 0.0, 1.0) * last;
            let i = min(floor(t), last - 1.0);
            let first = q.color + 1u + u32(i);
            c = mix(data[first], data[first + 1u], t - i);
        }
        case 6u: { // shadow of a box: around it, or inside
            c = data[q.color];
            let place = data[q.color + 1u];
            let radii = data[q.color + 2u];
            let inside = cover(p, place, radii);
            a = shade(p, vec4(place.xy + q.shape.xy, place.zw), radii, q.border);
            a = select(select(a, 0.0, inside >= 0.999), (1.0 - a) * inside, q.shape.z > 0.0);
        }
        default: { // picture, or the linear light of a GPU element
            var s = textureSampleLevel(picture, samp, uv, 0.0);
            if q.kind == 5u && s.a > 0.0 {
                let l = clamp(s.rgb / s.a, vec3(0.0), vec3(1.0));
                s = vec4(select(1.055 * pow(l, vec3(1.0 / 2.4)) - 0.055, l * 12.92, l < vec3(0.0031308)) * s.a, s.a);
            }
            a = c.a * cover(p, q.rect, vec4(0.0));
            for (var i = q.clip; i != 0u; i = u32(data[i + 3u].x)) {
                a *= cover(p, data[i + 1u], data[i + 2u]);
            }
            return s * a;
        }
    }
    for (var i = q.clip; i != 0u; i = u32(data[i + 3u].x)) {
        a *= cover(p, data[i + 1u], data[i + 2u]);
    }
    return vec4(c.rgb, 1.0) * c.a * a;
}
"#;

const BOX: u32 = 0;
const LINE: u32 = 1;
const GLYPH: u32 = 2;
const GRADIENT: u32 = 3;
const PICTURE: u32 = 4;
const ELEMENT: u32 = 5;
const SHADOW: u32 = 6;

/// The atlas starts this wide, doubles when it is full, and from `ATLAS_MAX` on is rather emptied.
const ATLAS: u32 = 512;
const ATLAS_MAX: u32 = 2048;
/// Pictures that are not in view are kept up to this many bytes.
const KEEP: usize = 32 << 20;

/// What a picture shows.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Id {
    /// The window as painted by the CPU.
    Window,
    Glyph(CacheKey),
    /// An image or SVG, by a hash.
    Drawn(u64),
    /// A GPU element, by its address.
    Element(usize),
}

/// What to draw, in order.
enum Cmd {
    /// Quads up to `end`, all with the same picture.
    Quads { picture: Option<Id>, end: u32 },
    /// A `Shader` or `Viewport3D` and its place: x, y, width, height in pixels.
    Element(NodeRc, [f32; 4]),
}

#[derive(Clone, Copy)]
struct Glyph {
    /// Relative to the pen.
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    /// Its place in the atlas; `None`: a picture of its own (emoji).
    at: Option<(u32, u32)>,
}

struct Picture {
    texture: wgpu::Texture,
    bind: wgpu::BindGroup,
    /// The frame that used it last.
    used: u64,
    /// Goes away together with what it shows; its address is in the key.
    owner: Option<Weak<dyn Any>>,
}

pub(crate) struct Scene {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    /// Shows the window as painted by the CPU, and whether that is in the scene.
    copy: wgpu::RenderPipeline,
    copying: bool,
    layouts: [wgpu::BindGroupLayout; 2],
    sampler: wgpu::Sampler,
    /// The two lists on the GPU, and what is bound to group 0.
    buffers: [wgpu::Buffer; 2],
    bind: Option<wgpu::BindGroup>,

    quads: Vec<[u32; 12]>,
    data: Vec<[f32; 4]>,
    cmds: Vec<Cmd>,
    /// GPU elements that are first drawn into a picture: seen through, cut or moving.
    layers: Vec<(NodeRc, Id)>,

    atlas: wgpu::Texture,
    glyphs: HashMap<CacheKey, Option<Glyph>>,
    /// Where the next glyph goes, and the height of the row.
    pen: (u32, u32, u32),
    full: bool,
    pictures: HashMap<Id, Picture>,
    /// Bound when there is no picture.
    nothing: wgpu::BindGroup,
    frame: u64,

    /// Of a subtree that slides or scales: factor and offset in pixels, and the clip around it.
    place: (f32, f32, f32),
    outer: u32,
    /// The format GPU elements are drawn in, and whether they can go straight into the window.
    format: wgpu::TextureFormat,
    direct: bool,
}

fn texture(device: &wgpu::Device, (w, h): (u32, u32), format: wgpu::TextureFormat) -> wgpu::Texture {
    use wgpu::TextureUsages as U;
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("weft ui"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: U::TEXTURE_BINDING
            | U::COPY_DST
            | if format != format.remove_srgb_suffix() { U::RENDER_ATTACHMENT } else { U::empty() },
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("weft ui"),
        size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn bind_picture(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, t: &wgpu::Texture) -> wgpu::BindGroup {
    let view = t.create_view(&Default::default());
    let resource = wgpu::BindingResource::TextureView(&view);
    let entries = &[wgpu::BindGroupEntry { binding: 0, resource }];
    device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout, entries })
}

/// Write rows of `stride` bytes into the part `a` of `t`.
fn write(queue: &wgpu::Queue, t: &wgpu::Texture, a: Area, bytes: &[u8], offset: u64, stride: u32) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: t,
            mip_level: 0,
            origin: wgpu::Origin3d { x: a.x0 as u32, y: a.y0 as u32, z: 0 },
            aspect: wgpu::TextureAspect::All,
        },
        bytes,
        wgpu::TexelCopyBufferLayout { offset, bytes_per_row: Some(stride), rows_per_image: None },
        wgpu::Extent3d { width: (a.x1 - a.x0) as u32, height: (a.y1 - a.y0) as u32, depth_or_array_layers: 1 },
    );
}

impl Scene {
    /// `format`: of the window, without sRGB conversion.
    pub(crate) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        window: wgpu::TextureFormat,
        format: wgpu::TextureFormat,
        direct: bool,
    ) -> Scene {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("weft ui"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let list = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let picture = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let sampler = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let layout = |types: &[wgpu::BindingType]| {
            let entry = |(i, ty): (usize, &wgpu::BindingType)| wgpu::BindGroupLayoutEntry {
                binding: i as u32,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: *ty,
                count: None,
            };
            let entries: Vec<_> = types.iter().enumerate().map(entry).collect();
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &entries })
        };
        let layouts = [layout(&[list, list, picture, sampler]), layout(&[picture])];
        let blend = wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING;
        let pipeline = |fs| {
            let groups = [&layouts[0], &layouts[1]];
            crate::gpu::pipeline(device, &module, fs, &groups, window, blend, "weft ui")
        };
        let nothing = texture(device, (1, 1), wgpu::TextureFormat::Rgba8Unorm);
        Scene {
            nothing: bind_picture(device, &layouts[1], &nothing),
            pipeline: pipeline("fs"),
            copy: pipeline("copy"),
            copying: false,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            buffers: [buffer(device, 4096), buffer(device, 4096)],
            bind: None,
            layouts,
            quads: Vec::new(),
            data: Vec::new(),
            cmds: Vec::new(),
            layers: Vec::new(),
            atlas: texture(device, (ATLAS, ATLAS), wgpu::TextureFormat::R8Unorm),
            glyphs: HashMap::new(),
            pen: (0, 0, 0),
            full: false,
            pictures: HashMap::new(),
            frame: 0,
            place: (1.0, 0.0, 0.0),
            outer: 0,
            format,
            direct,
            device: device.clone(),
            queue: queue.clone(),
        }
    }

    /// Forget pictures: another tree may show other files under the same names.
    pub(crate) fn forget_pictures(&mut self) {
        self.pictures.clear();
        self.glyphs.retain(|_, g| g.as_ref().is_none_or(|g| g.at.is_some()));
    }

    /// Write down the drawing of a laid-out tree.
    pub(crate) fn record(&mut self, root: &NodeRc, (w, h): (u32, u32), scale: f32) {
        // Every attempt must see the same moment of every animation.
        crate::node::with_frame_clock(|| {
            let mut emptied = self.glyphs.is_empty();
            loop {
                self.begin(w, h);
                crate::paint::paint_scene(root, self, Area { x0: 0, y0: 0, x1: w as i32, y1: h as i32 }, scale);
                if !self.full {
                    break;
                }
                // Glyphs did not fit. Start the atlas afresh, bigger if this one is too small.
                let (now, most) = (self.atlas.width(), self.device.limits().max_texture_dimension_2d);
                if now < ATLAS_MAX || emptied {
                    if now >= most {
                        break;
                    }
                    let size = (now * 2).min(most);
                    self.atlas = texture(&self.device, (size, size), wgpu::TextureFormat::R8Unorm);
                    self.bind = None;
                }
                self.glyphs.retain(|_, g| g.as_ref().is_some_and(|g| g.at.is_none()));
                (self.pen, self.full, emptied) = ((0, 0, 0), false, true);
            }
        });
        self.finish();
    }

    /// Show the picture painted by the CPU, of which `changed` is new, and the GPU elements on top.
    pub(crate) fn record_cpu(&mut self, pm: &Pixmap, changed: &[Area], elements: &[(NodeRc, Rect)], scale: f32) {
        let (w, h) = (pm.width(), pm.height());
        self.begin(w, h);
        self.copying = true;
        let same = self.pictures.get(&Id::Window).is_some_and(|p| (p.texture.width(), p.texture.height()) == (w, h));
        if !same {
            self.add_picture(Id::Window, None, pm);
        }
        let texture = &self.pictures[&Id::Window].texture;
        for a in changed.iter().filter(|_| same) {
            write(&self.queue, texture, *a, pm.data(), 4 * (a.y0 as u64 * w as u64 + a.x0 as u64), 4 * w);
        }
        self.quad([0.0, 0.0, w as f32, h as f32], [0.0, 0.0, 1.0, 1.0], 255, 0.0, PICTURE, 0, Some(Id::Window));
        for (n, r) in elements {
            self.element(n, [r.x, r.y, r.w, r.h].map(|v| v * scale), 1.0, 0);
        }
        self.finish();
    }

    fn begin(&mut self, w: u32, h: u32) {
        self.frame += 1;
        self.copying = false;
        self.quads.clear();
        self.data.clear();
        self.data.push([w as f32, h as f32, 0.0, 0.0]);
        self.cmds.clear();
        self.layers.clear();
    }

    /// Send the lists to the GPU and drop pictures that are no longer needed.
    fn finish(&mut self) {
        let lists: [&[u8]; 2] = [bytemuck::cast_slice(&self.quads), bytemuck::cast_slice(&self.data)];
        for (b, list) in self.buffers.iter_mut().zip(lists) {
            if b.size() < list.len() as u64 {
                *b = buffer(&self.device, (list.len() as u64).next_power_of_two());
                self.bind = None;
            }
            self.queue.write_buffer(b, 0, list);
        }
        self.bind.get_or_insert_with(|| {
            let atlas = self.atlas.create_view(&Default::default());
            let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &self.layouts[0],
                entries: &[
                    entry(0, self.buffers[0].as_entire_binding()),
                    entry(1, self.buffers[1].as_entire_binding()),
                    entry(2, wgpu::BindingResource::TextureView(&atlas)),
                    entry(3, wgpu::BindingResource::Sampler(&self.sampler)),
                ],
            })
        });
        let size = |t: &wgpu::Texture| 4 * t.width() as usize * t.height() as usize;
        let over = self.pictures.values().map(|p| size(&p.texture)).sum::<usize>() > KEEP;
        let (frame, count) = (self.frame, self.pictures.len());
        self.pictures.retain(|_, p| p.used == frame || !over && p.owner.as_ref().is_none_or(|o| o.strong_count() > 0));
        if self.pictures.len() < count {
            let there = |k| self.pictures.contains_key(&Id::Glyph(k));
            self.glyphs.retain(|k, g| g.as_ref().is_none_or(|g| g.at.is_some()) || there(*k));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn quad(&mut self, r: [f32; 4], shape: [f32; 4], color: u32, border: f32, kind: u32, clip: u32, pic: Option<Id>) {
        let [a, b, c, d] = r.map(f32::to_bits);
        let [e, f, g, h] = shape.map(f32::to_bits);
        self.quads.push([a, b, c, d, e, f, g, h, color, border.to_bits(), kind, clip]);
        let count = self.quads.len() as u32;
        if let Some(Cmd::Quads { picture, end }) = self.cmds.last_mut()
            && (pic.is_none() || picture.is_none() || *picture == pic)
        {
            *picture = picture.or(pic);
            *end = count;
            return;
        }
        self.cmds.push(Cmd::Quads { picture: pic, end: count });
    }

    /// Where a rectangle in pixels is after the slide and scale in effect.
    fn moved(&self, [x, y, w, h]: [f32; 4]) -> [f32; 4] {
        let (k, dx, dy) = self.place;
        [x * k + dx, y * k + dy, w * k, h * k]
    }

    /// Add a clip within the clip `parent`; returns its number.
    fn clip(&mut self, r: [f32; 4], radii: [f32; 4], parent: u32) -> u32 {
        let at = self.data.len() as u32;
        let size = self.data[0];
        let p = if parent == 0 { [0.0, 0.0, size[0], size[1]] } else { self.data[parent as usize] };
        let (x1, y1) = ((r[0] + r[2]).ceil(), (r[1] + r[3]).ceil());
        let bounds = [r[0].floor().max(p[0]), r[1].floor().max(p[1]), x1.min(p[2]), y1.min(p[3])];
        self.data.extend([bounds, r, radii, [parent as f32, 0.0, 0.0, 0.0]]);
        at
    }

    fn add_picture(&mut self, key: Id, owner: Option<Weak<dyn Any>>, pm: &Pixmap) {
        let most = self.device.limits().max_texture_dimension_2d;
        let long = pm.width().max(pm.height());
        if long > most {
            // Bigger than a texture can be.
            let k = most as f32 / long as f32;
            let part = |v: u32| ((v as f32 * k) as u32).clamp(1, most);
            let Some(mut small) = Pixmap::new(part(pm.width()), part(pm.height())) else { return };
            let how = PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() };
            small.draw_pixmap(0, 0, pm.as_ref(), &how, Transform::from_scale(k, k), None);
            return self.add_picture(key, owner, &small);
        }
        let t = self.new_picture(key, owner, (pm.width(), pm.height()), wgpu::TextureFormat::Rgba8Unorm);
        let all = Area { x0: 0, y0: 0, x1: pm.width() as i32, y1: pm.height() as i32 };
        write(&self.queue, &t, all, pm.data(), 0, 4 * pm.width());
    }

    fn new_picture(
        &mut self,
        key: Id,
        owner: Option<Weak<dyn Any>>,
        size: (u32, u32),
        format: wgpu::TextureFormat,
    ) -> wgpu::Texture {
        let texture = texture(&self.device, size, format);
        let bind = bind_picture(&self.device, &self.layouts[1], &texture);
        self.pictures.insert(key, Picture { texture: texture.clone(), bind, used: self.frame, owner });
        texture
    }

    /// Draw the picture `key` into `r` (pixels, already moved).
    fn picture(&mut self, key: Id, r: [f32; 4], opacity: f32, kind: u32, clip: u32) {
        if let Some(p) = self.pictures.get_mut(&key) {
            p.used = self.frame;
            let alpha = (opacity * 255.0).round().clamp(0.0, 255.0) as u32;
            self.quad(r, [0.0, 0.0, 1.0, 1.0], alpha, 0.0, kind, clip, Some(key));
        }
    }

    /// A `Shader` or `Viewport3D` at `r` (pixels, already moved).
    fn element(&mut self, n: &NodeRc, r: [f32; 4], opacity: f32, clip: u32) {
        let [x, y, w, h] = r;
        if w < 1.0 || h < 1.0 {
            return;
        }
        let within = |[a, b, c, d]: [f32; 4]| x >= a && y >= b && x + w <= c && y + h <= d;
        let mut whole = self.direct && opacity >= 0.998 && within([0.0, 0.0, self.data[0][0], self.data[0][1]]);
        let mut c = clip as usize;
        while c != 0 {
            whole &= within(self.data[c]) && self.data[c + 2] == [0.0; 4];
            c = self.data[c + 3][0] as usize;
        }
        if whole {
            return self.cmds.push(Cmd::Element(n.clone(), r));
        }
        let most = self.device.limits().max_texture_dimension_2d;
        let size = ((w.ceil() as u32).min(most), (h.ceil() as u32).min(most));
        let key = Id::Element(Rc::as_ptr(n) as usize);
        if self.pictures.get(&key).is_none_or(|p| (p.texture.width(), p.texture.height()) != size) {
            let owner: Rc<dyn Any> = n.clone();
            self.new_picture(key, Some(Rc::downgrade(&owner)), size, self.format);
        }
        self.layers.push((n.clone(), key));
        self.picture(key, r, opacity, ELEMENT, clip);
    }

    /// The GPU elements of the scene.
    pub(crate) fn elements(&self) -> impl Iterator<Item = &NodeRc> {
        let direct = self.cmds.iter().filter_map(|c| match c {
            Cmd::Element(n, _) => Some(n),
            Cmd::Quads { .. } => None,
        });
        direct.chain(self.layers.iter().map(|l| &l.0))
    }

    /// Draw the scene. `element` draws a GPU element at a place of a texture: the window, or a
    /// texture that it has to clear first (true).
    pub(crate) fn draw(
        &self,
        enc: &mut wgpu::CommandEncoder,
        window: &wgpu::TextureView,
        mut element: impl FnMut(&mut wgpu::CommandEncoder, &NodeRc, Option<&wgpu::TextureView>, [f32; 4]),
    ) {
        for (n, key) in &self.layers {
            let Some(p) = self.pictures.get(key) else { continue };
            let view = p.texture.create_view(&Default::default());
            pass(enc, &view, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT));
            element(enc, n, Some(&view), [0.0, 0.0, p.texture.width() as f32, p.texture.height() as f32]);
        }
        let mut load = wgpu::LoadOp::Clear(wgpu::Color::WHITE);
        let (mut cmds, mut start) = (self.cmds.iter().peekable(), 0);
        loop {
            {
                let mut pass = pass(enc, window, std::mem::replace(&mut load, wgpu::LoadOp::Load));
                pass.set_bind_group(0, &self.bind, &[]);
                while let Some(Cmd::Quads { picture, end }) = cmds.peek() {
                    pass.set_pipeline(if self.copying && start == 0 { &self.copy } else { &self.pipeline });
                    // Something must be bound even if no quad looks at it.
                    let p = picture.as_ref().and_then(|p| self.pictures.get(p));
                    pass.set_bind_group(1, p.map_or(&self.nothing, |p| &p.bind), &[]);
                    pass.draw(0..6, start..*end);
                    start = *end;
                    cmds.next();
                }
            }
            let mut drawn = false;
            while let Some(Cmd::Element(n, r)) = cmds.peek() {
                element(enc, n, None, *r);
                drawn = true;
                cmds.next();
            }
            if !drawn {
                return;
            }
        }
    }

    /// The glyph `key`, put into the atlas when it is new.
    fn glyph(&mut self, fonts: &mut crate::text::Fonts, key: CacheKey) -> Option<Glyph> {
        if !self.glyphs.contains_key(&key) {
            let image = fonts.swash.get_image_uncached(&mut fonts.system, key);
            let glyph = image.filter(|i| i.placement.width > 0 && i.placement.height > 0).and_then(|i| {
                let (w, h) = (i.placement.width, i.placement.height);
                let mut g = Glyph { x: i.placement.left, y: -i.placement.top, w, h, at: None };
                match i.content {
                    SwashContent::Mask => {
                        g.at = Some(self.room(w, h)?);
                        let (x, y) = g.at.map(|(x, y)| (x as i32, y as i32))?;
                        let at = Area { x0: x, y0: y, x1: x + w as i32, y1: y + h as i32 };
                        write(&self.queue, &self.atlas, at, &i.data, 0, w);
                    }
                    SwashContent::Color => {
                        let mut pm = Pixmap::new(w, h)?;
                        for (d, c) in pm.pixels_mut().iter_mut().zip(i.data.as_chunks::<4>().0) {
                            *d = tiny_skia::ColorU8::from_rgba(c[0], c[1], c[2], c[3]).premultiply();
                        }
                        self.add_picture(Id::Glyph(key), None, &pm);
                    }
                    SwashContent::SubpixelMask => return None, // never asked for
                }
                Some(g)
            });
            if self.full {
                return None;
            }
            self.glyphs.insert(key, glyph);
        }
        self.glyphs[&key]
    }

    /// Room for a glyph in the atlas, with an empty pixel around it.
    fn room(&mut self, w: u32, h: u32) -> Option<(u32, u32)> {
        let size = self.atlas.width();
        let (mut x, mut y, mut row) = self.pen;
        if x + w + 1 > size {
            (x, y, row) = (0, y + row, 0);
        }
        if x + w + 1 > size || y + h + 1 > size {
            self.full = true;
            return None;
        }
        self.pen = (x + w + 1, y, row.max(h + 1));
        Some((x, y))
    }
}

fn pass<'a>(
    enc: &'a mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPass<'a> {
    enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("weft ui"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            resolve_target: None,
            depth_slice: None,
            ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
        })],
        ..Default::default()
    })
}

/// The calls of `Painter` when there is a scene. Rectangles are logical pixels.
impl Painter<'_> {
    fn scene(&mut self) -> (&mut Scene, f32, u32) {
        (self.scene.as_mut().expect("checked by the caller"), self.scale, self.clip_key as u32)
    }

    /// A box with corner radii, or, with `border`, only its border, inside of `r`.
    pub(crate) fn gpu_box(&mut self, r: Rect, radii: [f32; 4], border: f32, color: u32, opacity: f32) {
        let (scene, s, clip) = self.scene();
        let k = s * scene.place.0;
        let most = r.w.min(r.h) / 2.0;
        let radii = radii.map(|v| v.min(most).max(0.0) * k);
        let at = scene.moved([r.x, r.y, r.w, r.h].map(|v| v * s));
        scene.quad(at, radii, faded(color, opacity), border * k, BOX, clip, None);
    }

    pub(crate) fn gpu_gradient(&mut self, r: Rect, radius: f32, colors: &[u32], angle: f32, opacity: f32) {
        let (scene, s, clip) = self.scene();
        let k = s * scene.place.0;
        let [x, y, w, h] = scene.moved([r.x, r.y, r.w, r.h].map(|v| v * s));
        let (dy, dx) = angle.to_radians().sin_cos();
        let half = (w * dx.abs() + h * dy.abs()) / 2.0;
        // From where it starts, and what a pixel adds.
        let line = [x + w / 2.0 - dx * half, y + h / 2.0 - dy * half, dx / (2.0 * half), dy / (2.0 * half)];
        let at = scene.data.len() as u32;
        scene.data.push(line);
        scene.data.extend(colors.iter().map(|&c| faded(c, opacity).to_be_bytes().map(|v| v as f32 / 255.0)));
        let radius = radius.min(r.w.min(r.h) / 2.0).max(0.0) * k;
        scene.quad([x, y, w, h], [radius; 4], at, colors.len() as f32, GRADIENT, clip, None);
    }

    pub(crate) fn gpu_shadow(&mut self, r: Rect, radii: [f32; 4], look: crate::shadow::Look, opacity: f32) {
        let (scene, s, clip) = self.scene();
        let k = s * scene.place.0;
        let most = r.w.min(r.h) / 2.0;
        let place = scene.moved([r.x, r.y, r.w, r.h].map(|v| v * s));
        let at = scene.data.len() as u32;
        scene.data.push(faded(look.color, opacity).to_be_bytes().map(|v| v as f32 / 255.0));
        scene.data.push(place);
        scene.data.push(radii.map(|v| v.min(most).max(0.0) * k));
        let (x, y) = (look.x * k, look.y * k);
        let grow = if look.inset { 0.0 } else { crate::shadow::reach(look.blur) * k };
        let (x0, y0) = if look.inset { (0.0, 0.0) } else { (x, y) };
        let all = [place[0] + x0 - grow, place[1] + y0 - grow, place[2] + 2.0 * grow, place[3] + 2.0 * grow];
        let inside = if look.inset { 1.0 } else { 0.0 };
        scene.quad(all, [x, y, inside, 0.0], at, look.blur * k / 2.0, SHADOW, clip, None);
    }

    pub(crate) fn gpu_line(&mut self, from: (f32, f32), to: (f32, f32), color: u32, width: f32, opacity: f32) {
        let (scene, s, clip) = self.scene();
        let [x0, y0, ..] = scene.moved([from.0 * s, from.1 * s, 0.0, 0.0]);
        let [x1, y1, width, _] = scene.moved([to.0 * s, to.1 * s, width * s, 0.0]);
        let m = width / 2.0 + 1.0;
        let at = [x0.min(x1) - m, y0.min(y1) - m, (x1 - x0).abs() + 2.0 * m, (y1 - y0).abs() + 2.0 * m];
        scene.quad(at, [x0, y0, x1, y1], faded(color, opacity), width, LINE, clip, None);
    }

    pub(crate) fn gpu_text(&mut self, buffer: &mut cosmic_text::Buffer, x: f32, y: f32, color: u32, opacity: f32) {
        let (scene, s, clip) = self.scene();
        let (x, y) = ((x * s).round() as i32, (y * s).round() as i32);
        let alpha = (opacity * 255.0).round() as u32;
        crate::text::with_fonts(|f| {
            buffer.shape_until_scroll(&mut f.system, false);
            for run in buffer.layout_runs() {
                for g in run.glyphs {
                    let p = g.physical((0.0, run.line_y), 1.0);
                    let Some(i) = scene.glyph(f, p.cache_key) else { continue };
                    let (w, h) = (i.w as f32, i.h as f32);
                    let at = scene.moved([(x + p.x + i.x) as f32, (y + p.y + i.y) as f32, w, h]);
                    let Some((u, v)) = i.at else {
                        scene.picture(Id::Glyph(p.cache_key), at, opacity, PICTURE, clip);
                        continue;
                    };
                    // `Color` is ARGB.
                    let color = g.color_opt.map_or(color, |c| c.0.rotate_left(8));
                    scene.quad(at, [u as f32, v as f32, w, h], color & 0xffffff00 | alpha, 0.0, GLYPH, clip, None);
                }
            }
        });
    }

    /// The picture that `make` draws, kept while `owner` lives, at `r` in pixels.
    pub(crate) fn gpu_picture<T: 'static>(
        &mut self,
        owner: &Rc<T>,
        key: u64,
        r: [f32; 4],
        opacity: f32,
        make: impl FnOnce(&mut dyn FnMut(&Pixmap)),
    ) {
        let (scene, _, clip) = self.scene();
        let key = Id::Drawn(key);
        if !scene.pictures.contains_key(&key) {
            let owner: Rc<dyn Any> = owner.clone();
            make(&mut |pm| scene.add_picture(key, Some(Rc::downgrade(&owner)), pm));
        }
        let at = scene.moved(r);
        scene.picture(key, at, opacity, PICTURE, clip);
    }

    pub(crate) fn gpu_element(&mut self, n: &NodeRc, r: Rect, opacity: f32) {
        if self.scene.is_some() {
            let (scene, s, clip) = self.scene();
            let at = scene.moved([r.x, r.y, r.w, r.h].map(|v| v * s));
            scene.element(n, at, opacity, clip);
        }
    }

    /// Clip to `r`, instead of the clip in effect or, with `within`, inside of it.
    pub(crate) fn gpu_clip(&mut self, r: Option<Rect>, radii: [f32; 4], within: bool) {
        let (scene, s, clip) = self.scene();
        let parent = if within { clip } else { scene.outer };
        let clip = r.map_or(parent, |r| {
            let (k, most) = (s * scene.place.0, r.w.min(r.h) / 2.0);
            let at = scene.moved([r.x, r.y, r.w, r.h].map(|v| v * s));
            scene.clip(at, radii.map(|v| v.min(most).max(0.0) * k), parent)
        });
        self.clip_key = clip as u64;
    }

    /// Run `f` with everything scaled by `k` and then moved by (x, y) pixels.
    pub(crate) fn gpu_moved(&mut self, k: f32, x: f32, y: f32, f: impl FnOnce(&mut Self)) {
        let old = (self.clip.take(), self.clip_key, self.view.take());
        let (scene, _, clip) = self.scene();
        let (place, outer) = (scene.place, scene.outer);
        scene.place = (place.0 * k, x * place.0 + place.1, y * place.0 + place.2);
        scene.outer = clip;
        f(self);
        let (scene, ..) = self.scene();
        (scene.place, scene.outer) = (place, outer);
        (self.clip, self.clip_key, self.view) = old;
    }
}

/// `color` with its alpha times `opacity`, rounded as the CPU does.
fn faded(color: u32, opacity: f32) -> u32 {
    color & 0xffffff00 | ((color & 0xff) as f32 * opacity).round().clamp(0.0, 255.0) as u32
}
