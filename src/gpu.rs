use crate::fx::{Stroke, CAPACITY};
use std::mem::size_of;
use windows::{
    core::{s, Interface, Result},
    Win32::{
        Foundation::{BOOL, HMODULE, HWND},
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
    canvas: Option<Canvas>,
    composition: Option<Composition>,
}

struct Canvas {
    target: ID3D11RenderTargetView,
    swap: IDXGISwapChain,
}

impl Canvas {
    fn new(device: &ID3D11Device, swap: IDXGISwapChain) -> Result<Self> {
        unsafe {
            let texture: ID3D11Texture2D = swap.GetBuffer(0)?;
            let mut view = None;
            device.CreateRenderTargetView(&texture, None, Some(&mut view))?;
            Ok(Self {
                target: view.unwrap(),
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

    fn surface(w: u32, h: u32) -> Result<(ID3D11Device, ID3D11DeviceContext, IDXGISwapChain)> {
        unsafe {
            let (mut device, mut ctx) = (None, None);
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&[D3D_FEATURE_LEVEL_11_0]),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                Some(&mut ctx),
            )?;
            let device = device.unwrap();
            let swap = Self::swap_chain(&device, w, h)?;
            Ok((device, ctx.unwrap(), swap))
        }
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
            root.SetContent(&swap)?;
            target.SetRoot(&root)?;
            compositor.Commit()?;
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
            Ok(Self {
                context,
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
                c.root.SetContent(&canvas.swap)?;
                c.device.Commit()?;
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

    pub fn draw(&self, strokes: &[Stroke]) -> Result<()> {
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
            let target = &self.canvas()?.target;
            ctx.OMSetRenderTargets(Some(&[Some(target.clone())]), None);
            ctx.ClearRenderTargetView(target, &clear);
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
    pub fn present(&self) -> Result<()> {
        unsafe { self.canvas()?.swap.Present(1, DXGI_PRESENT(0)).ok() }
    }
}

#[cfg(test)]
#[path = "preview.rs"]
mod preview;
