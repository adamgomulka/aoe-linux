mod audio;
mod render;
mod scene;
use cc_sim::*;
use render::{gpu::*, world::*};

fn save_png(path: &str, w: u32, h: u32, px: &[u8]) {
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).unwrap()), w, h);
    e.set_color(png::ColorType::Rgba);
    e.write_header().unwrap().write_image_data(px).unwrap();
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let g = Gpu::new(instance(), None, a.iter().any(|a| a == "soft"), true).unwrap();
    let mut r = World3d::new(&g);
    let (sheet, _) = r.icons(&g);
    save_png(&format!("{}/icons.png", a[1]), sheet.width(), sheet.height(), &g.read(&sheet, 4));
    let mut w = World::new(Config { seed: 5, map: MapKind::Riverlands, size: 128, reveal: false, seats: (0..2).map(|i| Seat { civ: Civ::ALL[i], ai: Some(Difficulty::Fierce) }).collect() });
    let mins: u32 = a[2].parse().unwrap();
    for _ in 0..mins * 1200 { w.step(&[]); }
    r.set_map(&g, &w.map);
    let mut s = scene::Scene::new(w.map.n);
    let mut au = audio::Audio::new(true);
    s.refresh_fixed(&g, &mut r, &w, 0, true);
    let (sx, sy) = w.players[0].start;
    for (k, (dist, yaw, dx)) in [(20.0f32, 0.785f32, 0.0f32), (9.0, 0.3, 2.0), (46.0, 0.785, 0.0)].into_iter().enumerate() {
        let cam = Camera { at: glam::vec3(sx as f32 + dx, 0.3, sy as f32 + 2.0), dist, yaw, pitch: 0.9 };
        let (pw, ph) = (1920, 1080);
        let out = g.texture("out", pw, ph, g.out, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, 1, 1);
        for f in 0..12 {
            let now = 5.0 + f as f32 * 0.05;
            w.step(&[]);
            s.react(&w, 0, &cam, &r, now, &mut au);
            s.build(&r, &w, 0, 0.5, 0.05, now);
            s.fog(&g, &r, &w, 0, 1.0);
            s.flush(&g, &mut r);
            let mut enc = g.device.create_command_encoder(&Default::default());
            r.render(&g, &mut enc, &view(&out), pw, ph, &Frame { cam, time: now, moving: &s.moving, decals: &s.decals, fog: true });
            g.queue.submit([enc.finish()]);
            r.after_submit();
            let _ = g.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None });
        }
        save_png(&format!("{}/shot{k}.png", a[1]), pw, ph, &g.read(&out, 4));
        println!("{k}: {} instances, ms {:?} {:?}", r.drawn, PASSES, r.ms);
    }
    println!("{:?}", g.errors.lock().unwrap().iter().map(|e| e.chars().take(600).collect::<String>()).collect::<Vec<_>>());
}
