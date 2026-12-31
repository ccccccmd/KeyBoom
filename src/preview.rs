//! Offline capture of the production shader into a private texture. No window,
//! desktop readback, input hooks or recording code is built into the product.
use super::*;

// Exercised explicitly on a Windows desktop with a hardware GPU. Read only
// the swap chain owned by this test. No user window is captured or activated.
#[test]
#[ignore = "requires D3D11 and a composited Windows desktop"]
fn restored_canvas_matches_warm_pixels() -> Result<()> {
    use windows::{core::w, Win32::UI::WindowsAndMessaging::*};
    unsafe {
        let window = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
            w!("STATIC"),
            w!("KeyBoom isolated canvas test"),
            WS_POPUP,
            0,
            0,
            W as i32,
            H as i32,
            None,
            None,
            None,
            None,
        )?;
        let mut gpu = Gpu::desktop(window, W, H)?;
        let device = gpu.context.GetDevice()?;
        let mut staging = None;
        device.CreateTexture2D(
            &D3D11_TEXTURE2D_DESC {
                Width: W,
                Height: H,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Usage: D3D11_USAGE_STAGING,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                ..Default::default()
            },
            None,
            Some(&mut staging),
        )?;
        let staging = staging.unwrap();
        let read = |gpu: &Gpu| -> Result<Vec<u8>> {
            let color: ID3D11Texture2D = gpu.canvas()?.swap.GetBuffer(0)?;
            gpu.context.CopyResource(&staging, &color);
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            gpu.context
                .Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
            let mut image = Vec::with_capacity((W * H * 4) as usize);
            for y in 0..H {
                let start = map.pData.cast::<u8>().add((map.RowPitch * y) as usize);
                image.extend_from_slice(std::slice::from_raw_parts(start, (W * 4) as usize));
            }
            gpu.context.Unmap(&staging, 0);
            Ok(image)
        };
        for theme in [Theme::Storm, Theme::Blade] {
            let mut scene = Scene::new();
            scene.hit(Rhythm::default().next(Instant::now()), 12., theme, false);
            gpu.draw(&scene.strokes)?;
            let baseline = read(&gpu)?;
            assert!(baseline.iter().any(|c| *c != 0));
            gpu.present()?;
            for trim in [false, true] {
                gpu.draw(&[])?;
                assert!(read(&gpu)?.iter().all(|c| *c == 0));
                gpu.present()?;
                gpu.park(trim)?;
                assert!(gpu.parked());
                gpu.resume()?;
                assert_eq!(device, gpu.context.GetDevice()?);
                gpu.draw(&scene.strokes)?;
                assert!(baseline == read(&gpu)?, "pixel change after resume");
                gpu.present()?;
            }
        }
        drop(gpu);
        DestroyWindow(window)?;
    }
    Ok(())
}
use crate::{
    fx::{Scene, Theme},
    guard::Rhythm,
    input::{Hit, Input, DEMO},
};
use std::{
    io::Write,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

const W: u32 = 1600;
const H: u32 = 900;

fn score(daily: bool) -> Vec<(f32, Hit)> {
    let start = Instant::now();
    let mut rhythm = Rhythm::default();
    if daily {
        (0..30)
            .map(|i| {
                // Include 10 changes and the decaying tail before the daily burst.
                let hit = rhythm.next(start + Duration::from_millis(i * 200));
                (i as f32 * 200. - 4000., hit)
            })
            .collect()
    } else {
        let mut input = Input::new();
        DEMO.into_iter()
            .enumerate()
            .map(|(i, k)| {
                let t = i as u64 * 150;
                (t as f32, input.tap(k, Duration::from_millis(t)).unwrap())
            })
            .collect()
    }
}

#[test]
#[ignore = "writes a silent GPU preview using local FFmpeg"]
fn render() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let dest = std::path::PathBuf::from(
        std::env::var_os("KEYBOOM_PREVIEW").unwrap_or_else(|| "target/preview".into()),
    );
    std::fs::create_dir_all(&dest)?;
    let (device, context, swap) = Gpu::surface(W, H)?;
    let buffer: ID3D11Texture2D = unsafe { swap.GetBuffer(0)? };
    let mut staging = None;
    unsafe {
        device.CreateTexture2D(
            &D3D11_TEXTURE2D_DESC {
                Width: W,
                Height: H,
                ArraySize: 1,
                MipLevels: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Usage: D3D11_USAGE_STAGING,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                ..Default::default()
            },
            None,
            Some(&mut staging),
        )?;
    }
    let staging = staging.unwrap();
    let gpu = Gpu::pipeline(device, context, swap, W, H, None)?;
    let mut scene = Scene::new();
    for (name, theme) in [("storm", Theme::Storm), ("blade", Theme::Blade)] {
        let mut encoder = Command::new("ffmpeg")
            .args([
                "-nostdin",
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-f",
                "rawvideo",
                "-pixel_format",
                "bgra",
                "-video_size",
                "1600x900",
                "-framerate",
                "60",
                "-i",
                "pipe:0",
                "-c:v",
                "ffv1",
                "-level",
                "3",
                "-slices",
                "4",
                "-threads",
                "4",
                "-pix_fmt",
                "bgra",
            ])
            .arg(dest.join(format!("{name}.mkv")))
            .stdin(Stdio::piped())
            .spawn()?;
        let mut writer =
            std::io::BufWriter::with_capacity(256 * 1024, encoder.stdin.take().unwrap());
        let mut peak = 0;
        for daily in [false, true] {
            let hits = score(daily);
            let frames = if daily { 150 } else { 108 };
            if daily && std::env::var_os("KEYBOOM_F3_ONLY").is_some() {
                break;
            }
            for frame in 0..frames {
                let t = frame as f32 * 1000. / 60.;
                scene.strokes.clear();
                for &(start, hit) in hits.iter().rev() {
                    let age = t - start;
                    if age >= 0. && age < if hit.burst { 590. } else { 365. } {
                        scene.hit(hit, age, theme, false);
                    }
                }
                assert_eq!(scene.overflow, 0);
                peak = peak.max(scene.strokes.len());
                gpu.draw_on(&scene.strokes, [0.; 4])?;
                unsafe {
                    let ctx = &gpu.context;
                    ctx.CopyResource(&staging, &buffer);
                    let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
                    ctx.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
                    for y in 0..H {
                        let row = mapped
                            .pData
                            .cast::<u8>()
                            .add((mapped.RowPitch * y) as usize);
                        writer.write_all(std::slice::from_raw_parts(row, (W * 4) as usize))?;
                    }
                    ctx.Unmap(&staging, 0);
                }
            }
        }
        drop(writer);
        assert!(encoder.wait()?.success());
        println!("{name} peak {peak} strokes");
    }
    Ok(())
}
