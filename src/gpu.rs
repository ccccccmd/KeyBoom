use crate::fx::{Stroke, CAPACITY};
use std::mem::size_of;
use windows::{
    core::{s, Interface, Result},
    Win32::{
        Foundation::{BOOL, HMODULE, HWND, RECT},
        Graphics::{
            Direct3D::{
                D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0,
                D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP,
            },
            Direct3D11::*,
            DirectComposition::*,
            Dxgi::{Common::*, *},
        },
    },
};

const VS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/vs.bin"));
const PS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/ps.bin"));

pub struct Gpu {
    context: ID3D11DeviceContext,
    stream: ID3D11Buffer,
    peak_loaded: bool,
    canvas: Option<Canvas>,
    composition: Option<Composition>,
    partial: Option<ID3D11DeviceContext1>,
}

struct Canvas {
    target: ID3D11RenderTargetView,
    swap: IDXGISwapChain,
    flip: Option<IDXGISwapChain1>,
    attached: bool,
    damage: Damage,
}

// FLIP_SEQUENTIAL has two buffers. Erase the previous image on the desktop
// AND the older one in the rotating back buffer. Never rely on discarded
// contents on a new swap chain, after an aborted draw, or after a mode change.
#[derive(Default)]
struct Damage {
    history: [Option<RECT>; 2],
    next: Option<RECT>,
    dirty: Option<RECT>,
}

fn envelope(strokes: &[Stroke], (w, h): (u32, u32)) -> Option<RECT> {
    let [mut l, mut t, mut r, mut b] = strokes.first()?.bounds();
    for s in &strokes[1..] {
        let [x, y, u, v] = s.bounds();
        l = l.min(x);
        t = t.min(y);
        r = r.max(u);
        b = b.max(v);
    }
    let (sx, sy) = (w as f32 / 960., h as f32 / 540.);
    let rect = RECT {
        left: ((l * sx).floor() as i32 - 1).max(0),
        top: ((t * sy).floor() as i32 - 1).max(0),
        right: ((r * sx).ceil() as i32 + 1).min(w as i32),
        bottom: ((b * sy).ceil() as i32 + 1).min(h as i32),
    };
    (rect.left < rect.right && rect.top < rect.bottom).then_some(rect)
}
impl Damage {
    fn start(&mut self, next: Option<RECT>) {
        self.dirty = match (next, self.history, self.next) {
            (Some(a), [Some(b), Some(c)], None) => Some(RECT {
                left: a.left.min(b.left).min(c.left),
                top: a.top.min(b.top).min(c.top),
                right: a.right.max(b.right).max(c.right),
                bottom: a.bottom.max(b.bottom).max(c.bottom),
            }),
            _ => None,
        };
        self.next = next;
    }
    fn presented(&mut self) {
        self.history = [self.next.take(), self.history[0]];
        self.dirty = None;
    }
}

impl Canvas {
    fn new(device: &ID3D11Device, swap: IDXGISwapChain) -> Result<Self> {
        unsafe {
            let texture: ID3D11Texture2D = swap.GetBuffer(0)?;
            let mut view = None;
            device.CreateRenderTargetView(&texture, None, Some(&mut view))?;
            Ok(Self {
                target: view.unwrap(),
                flip: swap.cast().ok(),
                attached: false,
                damage: Damage::default(),
                swap,
            })
        }
    }
}

struct Composition {
    device: IDCompositionDevice,
    _target: IDCompositionTarget,
    root: IDCompositionVisual,
    size: (u32, u32),
}

impl Gpu {
    pub fn new(window: HWND, w: u32, h: u32) -> Result<Self> {
        unsafe {
            let desc = DXGI_SWAP_CHAIN_DESC {
                BufferDesc: DXGI_MODE_DESC {
                    Width: w,
                    Height: h,
                    Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    ..Default::default()
                },
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                OutputWindow: window,
                Windowed: BOOL(1),
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                ..Default::default()
            };
            let (mut device, mut swap, mut ctx) = (None, None, None);
            D3D11CreateDeviceAndSwapChain(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&[D3D_FEATURE_LEVEL_11_0]),
                D3D11_SDK_VERSION,
                Some(&desc),
                Some(&mut swap),
                Some(&mut device),
                None,
                Some(&mut ctx),
            )?;
            Self::pipeline(device.unwrap(), ctx.unwrap(), swap.unwrap(), w, h, None)
        }
    }

    pub(crate) fn device() -> Result<(ID3D11Device, ID3D11DeviceContext)> {
        Self::device_with_flags(D3D11_CREATE_DEVICE_BGRA_SUPPORT)
    }

    fn device_with_flags(
        flags: D3D11_CREATE_DEVICE_FLAG,
    ) -> Result<(ID3D11Device, ID3D11DeviceContext)> {
        unsafe {
            let (mut device, mut ctx) = (None, None);
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                flags,
                Some(&[D3D_FEATURE_LEVEL_11_0]),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut ctx),
            )?;
            Ok((device.unwrap(), ctx.unwrap()))
        }
    }

    fn surface(w: u32, h: u32) -> Result<(ID3D11Device, ID3D11DeviceContext, IDXGISwapChain)> {
        // A corner is at most 480 x 360 even at 200% scale. Its tiny draw
        // queue needs no extra driver workers. Keep hardware acceleration
        // and the standard flags for larger surfaces and as a fallback.
        let (device, context) = if w <= 480 && h <= 360 {
            Self::device_with_flags(
                D3D11_CREATE_DEVICE_BGRA_SUPPORT
                    | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS,
            )
            .or_else(|_| Self::device())?
        } else {
            Self::device()?
        };
        let swap = Self::swap_chain(&device, w, h)?;
        Ok((device, context, swap))
    }

    fn swap_chain(device: &ID3D11Device, w: u32, h: u32) -> Result<IDXGISwapChain> {
        unsafe {
            let dxgi: IDXGIDevice = device.cast()?;
            let factory: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: w,
                Height: h,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                ..Default::default()
            };
            factory
                .CreateSwapChainForComposition(device, &desc, None)?
                .cast()
        }
    }

    pub fn desktop(window: HWND, w: u32, h: u32) -> Result<Self> {
        unsafe {
            let (device, ctx, swap) = Self::surface(w, h)?;
            let dxgi: IDXGIDevice = device.cast()?;
            let compositor: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
            let target = compositor.CreateTargetForHwnd(window, true)?;
            let root = compositor.CreateVisual()?;
            target.SetRoot(&root)?;
            let composition = Composition {
                device: compositor,
                _target: target,
                root,
                size: (w, h),
            };
            Self::pipeline(device, ctx, swap, w, h, Some(composition))
        }
    }

    fn pipeline(
        device: ID3D11Device,
        context: ID3D11DeviceContext,
        swap: IDXGISwapChain,
        w: u32,
        h: u32,
        composition: Option<Composition>,
    ) -> Result<Self> {
        unsafe {
            device.cast::<IDXGIDevice1>()?.SetMaximumFrameLatency(1)?;
            let canvas = Canvas::new(&device, swap)?;
            let mut stream = None;
            device.CreateBuffer(
                &D3D11_BUFFER_DESC {
                    ByteWidth: (CAPACITY * size_of::<Stroke>()) as u32,
                    Usage: D3D11_USAGE_DYNAMIC,
                    BindFlags: D3D11_BIND_VERTEX_BUFFER.0 as u32,
                    CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                    ..Default::default()
                },
                None,
                Some(&mut stream),
            )?;
            let (mut vs, mut ps, mut layout) = (None, None, None);
            device.CreateVertexShader(VS, None, Some(&mut vs))?;
            device.CreatePixelShader(PS, None, Some(&mut ps))?;
            let component = |name, format, offset| D3D11_INPUT_ELEMENT_DESC {
                SemanticName: name,
                Format: format,
                AlignedByteOffset: offset,
                InputSlotClass: D3D11_INPUT_PER_INSTANCE_DATA,
                InstanceDataStepRate: 1,
                ..Default::default()
            };
            device.CreateInputLayout(
                &[
                    component(s!("POSITION"), DXGI_FORMAT_R32G32B32A32_FLOAT, 0),
                    component(s!("COLOR"), DXGI_FORMAT_R32G32B32A32_FLOAT, 16),
                    component(s!("TEXCOORD"), DXGI_FORMAT_R32G32_FLOAT, 32),
                ],
                VS,
                Some(&mut layout),
            )?;
            context.IASetInputLayout(layout.as_ref());
            context.IASetVertexBuffers(
                0,
                1,
                Some(&stream),
                Some(&(size_of::<Stroke>() as u32)),
                Some(&0),
            );
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            context.VSSetShader(vs.as_ref(), None);
            context.PSSetShader(ps.as_ref(), None);
            context.RSSetViewports(Some(&[D3D11_VIEWPORT {
                Width: w as f32,
                Height: h as f32,
                MaxDepth: 1.0,
                ..Default::default()
            }]));
            let mut raster = None;
            device.CreateRasterizerState(
                &D3D11_RASTERIZER_DESC {
                    FillMode: D3D11_FILL_SOLID,
                    CullMode: D3D11_CULL_NONE,
                    DepthClipEnable: BOOL(1),
                    ..Default::default()
                },
                Some(&mut raster),
            )?;
            context.RSSetState(raster.as_ref());
            let mut blend = None;
            let mut config = D3D11_BLEND_DESC::default();
            config.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: BOOL(1),
                SrcBlend: D3D11_BLEND_ONE,
                DestBlend: D3D11_BLEND_ONE,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_ONE,
                DestBlendAlpha: D3D11_BLEND_ONE,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: 15,
            };
            device.CreateBlendState(&config, Some(&mut blend))?;
            context.OMSetBlendState(blend.as_ref(), None, u32::MAX);
            let partial = composition.as_ref().and_then(|_| context.cast().ok());
            Ok(Self {
                partial,
                context,
                peak_loaded: false,
                canvas: Some(canvas),
                stream: stream.unwrap(),
                composition,
            })
        }
    }

    // Only detach a transparent, hidden desktop surface. The immediate context
    // retains the input layout, shaders and stream, but must not retain the RTV.
    pub(crate) fn park(&mut self, trim: bool) -> Result<()> {
        let (Some(c), Some(canvas)) = (&self.composition, &self.canvas) else {
            return Ok(());
        };
        unsafe {
            let cache = if trim {
                Some(self.context.GetDevice()?.cast::<IDXGIDevice3>()?)
            } else {
                None
            };
            c.root.SetContent(None)?;
            if let Err(err) = c.device.Commit() {
                let _ = c.root.SetContent(&canvas.swap);
                return Err(err);
            }
            self.context.OMSetRenderTargets(None, None);
            self.canvas = None;
            self.context.Flush();
            if let Some(cache) = cache {
                cache.Trim();
            }
        }
        Ok(())
    }

    pub(crate) fn parked(&self) -> bool {
        self.canvas.is_none()
    }

    pub(crate) fn resume(&mut self) -> Result<()> {
        if let (Some(c), None) = (&self.composition, &self.canvas) {
            unsafe {
                let device = self.context.GetDevice()?;
                let (w, h) = c.size;
                let canvas = Canvas::new(&device, Self::swap_chain(&device, w, h)?)?;
                self.canvas = Some(canvas);
            }
        }
        Ok(())
    }

    fn canvas(&self) -> Result<&Canvas> {
        self.canvas
            .as_ref()
            .ok_or_else(|| windows::Win32::Foundation::E_UNEXPECTED.into())
    }

    pub(crate) fn partial_updates(&mut self, enabled: bool) {
        self.partial = if enabled && self.composition.is_some() {
            self.context.cast().ok()
        } else {
            None
        };
        if let Some(canvas) = &mut self.canvas {
            canvas.damage = Damage::default();
        }
    }

    // The context keeps these immutable resources bound across canvas parking.
    // Upload the atlas lazily on the first frame that needs it.
    fn load_peak(&mut self) -> Result<()> {
        const DDS: &[u8; 128 + 1920 * 2160] = include_bytes!("../assets/peak.dds");
        unsafe {
            let device = self.context.GetDevice()?;
            let mut texture = None;
            device.CreateTexture2D(
                &D3D11_TEXTURE2D_DESC {
                    Width: 1920,
                    Height: 2160,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_BC3_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC {
                        Count: 1,
                        Quality: 0,
                    },
                    Usage: D3D11_USAGE_IMMUTABLE,
                    BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                    ..Default::default()
                },
                Some(&D3D11_SUBRESOURCE_DATA {
                    pSysMem: DDS[128..].as_ptr().cast(),
                    SysMemPitch: 1920 / 4 * 16,
                    SysMemSlicePitch: 0,
                }),
                Some(&mut texture),
            )?;
            let (mut view, mut sampler) = (None, None);
            device.CreateShaderResourceView(&texture.unwrap(), None, Some(&mut view))?;
            device.CreateSamplerState(
                &D3D11_SAMPLER_DESC {
                    Filter: D3D11_FILTER_MIN_MAG_LINEAR_MIP_POINT,
                    AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                    ComparisonFunc: D3D11_COMPARISON_NEVER,
                    MaxAnisotropy: 1,
                    ..Default::default()
                },
                Some(&mut sampler),
            )?;
            self.context.PSSetShaderResources(0, Some(&[view]));
            self.context.PSSetSamplers(0, Some(&[sampler]));
            self.peak_loaded = true;
        }
        Ok(())
    }

    pub fn draw(&mut self, strokes: &[Stroke]) -> Result<()> {
        if !self.peak_loaded && strokes.first().is_some_and(Stroke::is_peak) {
            self.load_peak()?;
        }
        if let (Some(c), Some(canvas)) = (&self.composition, &mut self.canvas) {
            let next = if self.partial.is_some() && canvas.flip.is_some() {
                envelope(strokes, c.size)
            } else {
                None
            };
            canvas.damage.start(next);
        }
        let clear = if self.composition.is_some() {
            [0.; 4]
        } else {
            [0.012, 0.027, 0.071, 1.0]
        };
        self.draw_on(strokes, clear)
    }
    fn draw_on(&self, strokes: &[Stroke], clear: [f32; 4]) -> Result<()> {
        unsafe {
            let ctx = &self.context;
            let canvas = self.canvas()?;
            let target = &canvas.target;
            ctx.OMSetRenderTargets(Some(&[Some(target.clone())]), None);
            if let (Some(ctx1), Some(rect)) = (&self.partial, canvas.damage.dirty) {
                ctx1.ClearView(target, &clear, Some(&[rect]));
            } else {
                ctx.ClearRenderTargetView(target, &clear);
            }
            if !strokes.is_empty() {
                assert!(strokes.len() <= CAPACITY);
                let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
                ctx.Map(
                    &self.stream,
                    0,
                    D3D11_MAP_WRITE_DISCARD,
                    0,
                    Some(&mut mapped),
                )?;
                std::ptr::copy_nonoverlapping(strokes.as_ptr(), mapped.pData.cast(), strokes.len());
                ctx.Unmap(&self.stream, 0);
                ctx.DrawInstanced(4, strokes.len() as u32, 0, 0);
            }
            Ok(())
        }
    }
    pub fn present(&mut self) -> Result<()> {
        self.present_interval(1)
    }
    pub(crate) fn present_interval(&mut self, interval: u32) -> Result<()> {
        let canvas = self
            .canvas
            .as_mut()
            .ok_or(windows::Win32::Foundation::E_UNEXPECTED)?;
        unsafe {
            if let (Some(swap), Some(mut rect)) = (&canvas.flip, canvas.damage.dirty) {
                let params = DXGI_PRESENT_PARAMETERS {
                    DirtyRectsCount: 1,
                    pDirtyRects: &mut rect,
                    ..Default::default()
                };
                let result = swap.Present1(interval, DXGI_PRESENT(0), &params);
                if result == DXGI_ERROR_INVALID_CALL || result == DXGI_ERROR_UNSUPPORTED {
                    self.partial = None;
                    canvas.swap.Present(interval, DXGI_PRESENT(0)).ok()?;
                } else {
                    result.ok()?;
                }
            } else {
                canvas.swap.Present(interval, DXGI_PRESENT(0)).ok()?;
            }
            canvas.damage.presented();
            // On startup and resume the compositor must never see a buffer
            // before the first completely initialized frame has been queued.
            if let Some(c) = &self.composition {
                if !canvas.attached {
                    c.root.SetContent(&canvas.swap)?;
                    c.device.Commit()?;
                    canvas.attached = true;
                }
            }
            Ok(())
        }
    }
}

#[cfg(test)]
#[path = "preview.rs"]
mod preview;
