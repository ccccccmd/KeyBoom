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
        let read = readback(&device, W, H)?;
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
            check_damage(&mut gpu, theme, &read)?;
        }
        drop(gpu);
        DestroyWindow(window)?;
    }
    Ok(())
}

unsafe fn readback(
    device: &ID3D11Device,
    w: u32,
    h: u32,
) -> Result<impl Fn(&Gpu) -> Result<Vec<u8>>> {
    let mut staging = None;
    device.CreateTexture2D(
        &D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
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
    Ok(move |gpu: &Gpu| -> Result<Vec<u8>> {
        let color: ID3D11Texture2D = gpu.canvas()?.swap.GetBuffer(0)?;
        gpu.context.CopyResource(&staging, &color);
        let mut map = D3D11_MAPPED_SUBRESOURCE::default();
        gpu.context
            .Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
        let mut image = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            let start = map.pData.cast::<u8>().add((map.RowPitch * y) as usize);
            image.extend_from_slice(std::slice::from_raw_parts(start, (w * 4) as usize));
        }
        gpu.context.Unmap(&staging, 0);
        Ok(image)
    })
}

fn check_damage(
    gpu: &mut Gpu,
    theme: Theme,
    read: &impl Fn(&Gpu) -> Result<Vec<u8>>,
) -> Result<()> {
    // Compare every back buffer before Present, including movement,
    // the full-width burst, a cancelled draw and a transparent tail.
    let frames: Vec<_> = (0..15)
        .map(|i| {
            let mut scene = Scene::new();
            let mut hit = Rhythm::default().next(Instant::now());
            hit.xy = [0.16 + 0.05 * i as f32, if i % 2 == 0 { 0.4 } else { 0.6 }];
            hit.burst = i == 8;
            if i != 6 && i != 14 {
                scene.hit(hit, 92., theme, false);
            }
            scene.strokes
        })
        .collect();
    gpu.partial_updates(false);
    let mut reference = Vec::new();
    for frame in &frames {
        gpu.draw(frame)?;
        reference.push(read(gpu)?);
        gpu.present()?;
    }
    gpu.partial_updates(true);
    let mut regional = 0;
    for (i, (frame, expected)) in frames.iter().zip(reference).enumerate() {
        if i == 4 {
            gpu.draw(&frames[0])?;
        }
        gpu.draw(frame)?;
        if let Some(rect) = gpu.canvas()?.damage.dirty {
            regional += 1;
            assert!(rect.right > rect.left && rect.bottom > rect.top);
        }
        assert!(
            expected == read(gpu)?,
            "{theme:?} unexpected pixels at frame {i}"
        );
        gpu.present()?;
    }
    assert!(regional >= 4);
    Ok(())
}

#[test]
#[ignore = "requires D3D11, captures only the private 240 x 180 swap chain"]
fn peak_pixels() -> Result<()> {
    use windows::{core::w, Win32::UI::WindowsAndMessaging::*};
    unsafe {
        let window = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
            w!("STATIC"),
            w!("KeyBoom corner test"),
            WS_POPUP,
            0,
            0,
            240,
            180,
            None,
            None,
            None,
            None,
        )?;
        let mut gpu = Gpu::desktop(window, 240, 180)?;
        let read = readback(&gpu.context.GetDevice()?, 240, 180)?;
        let start = Instant::now();
        let mut peak = crate::fx::Peak::default();
        let mut scene = Scene::new();
        let mut hits = 0;
        for ms in [0, 55, 1110, 2260, 2315, 2440, 2695, 2940, 3050, 6400] {
            let now = start + Duration::from_millis(ms);
            while hits < 16 && hits * 150 <= ms {
                peak.strike(start + Duration::from_millis(hits * 150));
                hits += 1;
            }
            scene.strokes.clear();
            peak.frame(&mut scene, now);
            gpu.draw(&scene.strokes)?;
            let pixels = read(&gpu)?;
            assert_eq!(pixels.iter().any(|&p| p > 0), ms < 3050);
            assert_eq!(&pixels[..4], &[0; 4]);
            assert!(pixels
                .as_chunks::<4>()
                .0
                .iter()
                .all(|c| c[0].max(c[1]).max(c[2]) <= c[3]));
            std::fs::create_dir_all("target/peak-preview").unwrap();
            std::fs::write(format!("target/peak-preview/{ms}.bgra"), &pixels).unwrap();
            gpu.present()?;
            if ms == 2940 {
                gpu.draw(&[])?;
                gpu.present()?;
                gpu.park(false)?;
                gpu.resume()?;
                gpu.draw(&scene.strokes)?;
                assert!(pixels == read(&gpu)?);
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

#[test]
#[ignore = "exports an offscreen 60 fps clip using the real corner shader"]
fn peak_clip() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let dest = std::path::Path::new("target/peak-preview");
    std::fs::create_dir_all(dest)?;
    let (device, ctx, swap) = Gpu::surface(240, 180)?;
    let read = unsafe { readback(&device, 240, 180)? };
    let mut gpu = Gpu::pipeline(device, ctx, swap, 240, 180, None)?;
    gpu.load_peak()?;
    // F3 preview, a continuous chain and the 64-hit F7 audition clip.
    // Use the WAV sample clock even for hits between two displayed frames.
    let f3: [u32; 16] = std::array::from_fn(|i| i as u32 * 9 * 800);
    let chain: [u32; 32] = std::array::from_fn(|i| i as u32 * 6 * 800);
    let music = crate::music::audition_hits();
    for (name, hits, frames) in [
        ("peak.bgra", &f3[..], 210),
        ("peak-chain.bgra", &chain[..], 270),
        ("peak-music.bgra", &music[..], 720),
    ] {
        let mut peak = crate::fx::Peak::default();
        let mut scene = Scene::new();
        let start = Instant::now();
        let mut stream = std::io::BufWriter::new(std::fs::File::create(dest.join(name))?);
        let mut next = 0;
        for frame in 0..frames {
            let now = start + Duration::from_secs_f64(frame as f64 / 60.);
            while let Some(&sample) = hits.get(next).filter(|&&s| s <= frame * 800) {
                peak.strike(start + Duration::from_secs_f64(sample as f64 / 48_000.));
                next += 1;
            }
            scene.strokes.clear();
            peak.frame(&mut scene, now);
            assert_eq!(scene.overflow, 0);
            gpu.draw_on(&scene.strokes, [0.; 4])?;
            let pixels = read(&gpu)?;
            assert!(pixels
                .as_chunks::<4>()
                .0
                .iter()
                .all(|c| c[0].max(c[1]).max(c[2]) <= c[3]));
            // Check every outer pixel, not just four corners. A concurrent
            // hit must not crop a moving shard against the overlay boundary.
            for (index, bgra) in pixels.as_chunks::<4>().0.iter().enumerate() {
                if index % 240 == 0 || index % 240 == 239 || index / 240 == 0 || index / 240 == 179
                {
                    assert!(bgra[3] <= 4, "{name} {frame} edge {index} {bgra:?}");
                }
            }
            if frame == frames - 1 {
                assert!(pixels.iter().all(|v| *v == 0));
            }
            stream.write_all(&pixels)?;
        }
        stream.flush()?;
    }
    Ok(())
}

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
