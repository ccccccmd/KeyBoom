//! Native panel. Decodes one local illustration at a time, never on the render thread.
use super::{Auto, Panel, Shortcut, Theme};
use std::{
    cell::{Cell, RefCell},
    mem::size_of,
    ptr::null,
};
use windows::{
    core::{w, Result},
    Win32::{
        Foundation::*,
        Graphics::{Gdi::*, Imaging::*},
        System::Com::*,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};
pub const WIDTH: i32 = 960;
pub const HEIGHT: i32 = 568;
const DARK: u32 = 0x101216;
const ROW_HOVER: u32 = 0x181c22;
const IVORY: u32 = 0xfff2dc;
const RED: u32 = 0xfe401f;
const WHITE: u32 = 0xf6f5f1;
const MUTED: u32 = 0xb3b9c2;
const MOUSE_LEAVE: u32 = 0x02a3;

#[derive(Copy, Clone, Default, PartialEq, Eq, Debug)]
pub enum Spot {
    #[default]
    None,
    Caption,
    Minimize,
    Close,
    Global,
    Shortcut,
    Preview,
    Corner,
    Prev,
    Next,
}

pub fn hit(x: i32, y: i32) -> Spot {
    match (x, y) {
        (894..960, 0..72) => Spot::Close,
        (824..894, 0..72) => Spot::Minimize,
        (578..816, 10..62) => Spot::Shortcut,
        (0..960, 0..72) => Spot::Caption,
        (45..242, 245..308) => Spot::Preview,
        (41..96, 344..403) => Spot::Prev,
        (97..151, 344..403) => Spot::Next,
        (25..935, 438..558) => Spot::Global,
        _ => Spot::None,
    }
}
pub unsafe fn point(h: HWND, p: LPARAM, screen: bool) -> Spot {
    let mut rc = RECT::default();
    if GetClientRect(h, &mut rc).is_err() || rc.right == 0 || rc.bottom == 0 {
        return Spot::None;
    }
    let mut pt = POINT {
        x: p.0 as i16 as i32,
        y: (p.0 >> 16) as i16 as i32,
    };
    if screen {
        let _ = ScreenToClient(h, &mut pt);
    }
    let x = pt.x * WIDTH / rc.right;
    let y = pt.y * HEIGHT / rc.bottom;
    if super::PANEL.get().theme == Theme::Peak && (254..412).contains(&x) && (245..308).contains(&y)
    {
        Spot::Corner
    } else {
        hit(x, y)
    }
}
thread_local! {
    static HOT:Cell<Spot>=const{Cell::new(Spot::None)};
    static ART:RefCell<Option<(Theme,Picture,Picture)>>=const{RefCell::new(None)};
}
pub unsafe fn mouse(h: HWND, m: u32, l: LPARAM) {
    if m != WM_MOUSEMOVE && m != MOUSE_LEAVE {
        return;
    }
    let new = if m == MOUSE_LEAVE {
        Spot::None
    } else {
        point(h, l, false)
    };
    if !matches!(new, Spot::None | Spot::Caption) {
        if let Ok(hand) = LoadCursorW(None, IDC_HAND) {
            let _ = SetCursor(hand);
        }
    }
    if HOT.replace(new) != new {
        if m == WM_MOUSEMOVE {
            let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as _,
                dwFlags: TME_LEAVE,
                hwndTrack: h,
                ..Default::default()
            });
        }
        let _ = InvalidateRect(h, None, false);
    }
}
pub fn release_art() {
    ART.with_borrow_mut(|a| *a = None);
    HOT.set(Spot::None);
}

// Parse the entries of the embedded multi-size ICO. Each entry is PNG-backed.
pub unsafe fn icon(px: i32) -> Result<HICON> {
    let data = include_bytes!("../assets/keyboom.ico");
    let n = u16::from_le_bytes([data[4], data[5]]) as usize;
    let entry = data[6..]
        .as_chunks::<16>()
        .0
        .iter()
        .take(n)
        .min_by_key(|e| {
            let size = if e[0] == 0 { 256 } else { e[0] as i32 };
            (size - px).abs()
        })
        .unwrap();
    let read = |s: &[u8]| u32::from_le_bytes(s.try_into().unwrap()) as usize;
    let pos = read(&entry[12..16]);
    let bytes = &data[pos..pos + read(&entry[8..12])];
    CreateIconFromResourceEx(bytes, true, 0x30000, px, px, LR_DEFAULTCOLOR)
}
fn info(w: i32, h: i32) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    }
}
struct Picture {
    w: i32,
    h: i32,
    bytes: Vec<u8>,
}
impl Picture {
    unsafe fn read(factory: &IWICImagingFactory, bytes: &'static [u8]) -> Result<Self> {
        let stream = factory.CreateStream()?;
        stream.InitializeFromMemory(bytes)?;
        let frame = factory
            .CreateDecoderFromStream(&stream, null(), WICDecodeMetadataCacheOnLoad)?
            .GetFrame(0)?;
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h)?;
        let cv = factory.CreateFormatConverter()?;
        cv.Initialize(
            &frame,
            &GUID_WICPixelFormat32bppBGR,
            WICBitmapDitherTypeNone,
            None,
            0.,
            WICBitmapPaletteTypeCustom,
        )?;
        let mut bytes = vec![0; (4 * w * h) as usize];
        cv.CopyPixels(null(), 4 * w, &mut bytes)?;
        Ok(Self {
            w: w as i32,
            h: h as i32,
            bytes,
        })
    }
    unsafe fn put(&self, dc: HDC, x: i32, y: i32, w: i32, h: i32) {
        let _ = StretchDIBits(
            dc,
            x,
            y,
            w,
            h,
            0,
            0,
            self.w,
            self.h,
            Some(self.bytes.as_ptr().cast()),
            &info(self.w, self.h),
            DIB_RGB_COLORS,
            SRCCOPY,
        );
    }
}
unsafe fn load(t: Theme) -> Result<(Theme, Picture, Picture)> {
    let f: IWICImagingFactory =
        CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
    let bytes: &[u8] = match t {
        Theme::Peak => include_bytes!("../assets/peak.jpg"),
        Theme::Storm => include_bytes!("../assets/storm.jpg"),
        Theme::Blade => include_bytes!("../assets/blade.jpg"),
    };
    Ok((
        t,
        Picture::read(&f, bytes)?,
        Picture::read(&f, include_bytes!("../assets/header.png"))?,
    ))
}
fn rgb(c: u32) -> COLORREF {
    COLORREF((c & 255) << 16 | (c & 0xff00) | (c >> 16 & 255))
}

#[derive(Clone, Copy)]
enum Control {
    Switch(bool),
    Keycap,
}

// GDI RoundRect snaps the two edges of a thin outline independently.
// Rasterize just the small control at its actual device size. One pixel
// of coverage around the contour keeps the edge smooth at fractional DPI.
fn control_bitmap(w: i32, h: i32, control: Control, bg: u32) -> Picture {
    fn blend(bg: u32, fg: u32, distance: f32) -> u32 {
        if distance >= 0.5 {
            return bg;
        }
        if distance <= -0.5 {
            return fg;
        }
        let a = ((0.5 - distance) * 256.).round() as u32;
        let channel = |shift: u32| {
            let b = (bg >> shift) & 255;
            let f = (fg >> shift) & 255;
            ((b * (256 - a) + f * a + 128) >> 8) << shift
        };
        channel(16) | channel(8) | channel(0)
    }
    let mut bytes = Vec::with_capacity((w * h * 4) as usize);
    let (cx, cy) = (w as f32 * 0.5, h as f32 * 0.5);
    let radius = match control {
        Control::Switch(_) => cy.min(cx),
        Control::Keycap => (h as f32 * 6. / 31.).min(cx),
    };
    for y in 0..h {
        let py = y as f32 + 0.5 - cy;
        let dy = (py.abs() - (cy - radius)).max(0.);
        for x in 0..w {
            let px = x as f32 + 0.5 - cx;
            let dx = (px.abs() - (cx - radius)).max(0.);
            let edge = (dx * dx + dy * dy).sqrt() - radius;
            let color = match control {
                Control::Switch(on) => {
                    let track = blend(bg, if on { RED } else { 0x424a55 }, edge);
                    let offset = if on { cx - radius } else { radius - cx };
                    let d = ((px - offset).powi(2) + py * py).sqrt();
                    blend(track, WHITE, d - radius * 26. / 36.)
                }
                Control::Keycap => {
                    let border = (h as f32 / 31.).max(1.);
                    blend(bg, 0x484e58, (edge + border * 0.5).abs() - border * 0.5)
                }
            };
            bytes.extend_from_slice(&color.to_le_bytes());
        }
    }
    Picture { w, h, bytes }
}

unsafe fn paint_control(dc: HDC, bounds: RECT, control: Control, bg: u32) {
    let mut points = [
        POINT {
            x: bounds.left,
            y: bounds.top,
        },
        POINT {
            x: bounds.right,
            y: bounds.bottom,
        },
    ];
    if !LPtoDP(dc, &mut points).as_bool() {
        return;
    }
    let [start, end] = points;
    let (w, h) = (end.x - start.x, end.y - start.y);
    if w <= 0 || h <= 0 {
        return;
    }
    let saved = SaveDC(dc);
    if saved != 0 {
        SetMapMode(dc, MM_TEXT);
        control_bitmap(w, h, control, bg).put(dc, start.x, start.y, w, h);
        let _ = RestoreDC(dc, saved);
    }
}

unsafe fn surface(dc: HDC, rc: RECT, p: Panel) {
    let old = SaveDC(dc);
    let _ = SetMapMode(dc, MM_ANISOTROPIC);
    let _ = SetWindowExtEx(dc, WIDTH, HEIGHT, None);
    let _ = SetViewportExtEx(dc, rc.right, rc.bottom, None);
    SetBkMode(dc, TRANSPARENT);
    SelectObject(dc, GetStockObject(NULL_PEN));
    let block = |x, y, w, h, r, c| {
        let brush = CreateSolidBrush(rgb(c));
        let prev = SelectObject(dc, brush);
        let _ = RoundRect(dc, x, y, x + w + 1, y + h + 1, r * 2, r * 2);
        SelectObject(dc, prev);
        let _ = DeleteObject(brush);
    };
    let mark = |pts: &[(i32, i32)], color| {
        let brush = CreateSolidBrush(rgb(color));
        let prev = SelectObject(dc, brush);
        let _ = Polygon(
            dc,
            &pts.iter().map(|&(x, y)| POINT { x, y }).collect::<Vec<_>>(),
        );
        SelectObject(dc, prev);
        let _ = DeleteObject(brush);
    };
    let font = |height, weight| {
        CreateFontW(
            -height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            w!("Microsoft YaHei UI"),
        )
    };
    let title = font(49, 700);
    let large = font(25, 700);
    let body = font(19, 600);
    let small = font(17, 400);
    let key = font(16, 500);
    let label = |x: i32, y: i32, f: HFONT, c: u32, s: &str| {
        SelectObject(dc, f);
        SetTextColor(dc, rgb(c));
        let text = s.encode_utf16().collect::<Vec<_>>();
        let mut sz = SIZE::default();
        let _ = GetTextExtentPoint32W(dc, &text, &mut sz);
        let _ = TextOutW(dc, x, y - sz.cy / 2, &text);
    };
    let hot = HOT.get();
    let bench = p.shortcut == Shortcut::Benchmark;
    block(0, 0, WIDTH, HEIGHT, 0, DARK);
    let _ = SetStretchBltMode(dc, HALFTONE);
    let _ = SetBrushOrgEx(dc, 0, 0, None);
    ART.with_borrow_mut(|a| {
        if a.as_ref().is_none_or(|s| s.0 != p.theme) {
            *a = load(p.theme).ok();
        }
        if let Some((_, hero, logo)) = a {
            hero.put(dc, 0, 72, 960, 355);
            logo.put(dc, 27, 17, 220, 38);
        } else {
            label(34, 35, large, IVORY, "KEYBOOM")
        }
    });
    if hot == Spot::Close {
        block(894, 0, 66, 72, 0, 0xb53124)
    }
    if hot == Spot::Minimize {
        block(824, 0, 70, 72, 0, 0x282c32)
    }
    block(850, 36, 18, 2, 1, WHITE);
    for d in [-1, 1] {
        mark(
            &[
                (920, 36 - d * 7),
                (922, 36 - d * 8),
                (935, 36 + d * 6),
                (933, 36 + d * 8),
            ],
            WHITE,
        );
    }
    if !bench {
        let caption = match p.shortcut {
            Shortcut::Busy => "F3 被占用 · 点击重试",
            Shortcut::Local => "F3 仅限窗口内",
            _ => "F3 全局预览",
        };
        let hl = hot == Spot::Shortcut;
        if hl {
            block(579, 13, 233, 46, 9, 0x24282f)
        }
        let c = if hl { WHITE } else { MUTED };
        label(590, 36, small, c, caption);
        block(762, 22, 39, 28, 6, 0x383e48);
        label(772, 36, key, WHITE, "F4");
    }
    let (name, number) = match p.theme {
        Theme::Storm => ("雷霆熔金", 1),
        Theme::Blade => ("次元剑气", 2),
        Theme::Peak => ("裂峰觉醒", 3),
    };
    block(47, 141, 31, 3, 1, RED);
    label(
        91,
        143,
        small,
        MUTED,
        if p.theme == Theme::Peak {
            "当前主题   /   16 击蓄力"
        } else {
            "当前主题"
        },
    );
    label(43, 196, title, WHITE, name);
    block(
        47,
        248,
        194,
        55,
        10,
        if hot == Spot::Preview {
            0xffffff
        } else {
            IVORY
        },
    );
    mark(&[(68, 267), (68, 285), (82, 276)], DARK);
    label(
        95,
        275,
        body,
        DARK,
        if bench {
            "测试进行中"
        } else {
            "播放预览"
        },
    );
    if !bench {
        block(185, 260, 39, 31, 6, 0xe9d9c3);
        label(
            if p.shortcut == Shortcut::Busy {
                189
            } else {
                194
            },
            275,
            key,
            DARK,
            if p.shortcut == Shortcut::Busy {
                "点击"
            } else {
                "F3"
            },
        );
    }
    if p.theme == Theme::Peak && !bench {
        block(
            256,
            248,
            153,
            55,
            10,
            if hot == Spot::Corner {
                0x323b46
            } else {
                0x202730
            },
        );
        label(274, 275, body, WHITE, p.corner.label());
        block(352, 260, 39, 31, 6, 0x383e48);
        label(361, 275, key, WHITE, "F6");
        label(48, 327, small, MUTED, "试打字母、数字、空格或回车");
    }
    for (x, sign, spot) in [(68, -1, Spot::Prev), (122, 1, Spot::Next)] {
        block(
            x - 21,
            352,
            42,
            42,
            21,
            if hot == spot { WHITE } else { 0x626971 },
        );
        block(
            x - 20,
            353,
            40,
            40,
            20,
            if hot == spot { 0x424955 } else { 0x172029 },
        );
        mark(
            &[
                (x - sign * 5, 367),
                (x - sign * 3, 365),
                (x + sign * 5, 373),
                (x - sign * 3, 381),
                (x - sign * 5, 379),
                (x + sign, 373),
            ],
            WHITE,
        );
    }
    label(164, 373, key, WHITE, &format!("{number:02}"));
    block(198, 373, 57, 2, 1, 0x76808b);
    block(198 + (number - 1) * 19, 373, 19, 2, 1, RED);
    label(268, 373, key, MUTED, "03");
    block(0, 427, WIDTH, 1, 0, 0x343942);
    let row_bg = if hot == Spot::Global && !bench {
        block(24, 440, 912, 115, 12, ROW_HOVER);
        ROW_HOVER
    } else {
        DARK
    };
    let (heading, desc) = if bench {
        ("性能测试", "仅使用合成样例，关闭窗口可以停止")
    } else {
        match p.auto {
            Auto::Off => ("开启全局特效", "仅感知敲击，不读取键值。密码框也会触发。"),
            Auto::Active => ("全局特效已开启", "密码框也会触发，输入敏感信息前请先暂停。"),
            Auto::Blocked => (
                "开启失败 · 点击重试",
                "请检查排除名单格式或重新启动 KeyBoom。",
            ),
        }
    };
    label(44, 478, large, WHITE, heading);
    label(44, 520, small, MUTED, desc);
    if !bench {
        label(286, 479, small, MUTED, "离线运行");
        if p.shortcut_ok {
            for (x, w, txt) in [(619, 54, "Ctrl"), (707, 49, "Alt"), (791, 35, "G")] {
                paint_control(
                    dc,
                    RECT {
                        left: x,
                        top: 483,
                        right: x + w,
                        bottom: 514,
                    },
                    Control::Keycap,
                    row_bg,
                );
                label(x + 11, 498, key, WHITE, txt);
            }
            label(682, 497, small, MUTED, "+");
            label(765, 497, small, MUTED, "+");
        } else {
            label(555, 498, small, MUTED, "快捷键被占用 · 请点击开关");
        }
        let on = p.auto == Auto::Active;
        paint_control(
            dc,
            RECT {
                left: 850,
                top: 480,
                right: 916,
                bottom: 516,
            },
            Control::Switch(on),
            row_bg,
        );
    }
    let _ = RestoreDC(dc, old);
    for f in [title, large, body, small, key] {
        let _ = DeleteObject(f);
    }
}
pub unsafe fn paint(dc: HDC, rc: RECT, p: Panel) {
    if rc.right <= 0 || rc.bottom <= 0 {
        return;
    }
    let mem = CreateCompatibleDC(dc);
    let buf = CreateCompatibleBitmap(dc, rc.right, rc.bottom);
    if !mem.0.is_null() && !buf.0.is_null() {
        let prev = SelectObject(mem, buf);
        surface(mem, rc, p);
        let _ = BitBlt(dc, 0, 0, rc.right, rc.bottom, mem, 0, 0, SRCCOPY);
        SelectObject(mem, prev);
    } else {
        surface(dc, rc, p)
    }
    let _ = DeleteObject(buf);
    let _ = DeleteDC(mem);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PANEL;
    #[test]
    fn controls_keep_smooth_edges_and_full_outlines_at_multiple_dpis() {
        let pixel = |image: &Picture, x: i32, y: i32| {
            let i = (4 * (y * image.w + x)) as usize;
            u32::from_le_bytes(image.bytes[i..i + 4].try_into().unwrap())
        };
        for dpi in [96, 120, 144, 168, 192] {
            let scale = |v| (v * dpi + 64) / 128;
            let (w, h) = (scale(916) - scale(850), scale(516) - scale(480));
            for bg in [DARK, ROW_HOVER] {
                for on in [false, true] {
                    let track = if on { RED } else { 0x424a55 };
                    let image = control_bitmap(w, h, Control::Switch(on), bg);
                    let knob = if on { w - 1 - h / 2 } else { h / 2 };
                    assert_eq!(pixel(&image, 0, 0), bg);
                    assert_eq!(pixel(&image, knob, h / 2), WHITE);
                    assert_eq!(pixel(&image, w - 1 - knob, h / 2), track);
                    assert!((0..w).any(|x| ![track, bg].contains(&pixel(&image, x, 0))));
                    assert!((0..h).any(|y| ![track, WHITE].contains(&pixel(&image, knob, y))));
                    for y in 0..h / 2 {
                        for x in 0..w {
                            assert_eq!(pixel(&image, x, y), pixel(&image, x, h - 1 - y));
                        }
                    }
                }
                for (x, width) in [(619, 54), (707, 49), (791, 35)] {
                    let (w, h) = (scale(x + width) - scale(x), scale(514) - scale(483));
                    let key = control_bitmap(w, h, Control::Keycap, bg);
                    assert_eq!(pixel(&key, w / 2, h / 2), bg);
                    for (x, y) in [(0, h / 2), (w - 1, h / 2), (w / 2, 0), (w / 2, h - 1)] {
                        assert_eq!(pixel(&key, x, y), 0x484e58);
                    }
                }
            }
        }
    }
    #[test]
    fn buttons_are_separate_and_title_drags() {
        for (x, y, expected) in [
            (100, 30, Spot::Caption),
            (928, 30, Spot::Close),
            (858, 35, Spot::Minimize),
            (620, 36, Spot::Shortcut),
            (61, 275, Spot::Preview),
            (67, 363, Spot::Prev),
            (128, 374, Spot::Next),
            (887, 493, Spot::Global),
            (340, 478, Spot::Global),
            (300, 300, Spot::None),
        ] {
            assert_eq!(hit(x, y), expected);
        }
    }
    #[test]
    fn artwork_decodes_and_cache_releases() {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
            for theme in [Theme::Storm, Theme::Blade] {
                let (_, cover, header) = load(theme).unwrap();
                assert_eq!((cover.w, cover.h, header.w, header.h), (1080, 400, 440, 76));
            }
            for n in [16, 20, 24, 28, 32, 40, 48, 64, 96, 128, 256] {
                DestroyIcon(icon(n).unwrap()).unwrap();
            }
            CoUninitialize();
        }
    }
    #[test]
    #[ignore = "renders the native control panel to an offscreen bitmap"]
    fn export() {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
            let dest = std::path::Path::new("target/panels");
            std::fs::create_dir_all(dest).unwrap();
            for (name, t, state, width, shortcut) in [
                ("peak-large", Theme::Peak, Auto::Off, 1440, Shortcut::Global),
                ("activity", Theme::Peak, Auto::Active, 960, Shortcut::Global),
                (
                    "storm-small",
                    Theme::Storm,
                    Auto::Off,
                    720,
                    Shortcut::Global,
                ),
                (
                    "blade-small",
                    Theme::Blade,
                    Auto::Off,
                    720,
                    Shortcut::Global,
                ),
                ("peak", Theme::Peak, Auto::Off, 960, Shortcut::Global),
                ("peak-small", Theme::Peak, Auto::Off, 720, Shortcut::Global),
                ("storm", Theme::Storm, Auto::Off, 1440, Shortcut::Global),
                ("blade", Theme::Blade, Auto::Off, 1440, Shortcut::Global),
                ("busy", Theme::Blade, Auto::Blocked, 720, Shortcut::Busy),
                ("small", Theme::Storm, Auto::Active, 720, Shortcut::Global),
                ("local", Theme::Storm, Auto::Off, 900, Shortcut::Local),
                ("hover", Theme::Storm, Auto::Active, 720, Shortcut::Global),
                ("off", Theme::Storm, Auto::Off, 720, Shortcut::Global),
                ("medium", Theme::Storm, Auto::Active, 1080, Shortcut::Global),
                ("large", Theme::Blade, Auto::Off, 1260, Shortcut::Global),
            ] {
                let height = width * HEIGHT / WIDTH;
                let dc = CreateCompatibleDC(None);
                let mut bits = std::ptr::null_mut();
                let map =
                    CreateDIBSection(dc, &info(width, height), DIB_RGB_COLORS, &mut bits, None, 0)
                        .unwrap();
                let old = SelectObject(dc, map);
                let mut p = PANEL.get();
                p.theme = t;
                p.auto = state;
                p.shortcut = shortcut;
                p.shortcut_ok = shortcut != Shortcut::Busy;
                if name == "hover" {
                    HOT.set(Spot::Global);
                }
                paint(
                    dc,
                    RECT {
                        left: 0,
                        top: 0,
                        right: width,
                        bottom: height,
                    },
                    p,
                );
                let _ = GdiFlush();
                assert!(ART.with_borrow(|a| a.is_some()));
                std::fs::write(
                    dest.join(format!("{name}.bgra")),
                    std::slice::from_raw_parts(bits.cast::<u8>(), (width * height * 4) as usize),
                )
                .unwrap();
                SelectObject(dc, old);
                let _ = DeleteObject(map);
                let _ = DeleteDC(dc);
                release_art();
                assert!(ART.with_borrow(|a| a.is_none()));
            }
            CoUninitialize();
        }
    }
}
