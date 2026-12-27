//! GPU compositor. Preview and export both call `Renderer::render`; only the output
//! size differs.

use crate::media::{Between, FramePool, Image, Pending};
use crate::model::*;
use crate::raster::Raster;
use bytemuck::{Pod, Zeroable};
use std::collections::HashMap;
use std::mem::ManuallyDrop;
use std::ops::{Deref, DerefMut};
use std::sync::{Arc, Condvar, Mutex};
use wgpu::util::DeviceExt;

type Res<T> = Result<T, String>;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// For HDR: more than 1 is brighter than white.
const DEEP: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// A picture on its way out of the graphics memory.
pub struct Leaving {
    buf: wgpu::Buffer,
    /// Bytes from one line to the next.
    row: u32,
    size: (u32, u32),
    work: Option<wgpu::SubmissionIndex>,
    rx: std::sync::mpsc::Receiver<Result<(), wgpu::BufferAsyncError>>,
}

pub struct Frame {
    pub width: u32,
    pub height: u32,
    /// Bytes, or in HDR 16-bit numbers in BT.2020 colours, encoded as HLG.
    pub data: Vec<u8>,
}

/// Where a clip landed, normalised to the canvas, for on-canvas handles.
#[derive(Clone, Debug, serde::Serialize)]
pub struct Bounds {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub rotation: f32,
    /// The corners of a picture that leans or is pinned, clockwise from the top left.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub corners: Option<[[f32; 2]; 4]>,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct LayerUniform {
    canvas: [f32; 4],
    rect: [f32; 4],
    rot: [f32; 4],
    flip: [f32; 4],
    crop: [f32; 4],
    adj0: [f32; 4],
    adj1: [f32; 4],
    adj2: [f32; 4],
    mask: [f32; 4],
    key: [f32; 4],
    look: [f32; 4],
    more: [f32; 4],
    place: [f32; 4],
    mixer: [[f32; 4]; 6],
    curves: [[f32; 4]; 5],
    warps: [crate::face::Warp; crate::face::WARPS],
    corners: [[f32; 4]; CORNERS / 2],
    makeup: [[f32; 4]; 3],
    bands: [crate::body::Band; crate::body::BANDS],
    plane: [[f32; 4]; 3],
    behind: [[f32; 4]; 3],
    rows: [[f32; 4]; 2],
    wheels: [[f32; 4]; 3],
    keying: [f32; 4],
}

impl LayerUniform {
    /// Whether nothing is asked for that the shader leaves out when `PLAIN`.
    fn is_plain(&self) -> bool {
        let effect = self.flip[2] != 0.0 || self.adj2[1] != 0.0 || self.adj2[3] >= 0.0 || self.mask[0] != 0.0;
        let people = self.key[3] != 0.0 || self.behind[2][0] > 0.0 || self.rows[0][3] > 0.5 || bytemuck::cast_slice::<_, f32>(&self.bands).iter().any(|v| *v != 0.0);
        // Strength of a look, warps, the way to the next frame and make-up.
        let more = self.more.iter().any(|v| *v != 0.0) || [0, 1, 2, 4].iter().any(|i| self.mixer[*i][3] != 0.0);
        !(effect || people || more || self.wheels[0][3] > 0.5)
    }
}

/// What one track shows at an instant.
pub struct Shown<'a> {
    pub clip: &'a Clip,
    pub outgoing: Option<&'a Clip>,
    /// Transition name, length and progress while `outgoing` is set.
    pub transition: Option<(&'a str, f32)>,
}

pub fn shown_at(track: &Track, t: Time) -> Option<Shown<'_>> {
    for (i, c) in track.clips.iter().enumerate() {
        if let Some(tr) = c.transition.as_ref().filter(|_| i > 0) {
            let from = c.start - tr.duration / 2;
            if t >= from && t < from + tr.duration {
                let p = (t - from) as f32 / tr.duration as f32;
                return Some(Shown { clip: c, outgoing: Some(&track.clips[i - 1]), transition: Some((&tr.kind, p)) });
            }
        }
    }
    track.clips.iter().find(|c| c.start <= t && t < c.end()).map(|clip| Shown { clip, outgoing: None, transition: None })
}

/// Props at `t` including keyframes, entrance/exit animation and motion effects.
pub fn animated(c: &Clip, t: Time) -> Props {
    let mut p = c.props_at(t.clamp(c.start, c.end()));
    let mut apply = |kind: &str, e: f32, dir: f32| {
        // `e` runs from 1 (hidden) to 0 (settled).
        match kind {
            "fade" => p.opacity *= 1.0 - e,
            "slide_left" => p.x += e * 1.2 * dir,
            "slide_right" => p.x -= e * 1.2 * dir,
            "slide_up" => p.y += e * 1.2 * dir,
            "slide_down" => p.y -= e * 1.2 * dir,
            "zoom" => {
                p.scale *= 1.0 - 0.7 * e;
                p.opacity *= 1.0 - e;
            }
            "pop" => {
                let q = 1.0 - e;
                p.scale *= (q + (q * std::f32::consts::PI).sin() * 0.25).max(0.01);
            }
            "spin" => {
                p.rotation += e * 180.0;
                p.scale *= (1.0 - e).max(0.01);
            }
            "drop" => {
                // Falls and bounces twice.
                let q = 1.0 - e.cbrt();
                let up = match q {
                    q if q < 0.45 => 1.0 - (q / 0.45).powi(2),
                    q if q < 0.8 => 0.16 * (1.0 - ((q - 0.625) / 0.175).powi(2)),
                    q => 0.03 * (1.0 - ((q - 0.9) / 0.1).powi(2)),
                };
                p.y -= up * 1.2;
            }
            "flip" => {
                p.tilt_x = (p.tilt_x + e * MOST_TILT).clamp(-MOST_TILT, MOST_TILT);
                p.opacity *= 1.0 - e;
            }
            "turn" => {
                p.tilt_y = (p.tilt_y + e * MOST_TILT * dir).clamp(-MOST_TILT, MOST_TILT);
                p.opacity *= 1.0 - e;
            }
            // Like a lamp that starts; it dims rather than flashes.
            "flicker" => p.opacity *= (1.0 - e) * (0.8 + 0.2 * (e * 12.0).cos()),
            _ => {}
        }
    };
    let rel = t - c.start;
    let left = c.end() - t;
    let eased = |x: Time, len: Time| {
        let q = 1.0 - (x as f32 / len as f32).clamp(0.0, 1.0);
        q * q * q
    };
    let (ain, aout) = (c.props.anim_in_time.min(c.duration), c.props.anim_out_time.min(c.duration));
    if ain > 0 && rel < ain {
        apply(&c.props.anim_in, eased(rel, ain), 1.0);
    }
    if aout > 0 && left < aout {
        apply(&c.props.anim_out, eased(left, aout), -1.0);
    }
    let s = seconds(rel) as f32;
    let wave = |per_second: f32| (s * per_second * std::f32::consts::TAU).sin();
    match p.anim_loop.as_str() {
        "breathe" => p.scale *= 1.0 + 0.08 * wave(0.8),
        "bounce" => p.y -= 0.06 * wave(0.7).abs(),
        "float" => {
            p.x += 0.012 * wave(0.23);
            p.y += 0.02 * wave(0.4);
        }
        "wiggle" => p.rotation += 7.0 * wave(2.2),
        "swing" => p.rotation += 14.0 * wave(0.6),
        "spin" => p.rotation += (s * 120.0) % 360.0,
        "heartbeat" => {
            let beat = |at: f32| (-(((s * 1.1).fract() - at) / 0.05).powi(2)).exp();
            p.scale *= 1.0 + 0.12 * beat(0.12) + 0.08 * beat(0.34);
        }
        "lean" => {
            p.tilt_y = (p.tilt_y + 22.0 * wave(0.3)).clamp(-MOST_TILT, MOST_TILT);
            p.tilt_x = (p.tilt_x + 8.0 * wave(0.43)).clamp(-MOST_TILT, MOST_TILT);
        }
        "flicker" => p.opacity *= 0.86 + 0.1 * (s * 11.0).sin() + 0.04 * (s * 29.0).sin(),
        _ => {}
    }
    p.x += p.shift_x;
    p.y += p.shift_y;
    let k = p.effect_amount;
    match p.effect.as_str() {
        "shake" => {
            p.x += k * 0.05 * ((s * 37.0).sin() + (s * 61.0).cos() * 0.6);
            p.y += k * 0.05 * ((s * 43.0).cos() + (s * 71.0).sin() * 0.6);
            p.rotation += k * 3.0 * (s * 29.0).sin();
        }
        "pulse" => p.scale *= 1.0 + k * 0.25 * (1.0 - (s * 2.0).fract()).powi(3),
        _ => {}
    }
    p
}

fn index(set: &[&str], v: &str) -> f32 {
    set.iter().position(|s| *s == v).unwrap_or(0) as f32
}

struct Upload {
    image: u64,
    used: u64,
    size: (u32, u32, bool),
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

/// The software driver of Windows crashes or stops for good when several draw at once, so there
/// all take turns, in the order they came. Other drivers need no turns.
struct Turn;

/// The number of the next to come, and of the one whose turn it is.
static TURNS: Mutex<(u64, u64)> = Mutex::new((0, 0));
static NEXT: Condvar = Condvar::new();

impl Turn {
    fn take(software: bool) -> Option<Turn> {
        if !(cfg!(windows) && software) {
            return None;
        }
        let mut turns = TURNS.lock().unwrap_or_else(|e| e.into_inner());
        let mine = turns.0;
        turns.0 += 1;
        while turns.1 != mine {
            turns = NEXT.wait(turns).unwrap_or_else(|e| e.into_inner());
        }
        Some(Turn)
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        TURNS.lock().unwrap_or_else(|e| e.into_inner()).1 += 1;
        NEXT.notify_all();
    }
}

pub struct Renderer(ManuallyDrop<Painter>);

impl Deref for Renderer {
    type Target = Painter;
    fn deref(&self) -> &Painter {
        &self.0
    }
}

impl DerefMut for Renderer {
    fn deref_mut(&mut self) -> &mut Painter {
        &mut self.0
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        let _turn = Turn::take(self.software);
        // SAFETY: nothing uses it after this.
        unsafe { ManuallyDrop::drop(&mut self.0) }
    }
}

/// A window of the system that finished pictures go to without leaving the graphics memory.
/// Whoever sets it sees to it that the window lives until this is dropped.
pub struct Screen {
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    window: std::ptr::NonNull<std::ffi::c_void>,
    pub size: (u32, u32),
    /// The surface has this size.
    fits: bool,
    /// The surface on it, and the renderer that made it.
    made: Option<(u64, wgpu::Surface<'static>)>,
    pub failed: bool,
}
// SAFETY: windows are counted objects that any thread may use; a lock keeps it to one at a time.
unsafe impl Send for Screen {}

impl Screen {
    pub fn new(window: std::ptr::NonNull<std::ffi::c_void>, size: (u32, u32)) -> Self {
        Screen { window, size, fits: false, made: None, failed: false }
    }
    /// Lets go of the window, so that others can draw into it.
    pub fn rest(&mut self) {
        self.made = None;
    }
    /// Whether it is this window. A window has one surface at a time, so it must not get another.
    pub fn is(&self, window: *mut std::ffi::c_void) -> bool {
        self.window.as_ptr() == window
    }
    pub fn resize(&mut self, size: (u32, u32)) {
        self.fits &= self.size == size;
        self.size = size;
    }
    pub fn give_up(&mut self) {
        (self.made, self.failed) = (None, true);
    }
    /// What the graphics library calls this window.
    fn target(&self) -> Option<wgpu::SurfaceTargetUnsafe> {
        #[cfg(target_os = "android")]
        return Some(wgpu::SurfaceTargetUnsafe::RawHandle {
            raw_display_handle: Some(wgpu::rwh::AndroidDisplayHandle::new().into()),
            raw_window_handle: wgpu::rwh::AndroidNdkWindowHandle::new(self.window).into(),
        });
        #[cfg(not(target_os = "android"))]
        None
    }
}

pub struct Painter {
    instance: wgpu::Instance,
    chosen: wgpu::Adapter,
    /// Tells renderers apart: surfaces belong to the one that made them.
    number: u64,
    /// Draws the finished picture into a window.
    show: wgpu::RenderPipeline,
    /// Which target has the finished picture.
    done: usize,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pub adapter: String,
    pub software: bool,
    sampler: wgpu::Sampler,
    layout2: wgpu::BindGroupLayout,
    layout4: wgpu::BindGroupLayout,
    layout_layer: wgpu::BindGroupLayout,
    layer: wgpu::RenderPipeline,
    /// `layer` and `comp` for pictures that nothing special is done to: the same, but much quicker
    /// on phones.
    plain: [wgpu::RenderPipeline; 2],
    /// Never uses those. Only for tests, which compare the two.
    pub thorough: bool,
    /// Everything but the people, to be blurred.
    behind: wgpu::RenderPipeline,
    blur: wgpu::RenderPipeline,
    comp: wgpu::RenderPipeline,
    /// Lines around pictures and their shadows, and movement while the shutter is open.
    dress: wgpu::RenderPipeline,
    smear: wgpu::RenderPipeline,
    /// Turns the finished picture into HLG; only in HDR.
    /// Turns light into what leaves the renderer, when there is light brighter than white.
    last: Option<wgpu::RenderPipeline>,
    /// That goes to an ordinary screen: 8 bits.
    screen: bool,
    raster: Raster,
    uploads: HashMap<String, Upload>,
    targets: Vec<wgpu::TextureView>,
    /// The same again for joined clips, made when there are some.
    inner: Vec<wgpu::TextureView>,
    /// What is blurred behind people, and room to do it in; made when wanted.
    soft: Vec<wgpu::TextureView>,
    /// Room for finished pictures on their way out, used again and again.
    spare: Vec<wgpu::Buffer>,
    output: Vec<wgpu::Texture>,
    size: (u32, u32),
    tick: u64,
    max_side: u32,
    pub bounds: Vec<Bounds>,
    /// Between a clip as it is and with what goes around it.
    extra: Vec<wgpu::TextureView>,
    /// Leaves out the background, so that what is behind the clips can be seen through.
    pub clear: bool,
}

struct Draw<'a> {
    clip: &'a Clip,
    props: Props,
    source: Source<'a>,
    people: Option<Image>,
    /// What is behind something that was taken out.
    gone: Option<crate::erase::Gone>,
    /// Where make-up goes.
    makeup: Option<Image>,
    warps: Vec<crate::face::Warp>,
    body: crate::body::Shape,
    /// Shape of the picture, and the steadied view of it.
    look: (f32, [f32; 4]),
    /// Only decoration: nothing to take hold of.
    behind: bool,
}
/// What one track shows: a clip, the one it replaces, how, and whether a soft copy goes behind.
type Planned<'a> = (Draw<'a>, Option<Draw<'a>>, Option<(&'a str, f32)>, bool);
enum Source<'a> {
    Failed(String),
    Pending(Pending, f32, f32),
    /// The film so far.
    Under,
    /// Joined clips, and the moment in them.
    Film(Vec<Planned<'a>>, Time),
    Ready(Arc<Image>, f32, f32),
}

impl Draw<'_> {
    /// The same picture filling the canvas, soft, to go behind the clip itself.
    fn backdrop(&mut self, amount: f32, (w, h): (u32, u32)) -> Option<Self> {
        if let Source::Pending(..) = &self.source
            && let Source::Pending(p, bw, bh) = std::mem::replace(&mut self.source, Source::Failed(String::new()))
        {
            self.source = p.wait().map_or_else(Source::Failed, |i| Source::Ready(i.0, bw, bh));
        }
        let Source::Ready(img, bw, bh) = &self.source else { return None };
        let (k, own) = ((w as f32 / bw).max(h as f32 / bh), &self.props);
        let props = Props {
            scale: k * 1.12, // Keeps the soft edge of the blur out of view.
            blur: 0.15 + amount * 0.85,
            flip_h: own.flip_h,
            flip_v: own.flip_v,
            brightness: own.brightness - 0.12,
            contrast: own.contrast,
            saturation: own.saturation,
            curves: own.curves,
            temperature: own.temperature,
            tint: own.tint,
            filter: own.filter.clone(),
            filter_amount: own.filter_amount,
            lut: own.lut.clone(),
            lut_amount: own.lut_amount,
            ..Default::default()
        };
        let props = Props { brightness: props.brightness.max(-1.0), ..props };
        Some(Draw { clip: self.clip, props, source: Source::Ready(img.clone(), *bw, *bh), people: None, gone: None, makeup: None, warps: self.warps.clone(), body: self.body, look: self.look, behind: true })
    }
}

struct Opened {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    max_side: u32,
}

fn open(backends: wgpu::Backends) -> Res<Opened> {
    // Without names for things, which only debug builds have: while one renderer gives them and
    // another looks for graphics cards, some versions of Linux' Vulkan loader crash.
    let flags = wgpu::InstanceFlags::default().difference(wgpu::InstanceFlags::DEBUG);
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends, flags, ..wgpu::InstanceDescriptor::new_without_display_handle() });
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .map_err(|e| format!("no usable graphics driver: {e}"))?;
    // Nothing here needs compute, so OpenGL ES 3.0 phones work too.
    let limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
    let max_side = limits.max_texture_dimension_2d;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("clipcraft"),
        required_limits: limits,
        ..Default::default()
    }))
    .map_err(|e| format!("graphics driver error: {e}"))?;
    Ok(Opened { instance, adapter, device, queue, max_side })
}

impl Renderer {
    pub fn new() -> Res<Self> {
        Self::of(false, false)
    }

    /// Keeps light brighter than white, but shows it on an ordinary screen: everything is darker.
    pub fn dim() -> Res<Self> {
        Self::of(true, true)
    }

    /// With `deep`, light brighter than white is kept and frames are HDR.
    pub fn with(deep: bool) -> Res<Self> {
        Self::of(deep, false)
    }

    fn of(deep: bool, screen: bool) -> Res<Self> {
        let format = if deep { DEEP } else { FORMAT };
        let _turn = Turn::take(true);
        // Some phones have a Vulkan driver that is there but does not work.
        let Opened { instance, adapter, device, queue, max_side } = open(wgpu::Backends::all())
            .or_else(|e| if cfg!(target_os = "android") { open(wgpu::Backends::GL).map_err(|_| e) } else { Err(e) })?;
        let info = adapter.get_info();
        let shader = |plain: bool| {
            let text = include_str!("shader.wgsl")
                .replace("const DEEP: bool = false", &format!("const DEEP: bool = {deep}"))
                .replace("const PLAIN: bool = false", &format!("const PLAIN: bool = {plain}"));
            device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(text.into()) })
        };
        let (module, plain) = (shader(false), shader(true));
        let tex = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let head = [
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ];
        let bgl = |extra: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: None,
                entries: &[&head[..], extra].concat(),
            })
        };
        let layout2 = bgl(&[tex(2)]);
        let layout4 = bgl(&[tex(2), tex(3), tex(4)]);
        let layout_layer = bgl(&[tex(2), tex(5), tex(6), tex(7), tex(8), tex(9), tex(10), tex(11), tex(12), tex(13)]);
        let pipe_to = |module: &wgpu::ShaderModule, entry: &str, l: &wgpu::BindGroupLayout, format: wgpu::TextureFormat| {
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &[Some(l)],
                immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&pl),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(format.into())],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let pipe = |entry: &str, l: &wgpu::BindGroupLayout| pipe_to(&module, entry, l, format);
        static NUMBER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Ok(Renderer(ManuallyDrop::new(Painter {
            show: pipe_to(&module, "fs_show", &layout2, FORMAT),
            number: NUMBER.fetch_add(1, std::sync::atomic::Ordering::SeqCst),
            done: 0,
            layer: pipe("fs_layer", &layout_layer),
            plain: [pipe_to(&plain, "fs_layer", &layout_layer, format), pipe_to(&plain, "fs_comp", &layout4, format)],
            thorough: false,
            behind: pipe("fs_behind", &layout_layer),
            blur: pipe("fs_blur", &layout2),
            comp: pipe("fs_comp", &layout4),
            dress: pipe("fs_dress", &layout4),
            smear: pipe("fs_smear", &layout2),
            last: deep.then(|| pipe(if screen { "fs_dim" } else { "fs_hlg" }, &layout2)),
            screen: screen || !deep,
            adapter: format!("{} ({:?})", info.name, info.backend),
            software: info.device_type == wgpu::DeviceType::Cpu,
            chosen: adapter, instance,
            device, queue, sampler, layout2, layout4, layout_layer,
            raster: Raster::default(),
            uploads: HashMap::new(),
            targets: vec![],
            inner: vec![],
            output: vec![],
            soft: vec![],
            extra: vec![],
            clear: false,
            spare: vec![],
            size: (0, 0),
            tick: 0,
            max_side,
            bounds: vec![],
        })))
    }
}

impl Painter {
    /// Lets go of pictures that can be made or read again.
    pub fn forget(&mut self) {
        self.uploads.clear();
        self.raster = Raster::default();
    }

    fn resize(&mut self, w: u32, h: u32) -> Res<()> {
        if w > self.max_side || h > self.max_side {
            return Err(format!("this graphics card is limited to {} pixels per side", self.max_side));
        }
        if self.size != (w, h) {
            // 0 and 1 accumulate, 2 incoming, 3 outgoing, 4 scratch for blur.
            self.output = (0..5)
                .map(|_| self.texture(w, h, self.last.is_some(), wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC))
                .collect();
            self.inner.clear();
            self.soft.clear();
            self.extra.clear();
            self.targets = self.output.iter().map(|t| t.create_view(&Default::default())).collect();
            self.spare.clear();
            self.size = (w, h);
        }
        Ok(())
    }

    fn texture(&self, width: u32, height: u32, deep: bool, extra: wgpu::TextureUsages) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: if deep { DEEP } else { FORMAT },
            usage: wgpu::TextureUsages::TEXTURE_BINDING | extra,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    fn upload(&mut self, key: &str, img: &Image) -> Res<wgpu::TextureView> {
        if img.width > self.max_side || img.height > self.max_side {
            return Err("a picture is too large for this graphics card".into());
        }
        let size = (img.width, img.height, img.deep);
        if self.uploads.get(key).is_none_or(|u| u.size != size) {
            let texture = self.texture(size.0, size.1, size.2, wgpu::TextureUsages::COPY_DST);
            let view = texture.create_view(&Default::default());
            self.uploads.insert(key.into(), Upload { image: 0, used: 0, size, texture, view });
        }
        let u = self.uploads.get_mut(key).unwrap();
        u.used = self.tick;
        if u.image != img.id {
            u.image = img.id;
            self.queue.write_texture(
                u.texture.as_image_copy(),
                &img.data,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size.0 * if img.deep { 8 } else { 4 }), rows_per_image: None },
                u.texture.size(),
            );
        }
        Ok(u.view.clone())
    }

    fn prepare<'a>(&mut self, p: &'a Project, clip: &'a Clip, t: Time, pool: &mut FramePool, step: Time) -> Draw<'a> {
        let mut props = animated(clip, t);
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        // Rasterize text a little larger than shown so scaled titles stay crisp.
        let k = 1.5f32.powi(props.scale.max(0.01).log(1.5).ceil() as i32).clamp(1.0, 5.0);
        let (mut people, mut makeup, mut gone) = (None, None, None);
        let mut warps = vec![];
        let mut body = crate::body::Shape::default();
        let mut look = (1.0, [1.0, 0.0, 0.0, 0.0]);
        let source = match &clip.content {
            Content::Media { asset, frozen, .. } => {
                let a = &p.assets[asset];
                let (aw, ah) = (a.width.max(1) as f32, a.height.max(1) as f32);
                let fit = if props.fill { (w / aw).max(h / ah) } else { (w / aw).min(h / ah) };
                let st = clip.shown_time(t, p.frame(), a.duration);
                let ss = if *frozen {
                    0
                } else {
                    clip.shown_time(t + step, p.frame(), a.duration) - st
                };
                look.0 = aw / ah;
                if !props.erase.is_empty() {
                    gone = pool.studies.gone(clip, st);
                }
                if props.cutout || props.portrait > 0.0 {
                    people = pool.studies.mask(&a.id, st);
                }
                if crate::study::wants_faces(clip) {
                    let faces = pool.studies.faces(&a.id, st);
                    warps = faces.iter().flat_map(|f| f.warps(&props.face)).collect();
                    if props.makeup != [0.0; 4] {
                        makeup = crate::face::places(&faces, look.0);
                    }
                }
                if crate::study::wants_body(clip) {
                    body = pool.studies.body(&a.id, st).map(|b| b.shape(&props.body)).unwrap_or_default();
                    warps.extend(body.head);
                }
                if crate::study::wants_steady(p, clip) {
                    look.1 = pool.studies.steady(clip, st).unwrap_or(look.1);
                }
                Source::Pending(pool.request(&clip.id, a, st, ss, props.flowing && !frozen), aw * fit, ah * fit)
            }
            Content::Text(s) => {
                let part = (t - clip.start) as f32 / clip.duration as f32;
                let img = self.raster.text(s, w.min(h) * k, w * 0.9 * k, part);
                let (iw, ih) = (img.width as f32 / k, img.height as f32 / k);
                Source::Ready(img, iw, ih)
            }
            Content::Layer => {
                // Its place, size and turn are those of the mask; only animations move the picture.
                let own = clip.props_at(t.clamp(clip.start, clip.end()));
                let (x, y) = (own.x + own.shift_x, own.y + own.shift_y);
                (props.x, props.y) = (props.x - x, props.y - y);
                (props.scale, props.rotation) = (props.scale / own.scale, props.rotation - own.rotation);
                (props.mask_x, props.mask_y) = (props.mask_x + x * 2.0, props.mask_y + y * 2.0);
                (props.mask_size, props.mask_rotation) = (props.mask_size * own.scale, props.mask_rotation + own.rotation);
                look.0 = w / h;
                Source::Under
            }
            Content::Film { tracks, .. } => {
                look.0 = w / h;
                let end = tracks.iter().flat_map(|t| &t.clips).map(Clip::end).max().unwrap_or(1);
                let inner = clip.source_time(t).clamp(0, end - 1);
                Source::Film(self.plan(p, tracks, inner, pool, step), inner)
            }
            Content::Shape { shape, color } => {
                let side = w.min(h);
                let px = (side * props.scale).max(8.0).log2().ceil().exp2();
                let img = if MOVING.contains(&shape.as_str()) {
                    self.raster.moving(shape, *color, px as u32, seconds((t - clip.start).max(0)) as f32)
                } else {
                    self.raster.shape(shape, *color, px as u32)
                };
                Source::Ready(img, side, side)
            }
        };
        Draw { clip, props, source, people, gone, makeup, warps, body, look, behind: false }
    }

    /// Draws one clip into `target` (2 or 3). The film so far is in target `film`.
    #[allow(clippy::too_many_arguments)]
    fn draw(&mut self, enc: &mut wgpu::CommandEncoder, p: &Project, d: Draw, t: Time, target: usize, film: usize, errors: &mut Vec<String>) -> Res<()> {
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        let mut between: Option<Between> = None;
        let (mut under, mut joined) = (false, None);
        let (img, bw, bh) = match d.source {
            Source::Failed(e) => return Err(e),
            Source::Under => {
                under = true;
                (None, w, h)
            }
            Source::Film(plan, at) => {
                joined = Some(self.film(enc, p, plan, at, errors));
                (None, w, h)
            }
            Source::Ready(i, w, h) => (Some(i), w, h),
            Source::Pending(p, w, h) => {
                let (i, b) = p.wait()?;
                between = b;
                (Some(i), w, h)
            }
        };
        let frame = p.frame();
        let p = &d.props;
        let blur = p.blur * w.min(h) * 0.12;
        let soften = |s: &Self, enc: &mut wgpu::CommandEncoder, from: usize, by: usize, to: usize| {
            let k = blur / 16.0;
            s.pass(enc, &s.blur, by, bytemuck::bytes_of(&[k / w, 0.0, 0.0, 0.0]), &[(2, &s.targets[from])]);
            s.pass(enc, &s.blur, to, bytemuck::bytes_of(&[0.0, k / h, 0.0, 0.0]), &[(2, &s.targets[by])]);
        };
        let (cx, cy) = (w * (0.5 + p.x), h * (0.5 + p.y));
        let (rw, rh) = (bw * p.scale, bh * p.scale);
        let half = ((rw / 2.0).max(0.5), (rh / 2.0).max(0.5));
        let leaning = !under && !crate::plane::is_flat(p);
        if under {
            // What can be taken hold of is the mask.
            let (mx, my) = match p.mask.as_str() {
                "none" => (0.0, 0.0),
                "rectangle" => (p.mask_size, p.mask_size),
                "drawn" => {
                    let far = |i: usize| p.mask_points.iter().map(|q| q[i].abs()).fold(0.0, f32::max) * p.mask_size * 2.0;
                    (far(0), far(1))
                }
                _ => (p.mask_size * w.min(h) / w, p.mask_size * w.min(h) / h),
            };
            if mx > 0.0 {
                self.bounds.push(Bounds { id: d.clip.id.clone(), x: 0.5 + p.mask_x / 2.0, y: 0.5 + p.mask_y / 2.0, w: mx, h: my, rotation: p.mask_rotation, corners: None });
            }
        } else if !d.behind {
            let m = crate::plane::forward(p, half);
            let corner = |x, y| crate::plane::put(&m, (x, y)).map(|q| [(cx + q.0 as f32) / w, (cy + q.1 as f32) / h]);
            let all = || Some([corner(-1.0, -1.0)?, corner(1.0, -1.0)?, corner(1.0, 1.0)?, corner(-1.0, 1.0)?]);
            let corners = if leaning { all() } else { None };
            self.bounds.push(Bounds { id: d.clip.id.clone(), x: cx / w, y: cy / h, w: rw / w, h: rh / h, rotation: p.rotation, corners });
        }
        let view = match &img {
            Some(i) => self.upload(&d.clip.id, i)?,
            None if joined.is_some() => joined.unwrap(),
            // Soften it before the mask cuts it out, so that nothing sharp shows at the edge.
            None if blur > 0.3 => {
                soften(self, enc, film, target, 4);
                self.targets[4].clone()
            }
            None => self.targets[film].clone(),
        };
        let (later, flow) = match &between {
            Some(b) => (self.upload(&format!("{} next", d.clip.id), &b.next)?, self.upload(&format!("{} flow", d.clip.id), &b.flow)?),
            None => (view.clone(), view.clone()),
        };
        let people = match &d.people {
            Some(m) => self.upload(&format!("{} people", d.clip.id), m)?,
            None => view.clone(),
        };
        let makeup = match &d.makeup {
            Some(m) => Some(self.upload(&format!("{} makeup", d.clip.id), m)?),
            None => None,
        };
        // A look whose file was deleted changes nothing.
        let look = if p.lut.is_empty() { None } else { crate::lut::get(&p.lut) };
        let table = match &look {
            Some(l) => self.upload(&format!("{} look", p.lut), l)?,
            None => view.clone(),
        };
        let (sin, cos) = p.rotation.to_radians().sin_cos();
        let u = LayerUniform {
            canvas: [w, h, seconds(t - d.clip.start) as f32, d.look.0],
            rect: [cx, cy, half.0, half.1],
            rot: [cos, sin, img.as_ref().map_or(0, |i| i.quarter_turns) as f32, p.opacity],
            flip: [p.flip_h as u8 as f32, p.flip_v as u8 as f32, index(EFFECTS, &p.effect), p.effect_amount],
            crop: p.crop,
            adj0: [p.brightness, p.contrast, p.saturation, p.temperature],
            adj1: [p.tint, p.highlights, p.shadows, p.vignette],
            adj2: [p.grain, index(FILTERS, &p.filter), p.filter_amount, if p.chroma { p.chroma_range } else { -1.0 }],
            mask: [index(MASKS, &p.mask), p.mask_size, p.mask_feather, p.mask_invert as u8 as f32],
            key: [p.chroma_color[0], p.chroma_color[1], p.chroma_color[2], if d.people.is_none() { 0.0 } else if p.cutout { 1.0 } else { 2.0 }],
            look: d.look.1,
            more: [p.sharpen, p.smooth, p.mixer.iter().flatten().any(|v| *v != 0.0) as u8 as f32, (p.curves != [STRAIGHT; 4]) as u8 as f32],
            place: {
                let (sin, cos) = p.mask_rotation.to_radians().sin_cos();
                [p.mask_x, p.mask_y, cos, sin]
            },
            mixer: std::array::from_fn(|i| {
                let ([a, b, c], strength) = (p.mixer[i], if look.is_some() { p.lut_amount } else { 0.0 });
                [a, b, c, [strength, d.warps.len() as f32, between.as_ref().map_or(0.0, |b| b.at), p.mask_points.len() as f32, makeup.is_some() as u8 as f32, p.makeup[3]][i]]
            }),
            curves: std::array::from_fn(|i| [p.curves[1][i], p.curves[2][i], p.curves[3][i], p.curves[0][i]]),
            warps: std::array::from_fn(|i| d.warps.get(i).copied().unwrap_or_default()),
            corners: std::array::from_fn(|i| {
                let c = |i: usize| p.mask_points.get(i).copied().unwrap_or_default();
                let (a, b) = (c(i * 2), c(i * 2 + 1));
                [a[0], a[1], b[0], b[1]]
            }),
            makeup: std::array::from_fn(|i| {
                let [r, g, b] = p.makeup_colors[i];
                [r, g, b, p.makeup[i]]
            }),
            bands: d.body.bands,
            plane: match crate::plane::back(p, half).filter(|_| leaning) {
                Some(m) => std::array::from_fn(|c| [m[0][c] as f32, m[1][c] as f32, m[2][c] as f32, (c == 0) as u8 as f32]),
                None => [[0.0; 4]; 3],
            },
            behind: d.gone.as_ref().map_or([[0.0; 4]; 3], |g| g.places),
            wheels: std::array::from_fn(|i| {
                let [x, y, light] = p.wheels[i];
                // Red, green and blue, a third of a turn apart: together they add no light.
                let to = |turn: f32| (x * turn.cos() + y * turn.sin()) * 0.25 + light * 0.3;
                let third = std::f32::consts::TAU / 3.0;
                [to(0.0), to(third), to(third * 2.0), (p.wheels != [[0.0; 3]; 3]) as u8 as f32]
            }),
            keying: [p.chroma_soft, p.chroma_spill, 0.0, 0.0],
            rows: {
                let [was, mut to] = d.body.rows;
                to[3] = p.round;
                [was, to]
            },
        };
        let plain = !self.thorough && u.is_plain();
        let gone = match &d.gone {
            Some(g) => Some([
                self.upload(&format!("{} plate", d.clip.id), &g.plate)?,
                self.upload(&format!("{} painted", d.clip.id), &g.painted)?,
                self.upload(&format!("{} tints", d.clip.id), &g.tints)?,
            ]),
            None => None,
        };
        let layer = if plain { &self.plain[0] } else { &self.layer };
        let [plate, painted, tints] = gone.unwrap_or_else(|| [view.clone(), view.clone(), view.clone()]);
        let mut tex = vec![(2, &view), (5, &people), (6, &table), (7, &later), (8, &flow), (9, makeup.as_ref().unwrap_or(&view)), (10, &plate), (11, &painted), (12, &tints), (13, &view)];
        if u.key[3] > 1.5 {
            if self.soft.is_empty() {
                self.soft = (0..2).map(|_| self.texture(self.size.0, self.size.1, self.last.is_some(), wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default())).collect();
            }
            self.pass_to(enc, &self.behind, &self.soft[0], bytemuck::bytes_of(&u), &tex);
            // As parts of the picture's height, whatever shape it is drawn into here.
            let k = p.portrait * 0.05 / 16.0;
            self.pass_to(enc, &self.blur, &self.soft[1], bytemuck::bytes_of(&[k / d.look.0, 0.0, 0.0, 0.0]), &[(2, &self.soft[0])]);
            self.pass_to(enc, &self.blur, &self.soft[0], bytemuck::bytes_of(&[0.0, k, 0.0, 0.0]), &[(2, &self.soft[1])]);
            tex[9].1 = &self.soft[0];
        }
        let dressed = (p.outline > 0.0 || p.shade > 0.0) && !under && !d.behind;
        let way = if p.motion_blur > 0.0 && !under && !d.behind { self.way(p, d.clip, t, frame, (bw, bh)) } else { None };
        if !dressed && way.is_none() {
            self.pass(enc, layer, target, bytemuck::bytes_of(&u), &tex);
            if blur > 0.3 && !under {
                soften(self, enc, target, 4, target);
            }
            return Ok(());
        }
        if self.extra.is_empty() {
            // Shadows are so soft that a quarter of the size is enough.
            let small = (self.size.0.div_ceil(4), self.size.1.div_ceil(4));
            self.extra = [self.size, self.size, small, small].map(|s| self.texture(s.0, s.1, self.last.is_some(), wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default())).into();
        }
        let (mut now, scratch, to) = (&self.extra[0], &self.targets[4], &self.targets[target]);
        let blurred = |enc: &mut wgpu::CommandEncoder, from: &wgpu::TextureView, by: &wgpu::TextureView, into: &wgpu::TextureView, reach: f32| {
            let k = reach / 16.0;
            self.pass_to(enc, &self.blur, by, bytemuck::bytes_of(&[k / w, 0.0, 0.0, 0.0]), &[(2, from)]);
            self.pass_to(enc, &self.blur, into, bytemuck::bytes_of(&[0.0, k / h, 0.0, 0.0]), &[(2, by)]);
        };
        self.pass_to(enc, layer, now, bytemuck::bytes_of(&u), &tex);
        if blur > 0.3 {
            blurred(enc, now, scratch, now, blur);
        }
        if dressed {
            let into = if way.is_some() { &self.extra[1] } else { to };
            let unit = w.min(h);
            if p.shade > 0.0 {
                blurred(enc, now, &self.extra[2], &self.extra[3], unit * (0.02 + 0.04 * p.shade));
            }
            let [r, g, b] = p.outline_color;
            let away = unit * 0.012 * p.shade;
            let how = [[p.outline * unit * 0.04, p.shade * 0.75, away, away], [r, g, b, w], [h, 0.0, 0.0, 0.0]];
            // Nothing is drawn further from the picture than this.
            let m = crate::plane::forward(p, half);
            let corners: Option<Vec<_>> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].iter().map(|c| crate::plane::put(&m, *c)).collect();
            let area = corners.map(|c| {
                let reach = blur + how[0][0] + if p.shade > 0.0 { unit * (0.02 + 0.04 * p.shade) + away } else { 0.0 } + 2.0;
                let side = |v: fn(&(f64, f64)) -> f64, at: f32, most: u32| {
                    let (lo, hi) = c.iter().map(v).fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
                    let lo = ((at + lo as f32 - reach).floor().max(0.0) as u32).min(most);
                    (lo, ((at + hi as f32 + reach).ceil().max(0.0) as u32).min(most).saturating_sub(lo))
                };
                let ((x, w), (y, h)) = (side(|c| c.0, cx, self.size.0), side(|c| c.1, cy, self.size.1));
                [x, y, w, h]
            });
            self.pass_in(enc, &self.dress, into, bytemuck::bytes_of(&how), &[(2, now), (3, &self.extra[3]), (4, &self.extra[3])], area);
            now = into;
        }
        if let Some(way) = way {
            self.pass_to(enc, &self.smear, to, bytemuck::bytes_of(&way), &[(2, now)]);
        }
        Ok(())
    }

    /// Where what is at each pixel is halfway through the exposure and at its end, unless nothing
    /// moves. It ends before the next frame: a jump there is not a movement.
    fn way(&self, now: &Props, clip: &Clip, t: Time, frame: Time, (bw, bh): (f32, f32)) -> Option<[[f32; 4]; 6]> {
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        fn put<'a>(p: &'a Props, (bw, bh, w, h): (f32, f32, f32, f32)) -> (&'a Props, (f32, f32), (f32, f32)) {
            (p, ((bw * p.scale / 2.0).max(0.5), (bh * p.scale / 2.0).max(0.5)), (w * (0.5 + p.x), h * (0.5 + p.y)))
        }
        let size = (bw, bh, w, h);
        let later = |part: f64| {
            let then = animated(clip, t + (frame as f64 * 0.98 * part * now.motion_blur as f64) as Time);
            crate::plane::moved(put(now, size), put(&then, size))
        };
        let (half, end) = (later(0.5)?, later(1.0)?);
        let still = [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)].iter().all(|c| {
            let c = (c.0 as f64, c.1 as f64);
            [&half, &end].iter().all(|m| crate::plane::put(m, c).is_some_and(|q| (q.0 - c.0).abs() + (q.1 - c.1).abs() < 0.3))
        });
        let column = |m: &crate::plane::Matrix, c: usize| [m[0][c] as f32, m[1][c] as f32, m[2][c] as f32, [w, h, 0.0][c]];
        (!still).then(|| std::array::from_fn(|i| column(if i < 3 { &half } else { &end }, i % 3)))
    }

    fn pass(&self, enc: &mut wgpu::CommandEncoder, pipe: &wgpu::RenderPipeline, target: usize, uniform: &[u8], tex: &[(u32, &wgpu::TextureView)]) {
        self.pass_to(enc, pipe, &self.targets[target], uniform, tex);
    }

    fn pass_to(&self, enc: &mut wgpu::CommandEncoder, pipe: &wgpu::RenderPipeline, target: &wgpu::TextureView, uniform: &[u8], tex: &[(u32, &wgpu::TextureView)]) {
        self.pass_in(enc, pipe, target, uniform, tex, None);
    }

    /// Only within `area`: left, top, width and height in pixels. The rest is left empty.
    #[allow(clippy::too_many_arguments)]
    fn pass_in(&self, enc: &mut wgpu::CommandEncoder, pipe: &wgpu::RenderPipeline, target: &wgpu::TextureView, uniform: &[u8], tex: &[(u32, &wgpu::TextureView)], area: Option<[u32; 4]>) {
        let buf = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: uniform,
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let mut entries = vec![
            wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
        ];
        for (binding, v) in tex {
            entries.push(wgpu::BindGroupEntry { binding: *binding, resource: wgpu::BindingResource::TextureView(v) });
        }
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: match tex {
                [_] => &self.layout2,
                [_, (5, _), ..] => &self.layout_layer,
                _ => &self.layout4,
            },
            entries: &entries,
        });
        let mut rp = Self::begin(enc, target, wgpu::Color::TRANSPARENT);
        rp.set_pipeline(pipe);
        rp.set_bind_group(0, &group, &[]);
        if let Some([x, y, w, h]) = area {
            if w == 0 || h == 0 {
                return;
            }
            rp.set_scissor_rect(x, y, w, h);
        }
        rp.draw(0..3, 0..1);
    }

    fn begin<'e>(enc: &'e mut wgpu::CommandEncoder, view: &wgpu::TextureView, clear: wgpu::Color) -> wgpu::RenderPass<'e> {
        enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(clear), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        })
    }

    /// Asks for everything `tracks` show at `t`.
    fn plan<'a>(&mut self, p: &'a Project, tracks: &'a [Track], t: Time, pool: &mut FramePool, step: Time) -> Vec<Planned<'a>> {
        let mut plan = vec![];
        for track in tracks.iter().filter(|t| !t.hidden && t.kind != TrackKind::Audio) {
            let Some(s) = shown_at(track, t) else { continue };
            let incoming = self.prepare(p, s.clip, t, pool, step);
            let outgoing = s.outgoing.map(|c| self.prepare(p, c, t, pool, step));
            plan.push((incoming, outgoing, s.transition, p.backdrop > 0.0 && track.kind == TrackKind::Main));
        }
        if step != 0 {
            let soon = t + FLICKS;
            for c in tracks.iter().filter(|t| !t.hidden).flat_map(|t| &t.clips) {
                let from = c.start - c.transition.as_ref().map_or(0, |t| t.duration / 2);
                if from <= t || from > soon {
                    continue;
                }
                // The first pictures of joined clips are those at the moment it begins.
                let first = |c: &Clip, at: Time| match &c.content {
                    Content::Media { asset, .. } => {
                        let a = &p.assets[asset];
                        Some((c.id.clone(), a, c.source_time(at).clamp(0, (a.duration - 1).max(0))))
                    }
                    _ => None,
                };
                if let Content::Film { tracks, from: inner } = &c.content {
                    let all = tracks.iter().filter(|t| !t.hidden && t.kind != TrackKind::Audio).flat_map(|t| &t.clips);
                    for (id, a, at) in all.filter(|c| (c.start..c.end()).contains(inner)).filter_map(|c| first(c, *inner)) {
                        pool.warm(&id, a, at);
                    }
                } else if let Some((id, a, at)) = first(c, from) {
                    pool.warm(&id, a, at);
                }
            }
        }
        plan
    }

    /// Puts what was planned on top of target 0; answers with the target that has it all.
    fn compose(&mut self, enc: &mut wgpu::CommandEncoder, p: &Project, plan: Vec<Planned>, t: Time, errors: &mut Vec<String>) -> usize {
        let mut acc = 0;
        let mut layers = vec![];
        for (mut incoming, mut outgoing, transition, backdrop) in plan {
            if backdrop && !self.clear && let Some(b) = incoming.backdrop(p.backdrop, self.size) {
                let old = outgoing.as_mut().and_then(|o| o.backdrop(p.backdrop, self.size));
                let mix = old.is_some().then(|| ("dissolve", transition.map_or(1.0, |t| t.1)));
                layers.push((b, old, mix));
            }
            layers.push((incoming, outgoing, transition));
        }
        for (incoming, outgoing, transition) in layers {
            let blend = index(BLENDS, &incoming.props.blend);
            let mut clear = |s: &Self, target| drop(Self::begin(enc, &s.targets[target], wgpu::Color::TRANSPARENT));
            clear(self, 2);
            clear(self, 3);
            if let Err(e) = self.draw(enc, p, incoming, t, 2, acc, errors) {
                errors.push(e);
            }
            let (kind, progress) = transition.map_or((-1.0, 0.0), |(k, p)| (index(TRANSITIONS, k), p));
            if let Some(o) = outgoing
                && let Err(e) = self.draw(enc, p, o, t, 3, acc, errors)
            {
                errors.push(e);
            }
            let u = [kind, progress, blend, self.size.0 as f32 / self.size.1 as f32];
            let comp = if !self.thorough && transition.is_none() && blend == 0.0 { &self.plain[1] } else { &self.comp };
            self.pass(enc, comp, 1 - acc, bytemuck::bytes_of(&u), &[(2, &self.targets[2]), (3, &self.targets[acc]), (4, &self.targets[3])]);
            acc = 1 - acc;
        }
        acc
    }

    /// Draws joined clips by themselves, on nothing.
    fn film(&mut self, enc: &mut wgpu::CommandEncoder, p: &Project, plan: Vec<Planned>, t: Time, errors: &mut Vec<String>) -> wgpu::TextureView {
        if self.inner.is_empty() {
            let (w, h) = self.size;
            self.inner = (0..5).map(|_| self.texture(w, h, self.last.is_some(), wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default())).collect();
        }
        std::mem::swap(&mut self.targets, &mut self.inner);
        // Only the whole can be taken hold of.
        let known = self.bounds.len();
        drop(Self::begin(enc, &self.targets[0], wgpu::Color::TRANSPARENT));
        let at = self.compose(enc, p, plan, t, errors);
        self.bounds.truncate(known);
        let view = self.targets[at].clone();
        std::mem::swap(&mut self.targets, &mut self.inner);
        view
    }

    /// Renders the project at `t`. `step` is the distance to the expected next frame
    /// (0 when scrubbing). Clips that cannot be read are skipped and reported.
    pub fn render(&mut self, p: &Project, t: Time, size: (u32, u32), pool: &mut FramePool, step: Time) -> Res<(Frame, Vec<String>)> {
        let errors = self.paint(p, t, size, pool, step)?;
        Ok((self.read()?, errors))
    }

    /// The same, but the picture stays in the graphics memory, for `read` or `show`.
    pub fn paint(&mut self, p: &Project, t: Time, size: (u32, u32), pool: &mut FramePool, step: Time) -> Res<Vec<String>> {
        let turn = Turn::take(self.software);
        self.resize(size.0, size.1)?;
        drop(turn);
        self.tick += 1;
        self.bounds.clear();
        let mut errors = vec![];
        let plan = self.plan(p, &p.tracks, t, pool, step);
        let _turn = Turn::take(self.software);
        let mut enc = self.device.create_command_encoder(&Default::default());
        let [r, g, b] = p.background.map(f64::from);
        let behind = if self.clear { wgpu::Color::TRANSPARENT } else { wgpu::Color { r, g, b, a: 1.0 } };
        drop(Self::begin(&mut enc, &self.targets[0], behind));
        let mut acc = self.compose(&mut enc, p, plan, t, &mut errors);
        if let Some(last) = &self.last {
            self.pass(&mut enc, last, 1 - acc, &[0; 16], &[(2, &self.targets[acc])]);
            acc = 1 - acc;
        }
        self.queue.submit([enc.finish()]);
        self.done = acc;
        let tick = self.tick;
        self.uploads.retain(|_, u| u.used + 30 > tick);
        Ok(errors)
    }

    /// Shows what was painted in a window of the system.
    pub fn show(&mut self, screen: &mut Screen) -> Res<()> {
        let bad = |e: &str| format!("cannot draw into the window: {e}");
        // OpenGL drivers often refuse a second user of a window; copying always works.
        if self.chosen.get_info().backend != wgpu::Backend::Vulkan {
            return Err(bad("only done with Vulkan"));
        }
        if screen.made.as_ref().is_none_or(|m| m.0 != self.number) {
            screen.made = None;
            let target = screen.target().ok_or(bad("not on this system"))?;
            // SAFETY: the window outlives `screen`, see there.
            let surface = unsafe { self.instance.create_surface_unsafe(target) }.map_err(|e| bad(&e.to_string()))?;
            (screen.made, screen.fits) = (Some((self.number, surface)), false);
        }
        let surface = &screen.made.as_ref().unwrap().1;
        if !screen.fits {
            let can = surface.get_capabilities(&self.chosen);
            if !can.formats.contains(&FORMAT) || !can.usages.contains(wgpu::TextureUsages::RENDER_ATTACHMENT) {
                return Err(bad("unsupported"));
            }
            let mut config = surface.get_default_config(&self.chosen, screen.size.0, screen.size.1).ok_or(bad("unsupported"))?;
            config.format = FORMAT;
            // Never wait for the screen: the clock says when a picture is due.
            if can.present_modes.contains(&wgpu::PresentMode::Mailbox) {
                config.present_mode = wgpu::PresentMode::Mailbox;
            }
            let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
            surface.configure(&self.device, &config);
            if let Some(e) = pollster::block_on(scope.pop()) {
                return Err(bad(&e.to_string()));
            }
            screen.fits = true;
        }
        use wgpu::CurrentSurfaceTexture as Got;
        let picture = match surface.get_current_texture() {
            Got::Success(t) | Got::Suboptimal(t) => t,
            // Nobody is looking right now.
            Got::Timeout | Got::Occluded => return Ok(()),
            _ => return Err(bad("it was lost")),
        };
        let mut enc = self.device.create_command_encoder(&Default::default());
        self.pass_to(&mut enc, &self.show, &picture.texture.create_view(&Default::default()), &[0; 16], &[(2, &self.targets[self.done])]);
        self.queue.submit([enc.finish()]);
        self.queue.present(picture);
        // So that it is known how long pictures take, and they do not pile up.
        self.device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| bad(&e.to_string()))?;
        Ok(())
    }

    /// The painted picture, in ordinary memory.
    pub fn read(&mut self) -> Res<Frame> {
        let leaving = self.send_out()?;
        self.receive(leaving)
    }

    /// Lets the painted picture leave the graphics memory without waiting for it, so that the
    /// next can be painted meanwhile. `receive` waits.
    pub fn send_out(&mut self) -> Res<Leaving> {
        let _turn = Turn::take(self.software);
        let (w, h) = self.size;
        let picture = self.output.get(self.done).ok_or("nothing was drawn")?;
        let row = (w * if self.last.is_some() { 8 } else { 4 }).next_multiple_of(256);
        let buf = self.spare.pop().unwrap_or_else(|| {
            self.device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: row as u64 * h as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            })
        });
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            picture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None },
            },
            picture.size(),
        );
        let work = self.queue.submit([enc.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        buf.map_async(wgpu::MapMode::Read, .., move |r| drop(tx.send(r)));
        Ok(Leaving { buf, row, size: self.size, work, rx })
    }

    /// Waits for a picture that was sent out.
    pub fn receive(&mut self, Leaving { buf, row, size, work, rx }: Leaving) -> Res<Frame> {
        let _turn = Turn::take(self.software);
        self.device
            .poll(wgpu::PollType::Wait { submission_index: work, timeout: None })
            .map_err(|e| format!("graphics driver error: {e}"))?;
        rx.recv().map_err(|e| e.to_string())?.map_err(|e| format!("graphics driver error: {e}"))?;
        let mut data = Vec::with_capacity((size.0 * size.1 * if self.screen { 4 } else { 8 }) as usize);
        {
            let view = buf.get_mapped_range(..).map_err(|e| format!("graphics driver error: {e}"))?;
            for line in view.chunks(row as usize) {
                if self.last.is_some() && self.screen {
                    data.extend(line[..size.0 as usize * 8].chunks_exact(2).map(|b| (whole(u16::from_le_bytes([b[0], b[1]])) >> 8) as u8));
                } else if self.last.is_some() {
                    data.extend(line[..size.0 as usize * 8].chunks_exact(2).flat_map(|b| whole(u16::from_le_bytes([b[0], b[1]])).to_le_bytes()));
                } else {
                    data.extend_from_slice(&line[..size.0 as usize * 4]);
                }
            }
        }
        buf.unmap();
        if size == self.size {
            self.spare.push(buf);
        }
        Ok(Frame { width: size.0, height: size.1, data })
    }
}

/// A 16-bit float from 0 to 1 as a whole number up to 65535.
fn whole(b: u16) -> u16 {
    static ALL: std::sync::OnceLock<Vec<u16>> = std::sync::OnceLock::new();
    let all = ALL.get_or_init(|| {
        (0..=0x3c00u32)
            .map(|b| {
                let (e, m) = (b >> 10, (b & 0x3ff) as f32 / 1024.0);
                let v = if e == 0 { m / 16_384.0 } else { (1.0 + m) * (e as f32 - 15.0).exp2() };
                (v * 65_535.0).round() as u16
            })
            .collect()
    });
    all.get(b as usize).copied().unwrap_or(if b < 0x7c01 { u16::MAX } else { 0 })
}

/// Largest even size with the canvas' shape whose short edge is at most `short`.
pub fn fit_size(p: &Project, short: u32) -> (u32, u32) {
    let k = short as f64 / p.width.min(p.height) as f64;
    let even = |v: u32| ((v as f64 * k / 2.0).round() as u32 * 2).max(2);
    (even(p.width), even(p.height))
}
