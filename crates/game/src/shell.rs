//! The window, the swap chain and the off-screen benchmark.

use crate::client::*;
use crate::render::gpu::*;
use crate::render::world::{PASSES, Shadows};
use cc_sim::*;
use std::sync::Arc;
use std::time::Instant;
use wgpu::*;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, OwnedDisplayHandle};
use winit::keyboard::PhysicalKey;
#[cfg(target_os = "macos")]
use winit::platform::macos::WindowAttributesExtMacOS;
#[cfg(target_os = "linux")]
use winit::platform::wayland::WindowAttributesExtWayland;
use winit::raw_window_handle::{HasDisplayHandle, RawDisplayHandle};
use winit::window::{Fullscreen, Window, WindowId};

#[derive(Copy, Clone)]
pub struct Options {
    pub window: bool,
    pub rt: bool,
    /// Trace rays in the benchmark even where the game would not by itself.
    pub traced: bool,
    pub software: bool,
    pub mute: bool,
}

struct Live {
    window: Arc<Window>,
    surface: Surface<'static>,
    cfg: SurfaceConfiguration,
    modes: Vec<PresentMode>,
    wayland: bool,
    /// Entirely covered or minimised.
    hidden: bool,
    /// The pointer cannot leave the window.
    held: bool,
    client: Client,
    last: Instant,
}
struct Shell {
    opt: Options,
    live: Option<Live>,
    failed: Option<String>,
    display: OwnedDisplayHandle,
}

/// Fifo is always offered. Mailbox keeps latency low without tearing. On Wayland the compositor
/// says when to draw, so Mailbox is already in step with the screen there; Fifo on top of that
/// waits twice a frame with NVIDIA's driver (half speed), and can wait forever.
fn present_mode(vsync: bool, wayland: bool, have: &[PresentMode]) -> PresentMode {
    let want: &[PresentMode] = match (vsync, wayland) {
        (true, false) => &[PresentMode::Fifo],
        (true, true) => &[PresentMode::Mailbox, PresentMode::Fifo],
        (false, _) => &[PresentMode::Mailbox, PresentMode::Immediate, PresentMode::Fifo],
    };
    want.iter().copied().find(|m| have.contains(m)).unwrap_or(PresentMode::Fifo)
}

/// Keep the pointer inside the window, or let it go. Says whether that is settled: a window that
/// has only just opened may have to ask again.
#[cfg(not(target_os = "macos"))]
fn hold(w: &Window, on: bool) -> bool {
    use winit::error::ExternalError;
    use winit::window::CursorGrabMode;
    let mode = if on { CursorGrabMode::Confined } else { CursorGrabMode::None };
    // A desktop that has no such thing will not have it a frame later either.
    !matches!(w.set_cursor_grab(mode), Err(ExternalError::Os(_) | ExternalError::Ignored))
}
/// The same on a Mac, where winit has no way to do it. Windows have a rectangle for the pointer
/// since macOS 13.2, in force while the game is the active program; before that it stays free.
#[cfg(target_os = "macos")]
fn hold(w: &Window, on: bool) -> bool {
    use objc2::{msg_send, runtime::AnyObject, sel};
    use objc2_core_foundation::CGRect;
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Ok(RawWindowHandle::AppKit(h)) = w.window_handle().map(|h| h.as_raw()) else { return true };
    // SAFETY: the view lives as long as `w`, and winit calls us on the main thread. The messages
    // are those of NSView and NSWindow, and the one that may be missing is asked for first.
    unsafe {
        let view: &AnyObject = h.ns_view.cast().as_ref();
        let window: *mut AnyObject = msg_send![view, window];
        let Some(window) = window.as_ref() else { return false };
        let able: bool = msg_send![window, respondsToSelector: sel!(setMouseConfinementRect:)];
        if able {
            let bounds: CGRect = msg_send![view, bounds];
            let area: CGRect = msg_send![view, convertRect: bounds, toView: std::ptr::null::<AnyObject>()];
            let _: () = msg_send![window, setMouseConfinementRect: if on { area } else { CGRect::ZERO }];
        }
    }
    true
}

impl Live {
    fn open(el: &ActiveEventLoop, opt: Options, display: OwnedDisplayHandle) -> Result<Live, String> {
        let look = Window::default_attributes().with_title("Clay & Crown").with_inner_size(winit::dpi::LogicalSize::new(1600, 900));
        // The name ties the window to its desktop entry and icon, on Wayland and X11 alike.
        #[cfg(target_os = "linux")]
        let look = look.with_name("clay-and-crown", "clay-and-crown");
        // Without this the menu bar drops down over the game whenever the pointer scrolls the view up.
        #[cfg(target_os = "macos")]
        let look = look.with_borderless_game(true);
        let window = Arc::new(el.create_window(look).map_err(|e| format!("cannot open a window: {e}"))?);
        let wayland = display.display_handle().is_ok_and(|h| matches!(h.as_raw(), RawDisplayHandle::Wayland(_)));
        let mut d = InstanceDescriptor::new_with_display_handle(Box::new(display));
        d.backends = BACKEND;
        let instance = Instance::new(d);
        let surface = instance.create_surface(window.clone()).map_err(|e| format!("cannot draw to the window: {e}"))?;
        let g = Gpu::new(instance, Some(&surface), opt.software, opt.rt)?;
        let caps = surface.get_capabilities(&g.adapter);
        let mut client = Client::new(g, None, opt.mute);
        if opt.window {
            client.set.fullscreen = false;
        }
        let size = window.inner_size();
        let cfg = SurfaceConfiguration {
            usage: TextureUsages::RENDER_ATTACHMENT, format: client.g.out, color_space: SurfaceColorSpace::Auto, width: size.width.max(1), height: size.height.max(1),
            present_mode: present_mode(client.set.vsync, wayland, &caps.present_modes), desired_maximum_frame_latency: 2, alpha_mode: CompositeAlphaMode::Auto, view_formats: vec![],
        };
        surface.configure(&client.g.device, &cfg);
        if client.set.fullscreen {
            window.set_fullscreen(Some(Fullscreen::Borderless(None)));
        }
        Ok(Live { window, surface, cfg, modes: caps.present_modes, wayland, hidden: false, held: false, client, last: Instant::now() })
    }

    fn resize(&mut self, w: u32, h: u32) {
        if w > 0 && h > 0 && (w, h) != (self.cfg.width, self.cfg.height) {
            (self.cfg.width, self.cfg.height) = (w, h);
            self.surface.configure(&self.client.g.device, &self.cfg);
            if self.held {
                hold(&self.window, true);
            }
        }
    }
    /// See that the pointer is held when it should be, and only then.
    fn mind_pointer(&mut self) {
        let want = self.client.holds();
        if want != self.held && hold(&self.window, want) {
            self.held = want;
        }
    }

    fn draw(&mut self, el: &ActiveEventLoop) {
        if self.hidden {
            std::thread::sleep(std::time::Duration::from_millis(30));
            let now = Instant::now();
            self.client.unseen((now - self.last).as_secs_f32().min(0.1));
            self.last = now;
            return;
        }
        let tex = match self.surface.get_current_texture() {
            CurrentSurfaceTexture::Success(t) => t,
            CurrentSurfaceTexture::Suboptimal(t) => {
                drop(t);
                self.surface.configure(&self.client.g.device, &self.cfg);
                return;
            }
            CurrentSurfaceTexture::Outdated | CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.client.g.device, &self.cfg);
                return;
            }
            // Hidden or busy: idle gently instead of spinning.
            _ => {
                std::thread::sleep(std::time::Duration::from_millis(8));
                return;
            }
        };
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32().min(0.1);
        self.last = now;
        self.client.frame(&view(&tex.texture), self.cfg.width, self.cfg.height, dt);
        if self.cfg.present_mode == PresentMode::Mailbox && self.client.set.vsync {
            // Hold the next redraw until the compositor asks for it.
            self.window.pre_present_notify();
        }
        self.client.g.queue.present(tex);
        self.mind_pointer();
        for w in std::mem::take(&mut self.client.wants) {
            match w {
                Want::Quit => el.exit(),
                Want::Fullscreen(f) => {
                    if f != self.window.fullscreen().is_some() {
                        self.window.set_fullscreen(f.then_some(Fullscreen::Borderless(None)));
                    }
                }
                Want::Vsync(v) => {
                    let m = present_mode(v, self.wayland, &self.modes);
                    if m != self.cfg.present_mode {
                        self.cfg.present_mode = m;
                        self.surface.configure(&self.client.g.device, &self.cfg);
                    }
                }
            }
        }
    }
}

impl ApplicationHandler for Shell {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.live.is_none() {
            match Live::open(el, self.opt, self.display.clone()) {
                Ok(l) => {
                    l.window.request_redraw();
                    self.live = Some(l);
                }
                Err(e) => {
                    self.failed = Some(e);
                    el.exit();
                }
            }
        }
    }
    /// Command and Q lie close to keys the game is played with.
    #[cfg(target_os = "macos")]
    fn exiting(&mut self, _: &ActiveEventLoop) {
        if let Some(l) = &mut self.live {
            l.client.close();
        }
    }
    /// A window out of sight is never asked to draw, but others at the table still wait for it.
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let Some(l) = self.live.as_mut().filter(|l| l.client.in_company()) else { return el.set_control_flow(ControlFlow::Wait) };
        let now = Instant::now();
        let dt = (now - l.last).as_secs_f32();
        if dt > 0.15 {
            l.client.unseen(dt.min(0.25));
            l.last = now;
        }
        el.set_control_flow(ControlFlow::WaitUntil(now + std::time::Duration::from_millis(50)));
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        let Some(l) = &mut self.live else { return };
        match e {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(s) => l.resize(s.width, s.height),
            WindowEvent::RedrawRequested => {
                l.draw(el);
                l.window.request_redraw();
            }
            WindowEvent::Occluded(h) => l.hidden = h,
            WindowEvent::Focused(f) => {
                l.client.event(Ev::Focus(f));
                l.mind_pointer();
            }
            WindowEvent::CursorEntered { .. } => l.client.event(Ev::Here(true)),
            WindowEvent::CursorLeft { .. } => l.client.event(Ev::Here(false)),
            WindowEvent::CursorMoved { position, .. } => l.client.event(Ev::Move(position.x as f32, position.y as f32)),
            WindowEvent::MouseInput { state, button, .. } => {
                let b = match button {
                    MouseButton::Left => Btn::Left,
                    MouseButton::Right => Btn::Right,
                    MouseButton::Middle => Btn::Middle,
                    _ => return,
                };
                l.client.event(Ev::Button(b, state == ElementState::Pressed));
            }
            WindowEvent::MouseWheel { delta, .. } => l.client.event(Ev::Wheel(match delta {
                MouseScrollDelta::LineDelta(_, y) => y,
                // A Mac gives points times the scale of the screen; a finger moves the same either way.
                MouseScrollDelta::PixelDelta(p) if keys::MAC => (p.y / l.window.scale_factor()) as f32 / 60.0,
                MouseScrollDelta::PixelDelta(p) => p.y as f32 / 60.0,
            })),
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed && let Some(t) = &event.text {
                    t.chars().filter(|c| !c.is_control()).for_each(|c| l.client.event(Ev::Letter(c)));
                }
                if let PhysicalKey::Code(k) = event.physical_key
                    && !event.repeat
                {
                    l.client.event(Ev::Key(k, event.state == ElementState::Pressed));
                }
            }
            _ => {}
        }
    }
}

pub fn play(opt: Options) -> Result<(), String> {
    let el = EventLoop::new().map_err(|e| format!("cannot reach {}: {e}", if keys::MAC { "the window server" } else { "a Wayland or X11 display" }))?;
    el.set_control_flow(ControlFlow::Wait);
    let mut s = Shell { opt, live: None, failed: None, display: el.owned_display_handle() };
    el.run_app(&mut s).map_err(|e| e.to_string())?;
    s.failed.map_or(Ok(()), Err)
}

/// Six grown computer players, everything visible, at the zoom that shows the most.
pub fn bench(opt: Options, w: u32, h: u32, percent: Option<f32>) -> Result<(), String> {
    let g = Gpu::new(instance(), None, opt.software, opt.rt)?;
    let dir = std::env::temp_dir().join(format!("clay-and-crown-bench-{}", std::process::id()));
    let mut c = Client::new(g, Some(dir), true);
    // Every pixel unless told otherwise, so that figures can be compared.
    c.r.detail = Some(percent.map_or(1.0, |p| p / 100.0));
    if opt.traced && c.g.rt {
        c.r.shadows = Shadows::Traced;
    }
    let seats = (0..6).map(|i| Seat { civ: Civ::ALL[i % 8], ai: Some(Difficulty::Fierce) }).collect();
    let mut world = World::new(Config { seed: 11, map: MapKind::DeepWood, size: 176, seats, reveal: true, collapse: false });
    let t = Instant::now();
    let ticks = TPS * 60 * 24;
    for _ in 0..ticks {
        world.step(&[]);
    }
    println!("rules: {ticks} steps in {:.1} s, {:.3} ms each, {} units, {} buildings", t.elapsed().as_secs_f32(), t.elapsed().as_secs_f32() * 1000.0 / ticks as f32, world.units.len(), world.bldgs.len());
    c.start(world);
    println!("{}, {w}x{h}, land at {:.0}%, shadows {:?}", c.g.name, c.r.detail.unwrap_or(1.0) * 100.0, c.r.shadows);
    let out = c.g.texture("bench", w, h, c.g.out, TextureUsages::RENDER_ATTACHMENT, 1, 1);
    let v = view(&out);
    for (name, dist) in [("close", 14.0), ("normal", 26.0), ("farthest", 52.0)] {
        if let Some(game) = &mut c.game {
            game.goal.dist = dist;
            game.cam = game.goal;
        }
        let wait = |c: &Client| {
            let _ = c.g.device.poll(PollType::Wait { submission_index: None, timeout: None });
        };
        let mut ms: Vec<f32> = Vec::new();
        for i in 0..260 {
            let t = Instant::now();
            c.frame(&v, w, h, 1.0 / 60.0);
            wait(&c);
            if i >= 60 {
                ms.push(t.elapsed().as_secs_f32() * 1000.0);
            }
        }
        ms.sort_by(f32::total_cmp);
        let passes: Vec<String> = PASSES.iter().zip(c.r.ms).map(|(n, v)| format!("{n} {v:.2}")).collect();
        println!(
            "{name:>8}: {:.2} ms a frame (median), {:.2} ms at the 99th percentile, {:.0} frames/s; processor {:.2} ms, graphics {:.2} ms: {}",
            ms[ms.len() / 2], ms[ms.len() * 99 / 100], 1000.0 / ms[ms.len() / 2], c.cpu_ms, c.r.ms.iter().sum::<f32>(), passes.join(", ")
        );
    }
    let bad = c.g.errors.lock().unwrap().len();
    if bad > 0 { Err(format!("{bad} graphics errors")) } else { Ok(()) }
}
