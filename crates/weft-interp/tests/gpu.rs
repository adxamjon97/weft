//! The GPU draws the UI as the CPU does.
#![cfg(feature = "gpu")]

use tiny_skia::Pixmap;
use weft_runtime::gpu::{Frame3D, Gpu, Renderer3D, register_renderer, wgpu};
use weft_runtime::paint::GPU_ACTIVE;
use weft_runtime::{Key, Ui, freeze_clock};

fn gpu(whole: bool) -> Option<Gpu> {
    let gpu = Gpu::headless(whole);
    if gpu.is_none() {
        eprintln!("skipped: no GPU adapter, not even a software one (Mesa lavapipe)");
    }
    gpu
}

/// The largest difference of a color channel, and the longest line of adjacent pixels, across or
/// down, that are clearly off.
fn difference(a: &Pixmap, b: &Pixmap) -> (u8, usize) {
    assert_eq!((a.width(), a.height()), (b.width(), b.height()));
    let most = |(a, b): (&[u8; 4], &[u8; 4])| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
    let w = a.width() as usize;
    let (mut across, mut down, mut longest, mut largest) = (0, vec![0; w], 0, 0);
    for (i, d) in a.data().as_chunks().0.iter().zip(b.data().as_chunks().0).map(most).enumerate() {
        let x = i % w;
        if x == 0 {
            across = 0;
        }
        (across, down[x]) = if d > 40 { (across + 1, down[x] + 1) } else { (0, 0) };
        longest = longest.max(across).max(down[x]);
        largest = largest.max(d);
    }
    (largest, longest)
}

/// Curves and slanted lines are antialiased in another way, which gives single pixels. A shape that
/// is missing, misplaced or has another color gives whole lines.
fn same_picture((_, line): (u8, usize)) -> bool {
    line <= 3
}

/// Both pictures; on failure they are saved for a look.
fn compare(gpu: &mut Gpu, ui: &mut Ui, scale: f32, what: &str) -> (u8, usize) {
    // The first frame may set properties that the next one shows.
    ui.snapshot(scale);
    let (cpu, pic) = (ui.snapshot(scale), gpu.snapshot(ui, scale).unwrap());
    let diff = difference(&cpu, &pic);
    if !same_picture(diff) {
        let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
        cpu.save_png(dir.join("cpu.png")).unwrap();
        pic.save_png(dir.join("gpu.png")).unwrap();
        panic!("{what}: (most, line) = {diff:?}, see cpu.png and gpu.png in {}", dir.display());
    }
    diff
}

/// Every example at several scales, then after clicks, typing and scrolling all over it.
#[test]
fn every_example_looks_the_same() {
    let Some(mut gpu) = gpu(true) else { return };
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples");
    let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
    files.retain(|p| p.extension().is_some_and(|e| e == "weft") && !p.to_string_lossy().ends_with(".test.weft"));
    files.extend(["gallery/main.weft", "dashboard/main.weft"].map(|f| format!("{dir}/{f}").into()));
    files.sort();
    let (mut pictures, mut worst) = (0, (0, 0));
    for path in files {
        let Ok((root, _)) = weft_interp::load_file(&path) else { continue };
        let name = path.strip_prefix(dir).unwrap().display();
        let mut ui = Ui::new(root);
        gpu.forget_nodes();
        let mut check = |ui: &mut Ui, scale: f32, what: &str| {
            let d = compare(&mut gpu, ui, scale, &format!("{name}, scale {scale}, {what}"));
            (pictures, worst) = (pictures + 1, worst.max(d));
        };
        freeze_clock(0);
        for scale in [1.0, 1.25, 1.5, 2.0] {
            check(&mut ui, scale, "at the start");
        }
        for step in 1..=12 {
            freeze_clock(step * 5000);
            // Spread evenly without a pattern (steps of the golden ratio).
            let at = |k: f32, size: f32| (step as f32 * k).fract() * size;
            let (x, y) = (at(0.618_034, ui.width), at(0.754_878, ui.height));
            ui.pointer_move(x, y);
            match step % 4 {
                0 => {
                    ui.wheel(x, y, 90.0);
                }
                1 => ui.key(Key::Tab),
                _ => {
                    ui.pointer_down(x, y);
                    ui.pointer_up(x, y);
                    ui.text_input("aЖ");
                }
            }
            freeze_clock(step * 5000 + 2500);
            check(&mut ui, 1.0, &format!("step {step}"));
        }
    }
    println!("{pictures} pictures, at worst (most, line) = {worst:?}");
    assert!(pictures > 700);
}

/// What the examples have too little of: clips within clips, opacity, pictures, emoji.
#[test]
fn clips_opacity_and_pictures() {
    let Some(mut gpu) = gpu(true) else { return };
    let photo = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("photo.png");
    let mut pm = Pixmap::new(64, 48).unwrap();
    for (i, p) in pm.pixels_mut().iter_mut().enumerate() {
        let (x, y) = (i as u8 % 64, (i / 64) as u8);
        *p = tiny_skia::ColorU8::from_rgba(x * 4, y * 5, 128, if x < 32 { 255 } else { 120 }).premultiply();
    }
    pm.save_png(&photo).unwrap();
    // "\\" of a Windows path would begin an escape in a string of the language
    let photo = photo.display().to_string().replace('\\', "/");
    let src = format!(
        r##"Window {{ width: 420; height: 420; padding: 10; spacing: 8; background: "#203040"
  Row {{ spacing: 8
    Image {{ source: "{photo}"; width: 80; height: 60; radius: 12 }}
    Image {{ source: "{photo}"; width: 90; height: 60; fit: "fill"; opacity: 0.4 }}
    Image {{ source: "{photo}"; width: 60; height: 60; fit: "cover"; radius: 30 }}
    Icon {{ name: "home"; width: 40; height: 40; color: "#ff8800" }}
    Icon {{ name: "home"; width: 40; height: 40; color: "#ff8800"; opacity: 0.5 }}
  }}
  Rectangle {{ width: 200; height: 80; radius: 24; clip: true; color: "#ffffff"
    Rectangle {{ width: 120; height: 200; radius: 40; clip: true; color: "#cc3333"
      Rectangle {{ width: 200; height: 60; color: "#33cc33"; opacity: 0.7 }}
      Image {{ source: "{photo}"; width: 200; height: 60; fit: "fill" }}
    }}
  }}
  Rectangle {{ width: 160; height: 50; radius: 9; opacity: 0.5; color: "#ffffff"; border.width: 3; border.color: "#0000ff"
    Text {{ text: "Half 😀 seen 👍"; font.size: 20 }}
  }}
  Rectangle {{ width: 150.5; height: 30.3; x: 3.3; radius: 5; radius.topLeft: 15; border.width: 2; border.color: "#ffff00"; color: "#00000080" }}
  ScrollView {{ height: 60; width: 200
    Text {{ text: "one\ntwo\nthree\nfour\nfive\nsix\nseven"; color: "#ffffff" }}
  }}
}}"##
    );
    let mut ui = Ui::new(weft_interp::load("t", &src).unwrap());
    for scale in [1.0, 1.5] {
        compare(&mut gpu, &mut ui, scale, "scene");
        ui.wheel(60.0, 390.0, 25.0);
        compare(&mut gpu, &mut ui, scale, "scrolled");
    }
}

/// Elements that slide and scale in. The CPU moves a finished picture by whole pixels, the GPU the
/// shapes themselves, so edges of letters differ more.
#[test]
fn moving_elements() {
    let Some(mut gpu) = gpu(true) else { return };
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/transitions_demo.weft");
    let mut ui = Ui::new(weft_interp::load_file(path.as_ref()).unwrap().0);
    freeze_clock(0);
    ui.snapshot(1.0);
    for t in (20..500).step_by(40) {
        freeze_clock(t);
        let diff = difference(&ui.snapshot(1.0), &gpu.snapshot(&mut ui, 1.0).unwrap());
        assert!(diff.1 <= 12, "after {t} ms: (most, line) = {diff:?}");
    }
}

/// More glyphs than fit into the first atlas, and too big for it.
#[test]
fn the_atlas_grows() {
    let Some(mut gpu) = gpu(true) else { return };
    let text = |size: i32| {
        let letters = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyzАБВГДЕЖЗИЙКЛМНОПРСТУФХЦЧШЩ";
        format!(r#"Text {{ text: "{letters}"; font.size: {size}; wrap: true; width: 1100 }}"#)
    };
    let sizes = [20, 34, 50, 61, 73];
    let src = format!("Window {{ width: 1200; height: 1200\n{}\n}}", sizes.map(text).join("\n"));
    let mut ui = Ui::new(weft_interp::load("t", &src).unwrap());
    compare(&mut gpu, &mut ui, 1.0, "five sizes");
    let mut ui =
        Ui::new(weft_interp::load("t", &format!("Window {{ width: 1200; height: 1200\n{}\n}}", text(700))).unwrap());
    compare(&mut gpu, &mut ui, 1.0, "huge");
}

/// A renderer that fills its element with green.
struct Green;
impl Renderer3D for Green {
    fn render(&mut self, f: &mut Frame3D) {
        let [x, y, w, h] = f.viewport.map(|v| v as u32);
        // Clearing would reach outside of the element, so only when it has a texture of its own.
        if (x, y) == (0, 0) && (f.target.texture().width(), f.target.texture().height()) == (w, h) {
            f.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: f.target,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::GREEN),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
        }
    }
}

/// GPU elements keep their place among the others, their opacity and their clip.
#[test]
fn gpu_elements_are_in_order() {
    let Some(mut gpu) = gpu(true) else { return };
    register_renderer("green", Green);
    let src = r##"Window { width: 300; height: 200; background: "#ffffff"
  property real o: 1.0
  Rectangle { width: 300; height: 200; color: "#ffffff"
    Shader { width: 100; height: 100; opacity: o; source: """fn shade(in: ShadeIn) -> vec4<f32> { return vec4<f32>(0.2140411, 0.0, 0.0, 1.0); }""" }
    Rectangle { x: 20; y: 20; width: 30; height: 30; color: "#0000ff" }
    Rectangle { x: 120; width: 100; height: 100; radius: 30; clip: true
      Viewport3D { width: 100; height: 100; renderer: "green" }
    }
  }
}"##;
    let mut ui = Ui::new(weft_interp::load("t", src).unwrap());
    GPU_ACTIVE.set(true);
    let px = |pm: &Pixmap, x, y| {
        let c = pm.pixel(x, y).unwrap();
        [c.red(), c.green(), c.blue()]
    };
    let near = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 2);
    let pm = gpu.snapshot(&mut ui, 1.0).unwrap();
    // Linear 0.214 is 127.5 of 255.
    assert!(near(px(&pm, 10, 10), [128, 0, 0]), "{:?}", px(&pm, 10, 10));
    assert_eq!(px(&pm, 30, 30), [0, 0, 255], "what comes later is on top");
    assert_eq!(px(&pm, 170, 50), [0, 255, 0]);
    assert_eq!(px(&pm, 122, 2), [255, 255, 255], "the corner is cut off");
    ui.root.set("o", 0.5);
    let pm = gpu.snapshot(&mut ui, 1.0).unwrap();
    assert!(near(px(&pm, 10, 10), [191, 127, 127]), "{:?}", px(&pm, 10, 10));
    assert_eq!(px(&pm, 30, 30), [0, 0, 255]);
    GPU_ACTIVE.set(false);
}

/// Without a graphics card: the picture of the CPU, and GPU elements on it.
#[test]
fn painted_by_the_cpu() {
    let Some(mut gpu) = gpu(false) else { return };
    let src = r##"Window { width: 300; height: 200; background: "#336699"
  Text { text: "Привет"; color: "#ffffff" }
  Shader { x: 250; y: 100; width: 100; height: 50; source: """fn shade(in: ShadeIn) -> vec4<f32> { return vec4<f32>(0.0, step(0.25, in.uv.x), 0.0, 1.0); }""" }
}"##;
    let mut ui = Ui::new(weft_interp::load("t", src).unwrap());
    GPU_ACTIVE.set(true);
    let (cpu, pic) = (ui.snapshot(1.0), gpu.snapshot(&mut ui, 1.0).unwrap());
    GPU_ACTIVE.set(false);
    let changed = |x: u32, y: u32| cpu.pixel(x, y) != pic.pixel(x, y);
    let all = || (0..200).flat_map(|y| (0..300).map(move |x| (x, y)));
    let at: Vec<_> = all().filter(|(x, y)| changed(*x, *y)).collect();
    assert_eq!((at[0], at.last().copied()), ((250, 100), Some((299, 149))));
    // Half of it is outside of the window; what is seen is not squeezed.
    let green = |x| pic.pixel(x, 120).unwrap().green();
    assert_eq!((green(270), green(280)), (0, 255));
}
