#![windows_subsystem = "windows"]

// Local effects only. The ordinary desktop build has no benchmark entry points.
#[cfg(feature = "diagnostics")]
use keyboom::bench;
use keyboom::{engine, guard::Session};
use std::{cell::Cell, mem::size_of, thread};
use windows::{
    core::{w, Result, HSTRING},
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED},
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

mod fields;
mod language;
mod options;
use language::Language;
use options::Options;
mod panel;
mod tray;
const END: u32 = WM_APP + 10;
const FAILED: u32 = WM_APP + 11;
const AUDIO_FAILED: u32 = WM_APP + 18;
const TOGGLE_LANGUAGE: u32 = WM_APP + 19;
const DISPLAY_RESET: u32 = WM_APP + 12;
const HOTKEY: i32 = 0x4b42;
const AUTO_KEY: i32 = 0x4b43;
const TOGGLE_AUTO: u32 = WM_APP + 16;
const PANEL_COMMAND: u32 = WM_APP + 17;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Shortcut {
    Global,
    Local,
    Busy,
    Benchmark,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Auto {
    Off,
    Active,
    Blocked,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Music {
    Off,
    On,
    Failed,
}

#[derive(Clone, Copy)]
struct Panel {
    settings: bool,
    prefs: Options,
    unsaved: bool,
    language: Language,
    music: Music,
    corner: Corner,
    shortcut: Shortcut,
    auto: Auto,
    shortcut_ok: bool,
}

impl Panel {
    const DEFAULT: Self = Self {
        settings: false,
        prefs: Options::DEFAULT,
        unsaved: false,
        language: Language::Zh,
        music: Music::Off,
        corner: Corner::TopRight,
        shortcut: Shortcut::Local,
        auto: Auto::Off,
        shortcut_ok: false,
    };
}
thread_local! {static PANEL:Cell<Panel> = const {Cell::new(Panel::DEFAULT)};}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Corner {
    TopRight,
    BottomRight,
    BottomLeft,
    TopLeft,
}
impl Corner {
    fn next(self) -> Self {
        match self {
            Self::TopRight => Self::BottomRight,
            Self::BottomRight => Self::BottomLeft,
            Self::BottomLeft => Self::TopLeft,
            Self::TopLeft => Self::TopRight,
        }
    }
    fn label(self, lang: Language) -> &'static str {
        match self {
            Self::TopRight => lang.pick("右上角", "Top right"),
            Self::BottomRight => lang.pick("右下角", "Bottom right"),
            Self::BottomLeft => lang.pick("左下角", "Bottom left"),
            Self::TopLeft => lang.pick("左上角", "Top left"),
        }
    }
}

// Only the actual corner is allocated and composed. Preserve 4:3 and keep
// clear of the top window controls and bottom taskbar on typical desktops.
fn layer_bounds(screen: RECT, corner: Corner, dpi: u32, percent: u8) -> RECT {
    let scale = |n: i32| (n * dpi.clamp(96, 192) as i32 + 48) / 96;
    let width = screen.right - screen.left;
    let height = screen.bottom - screen.top;
    let unit = scale(60 * i32::from(percent) / 100)
        .min(width / 4)
        .min(height / 3);
    let (w, h) = (unit * 4, unit * 3);
    let x = scale(16).min((width - w) / 2);
    let y = scale(52).min((height - h) / 2);
    let left = if matches!(corner, Corner::TopRight | Corner::BottomRight) {
        screen.right - w - x
    } else {
        screen.left + x
    };
    let top = if matches!(corner, Corner::BottomLeft | Corner::BottomRight) {
        screen.bottom - h - y
    } else {
        screen.top + y
    };
    RECT {
        left,
        top,
        right: left + w,
        bottom: top + h,
    }
}

unsafe extern "system" fn overlay_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => LRESULT(1),
        WM_CLOSE => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}

unsafe extern "system" fn controller(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_SIZE && w.0 as u32 == SIZE_MINIMIZED {
        panel::release_art();
    }
    panel::mouse(h, m, l);
    if tray::message(h, m, w, l, PANEL.get()) {
        return LRESULT(0);
    }
    match m {
        WM_COMMAND if w.0 >> 16 == 1 && l.0 == 0 => {
            // Windows matched a panel accelerator. Forward only its command ID.
            let _ = PostMessageW(h, PANEL_COMMAND, WPARAM(w.0 & 0xffff), LPARAM(0));
        }
        WM_NCHITTEST if panel::point(h, l, true) == panel::Spot::Caption => {
            return LRESULT(HTCAPTION as isize)
        }
        WM_LBUTTONDOWN => match panel::point(h, l, false) {
            panel::Spot::Close if PANEL.get().shortcut == Shortcut::Benchmark => {
                let _ = PostMessageW(h, WM_CLOSE, WPARAM(0), LPARAM(0));
            }
            // Both caption buttons take the same path. Without a tray icon
            // the ordinary taskbar button is still available for restoration.
            panel::Spot::Close | panel::Spot::Minimize => {
                let _ = ShowWindow(h, SW_MINIMIZE);
            }
            _ => (),
        },
        WM_PAINT if !IsIconic(h).as_bool() => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            let mut rc = RECT::default();
            let _ = GetClientRect(h, &mut rc);
            panel::paint(dc, rc, PANEL.get());
            let _ = EndPaint(h, &ps);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_DPICHANGED => {
            let r = *(l.0 as *const RECT);
            let _ = SetWindowPos(
                h,
                None,
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
        }
        WM_DISPLAYCHANGE => {
            let _ = PostMessageW(h, DISPLAY_RESET, WPARAM(0), LPARAM(0));
        }
        WM_CLOSE | WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}

unsafe fn display() -> Result<RECT> {
    let mon = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    GetMonitorInfoW(mon, &mut info).ok()?;
    Ok(info.rcMonitor)
}
fn size(r: RECT) -> (u32, u32) {
    ((r.right - r.left) as u32, (r.bottom - r.top) as u32)
}
unsafe fn register(h: HWND) -> Shortcut {
    if RegisterHotKey(h, HOTKEY, MOD_NOREPEAT, VK_F3.0 as u32).is_ok() {
        Shortcut::Global
    } else {
        Shortcut::Busy
    }
}

#[derive(Clone, Copy)]
enum Action {
    Settings,
    Choose(usize, u8),
    Defaults,
    Global,
    ChangeLanguage,
    Rhythm,
    AudioFailure,
    MovePeak,
    Tap,
    Toggle,
    Play,
    Showcase,
    Stop,
    Ignore,
}
// Let Windows match the fixed UI commands. No application code looks up
// ordinary character keys, converts them to text or polls modifier states.
struct Accelerators(HACCEL);
impl Accelerators {
    const PREVIEW: u16 = 3;
    const SCOPE: u16 = 4;
    const CORNER: u16 = 6;
    const STOP: u16 = 9;
    const TAP: u16 = 10;
    const MUSIC: u16 = 11;
    const SHOWCASE: u16 = 12;
    const SETTINGS: u16 = 13;

    fn new() -> Result<Self> {
        let entries = [
            (VK_F3, Self::PREVIEW),
            (VK_F4, Self::SCOPE),
            (VK_F6, Self::CORNER),
            (VK_F7, Self::SHOWCASE),
            (VK_F8, Self::MUSIC),
            (VK_F9, Self::SETTINGS),
            (VK_ESCAPE, Self::STOP),
            (VK_RETURN, Self::TAP),
            (VK_SPACE, Self::TAP),
        ]
        .map(|(v, cmd)| ACCEL {
            fVirt: FVIRTKEY,
            key: v.0,
            cmd,
        });
        // Keep the native six-byte stride, but pass a DWORD-aligned base.
        // A two-byte-aligned array can fail with ERROR_NOACCESS on Windows.
        #[repr(C, align(4))]
        struct AlignedTable<const N: usize>([ACCEL; N]);
        let table = AlignedTable(entries);
        unsafe { CreateAcceleratorTableW(&table.0).map(Self) }
    }
}

impl Drop for Accelerators {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyAcceleratorTable(self.0);
        }
    }
}
unsafe fn command(msg: &MSG, status: Panel) -> Action {
    use Action::*;
    match msg.message {
        TOGGLE_AUTO => Global,
        TOGGLE_LANGUAGE => ChangeLanguage,
        AUDIO_FAILED => AudioFailure,
        WM_HOTKEY if msg.wParam.0 == AUTO_KEY as usize && status.shortcut_ok => Global,
        WM_HOTKEY if msg.wParam.0 == HOTKEY as usize && status.shortcut == Shortcut::Global => Play,
        PANEL_COMMAND => match msg.wParam.0 as u16 {
            Accelerators::PREVIEW if status.shortcut != Shortcut::Global => Play,
            Accelerators::SCOPE => Toggle,
            Accelerators::CORNER => MovePeak,
            Accelerators::SETTINGS => Settings,
            Accelerators::SHOWCASE => Showcase,
            Accelerators::MUSIC => Rhythm,
            Accelerators::STOP => Stop,
            Accelerators::TAP => Tap,
            _ => Ignore,
        },
        WM_KEYDOWN if msg.lParam.0 & (1 << 30) == 0 => Tap,
        WM_LBUTTONDOWN => match panel::point(msg.hwnd, msg.lParam, false) {
            panel::Spot::Settings => Settings,
            panel::Spot::Choose(row, col) => Choose(row, col),
            panel::Spot::Defaults => Defaults,
            panel::Spot::Language => ChangeLanguage,
            panel::Spot::Shortcut => Toggle,
            panel::Spot::Music => Rhythm,
            panel::Spot::Corner => MovePeak,
            panel::Spot::Preview => Play,
            panel::Spot::Showcase => Showcase,
            panel::Spot::Global => Global,
            _ => Ignore,
        },
        _ => Ignore,
    }
}

// The only input from the OS notification is its delivery category.
// Foreground messages belong to KeyBoom's own panel, handled as UI commands.
fn background_notification(source: WPARAM, state: Auto, benchmark: bool) -> bool {
    !benchmark && state == Auto::Active && source.0 == RIM_INPUTSINK as usize
}

fn panel_title(language: Language, benchmark: bool) -> windows::core::PCWSTR {
    if benchmark {
        language.pick(
            w!("KeyBoom · 桌面合成测试"),
            w!("KeyBoom · Desktop benchmark"),
        )
    } else {
        language.pick(w!("KeyBoom · 桌面特效"), w!("KeyBoom · Desktop effects"))
    }
}

unsafe fn run(benchmark: bool, quick: bool, load: bool, language: Language) -> Result<i32> {
    let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let instance = HINSTANCE(GetModuleHandleW(None)?.0);
    let control = w!("KeyBoomDesktopPanel");
    let layer = w!("KeyBoomDesktopFX");
    let class = WNDCLASSW {
        hInstance: instance,
        hIcon: panel::icon(GetSystemMetrics(SM_CXICON))?,
        hCursor: LoadCursorW(None, IDC_ARROW)?,
        lpszClassName: control,
        lpfnWndProc: Some(controller),
        ..Default::default()
    };
    if RegisterClassW(&class) == 0
        || RegisterClassW(&WNDCLASSW {
            lpszClassName: layer,
            lpfnWndProc: Some(overlay_proc),
            ..class
        }) == 0
    {
        return Err(windows::core::Error::from_win32());
    }
    let area = display()?;
    let dpi = GetDpiForSystem();
    #[cfg(feature = "diagnostics")]
    let peak_soak = benchmark && std::env::args().any(|v| v == "--peak-soak");
    #[cfg(feature = "diagnostics")]
    let music_bench = benchmark
        && std::env::args().any(|v| matches!(v.as_str(), "--music-bench" | "--music-quick"));
    #[cfg(feature = "diagnostics")]
    let peak_bench =
        peak_soak || music_bench || (benchmark && std::env::args().any(|v| v == "--peak-bench"));
    let prefs = if benchmark {
        Options::DEFAULT
    } else {
        Options::load()
    };
    let mut surface_area = layer_bounds(area, Corner::TopRight, dpi, prefs.value(0));
    #[cfg(feature = "diagnostics")]
    if benchmark && !peak_bench {
        // Keep historical full-canvas workloads reproducible in the lab only.
        surface_area = area;
    }
    let overlay = CreateWindowExW(
        WS_EX_LAYERED
            | WS_EX_NOACTIVATE
            | WS_EX_TRANSPARENT
            | WS_EX_TOOLWINDOW
            | WS_EX_TOPMOST
            | WS_EX_NOREDIRECTIONBITMAP,
        layer,
        w!("KeyBoom FX"),
        WS_POPUP,
        surface_area.left,
        surface_area.top,
        surface_area.right - surface_area.left,
        surface_area.bottom - surface_area.top,
        None,
        None,
        instance,
        None,
    )?;
    SetLayeredWindowAttributes(overlay, COLORREF(0), 255, LWA_ALPHA)?;
    let style = WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX;
    let mut frame = RECT {
        left: 0,
        top: 0,
        right: (panel::WIDTH * dpi as i32 / 128).min(area.right - area.left),
        bottom: (panel::HEIGHT * dpi as i32 / 128).min(area.bottom - area.top - 40),
    };
    AdjustWindowRectExForDpi(&mut frame, style, false, WINDOW_EX_STYLE::default(), dpi)?;
    let width = frame.right - frame.left;
    let height = frame.bottom - frame.top;
    let h = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        control,
        panel_title(language, benchmark),
        style,
        area.left + (area.right - area.left - width) / 2,
        area.top + (area.bottom - area.top - height).max(0) / 9,
        width,
        height,
        None,
        None,
        instance,
        None,
    )?;
    let round = DWMWCP_ROUND;
    let _ = DwmSetWindowAttribute(
        h,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        (&round as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
        size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
    );
    let accelerators = Accelerators::new()?;
    let mut status = Panel {
        settings: false,
        prefs,
        unsaved: false,
        language,
        music: Music::Off,
        corner: Corner::TopRight,
        auto: Auto::Off,
        shortcut_ok: !benchmark
            && RegisterHotKey(
                h,
                AUTO_KEY,
                MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                VK_G.0 as u32,
            )
            .is_ok(),
        shortcut: if benchmark {
            Shortcut::Benchmark
        } else {
            register(h)
        },
    };
    PANEL.set(status);
    let mut tray_icon = if benchmark {
        None
    } else {
        tray::Tray::install(h, status)
    };
    let _ = ShowWindow(
        h,
        if load {
            SW_HIDE
        } else if benchmark {
            SW_SHOWNOACTIVATE
        } else {
            SW_SHOW
        },
    );
    let (pipe, renderer) = engine::channel();
    if prefs != Options::DEFAULT && !pipe.tune_peak(prefs.value(1), prefs.value(2)) {
        return Ok(1);
    }
    let composition = benchmark && std::env::args().any(|v| v == "--composition-bench");
    #[cfg(feature = "diagnostics")]
    let residency = std::env::args().any(|v| v == "--residency-bench");
    #[cfg(feature = "diagnostics")]
    let idle_bench =
        std::env::args().any(|v| matches!(v.as_str(), "--idle-bench" | "--idle-quick"));
    if !benchmark && !std::env::args().any(|v| v == "--keep-canvas") {
        pipe.canvas_idle(Some(engine::CANVAS_IDLE), false);
    }
    let parent = h.0 as usize;
    let surface = overlay.0 as usize;
    let dimensions = size(surface_area);
    thread::spawn(move || {
        if let Err(e) = renderer.run_on(
            HWND(surface as _),
            benchmark,
            Some(dimensions),
            !load || composition,
        ) {
            #[cfg(feature = "diagnostics")]
            if benchmark {
                let _ = std::fs::write("measurements/desktop-error.txt", e.to_string());
            }
            #[cfg(not(feature = "diagnostics"))]
            let _ = e;
            let _ = PostMessageW(HWND(parent as _), FAILED, WPARAM(1), LPARAM(0));
        }
    });

    let mut session: Option<Session> = None;
    #[cfg(not(feature = "diagnostics"))]
    {
        let _ = quick;
        if !pipe.enable() {
            return Ok(1);
        }
    }
    #[cfg(feature = "diagnostics")]
    if benchmark {
        // Benchmarks run without a subscription, hotkeys, UI Automation or
        // external test processes. Only the synthetic driver can feed them.
        if load && !residency && !pipe.enable() {
            return Ok(1);
        }
        if peak_soak || music_bench {
            // Exercise the actual panel decoder, fonts and bitmap cache
            // once, like opening and minimizing, without showing the UI.
            let mut rc = RECT::default();
            GetClientRect(h, &mut rc)?;
            let dc = GetDC(h);
            panel::paint(dc, rc, status);
            let _ = ReleaseDC(h, dc);
            panel::release_art();
        }
        let tx = pipe.clone();
        thread::spawn(move || {
            let failed = if music_bench {
                bench::music_load(tx, quick)
            } else if peak_bench {
                bench::peak_load(tx, peak_soak)
            } else if composition {
                bench::composition(tx)
            } else if residency {
                bench::residency(tx)
            } else if idle_bench {
                bench::idle_bench(tx, quick)
            } else if load {
                bench::global_load(tx)
            } else {
                bench::desktop(tx, quick)
            }
            .is_none();
            let _ = PostMessageW(HWND(parent as _), END, WPARAM(failed as usize), LPARAM(0));
        });
    } else if !pipe.enable() {
        return Ok(1);
    }
    let mut msg = MSG::default();
    let mut code = 0;
    let mut place = |p: Panel| -> Result<()> {
        let next = layer_bounds(display()?, p.corner, dpi, p.prefs.value(0));
        if next != surface_area {
            let _ = ShowWindow(overlay, SW_HIDE);
            SetWindowPos(
                overlay,
                HWND_TOPMOST,
                next.left,
                next.top,
                next.right - next.left,
                next.bottom - next.top,
                SWP_NOACTIVATE,
            )?;
            let (w, h) = size(next);
            if size(surface_area) != (w, h) && !pipe.resize(w, h) {
                return Err(windows::core::Error::from(E_FAIL));
            }
            surface_area = next;
        }
        Ok(())
    };
    let mut audio_session = 0usize;
    while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
        if msg.hwnd == h {
            if msg.message == tray::REFRESH && !benchmark {
                tray::refresh(h, &mut tray_icon, status);
                continue;
            }
            if msg.message == WM_INPUT {
                // The OS keeps the packet. Do not retrieve or forward its
                // handle to any application handler, logger or renderer.
                if background_notification(msg.wParam, status.auto, benchmark) {
                    if let Some(s) = &mut session {
                        s.notify_activity(&pipe, || place(status))?;
                    }
                }
                DefWindowProcW(h, msg.message, msg.wParam, msg.lParam);
                continue;
            }
            if matches!(msg.message, END | FAILED) {
                code = msg.wParam.0 as i32;
                if !benchmark && msg.message == FAILED {
                    let _ = ShowWindow(overlay, SW_HIDE);
                    let _ = MessageBoxW(
                        h,
                        status.language.pick(w!("无法绘制特效。请检查 D3D11 和桌面合成是否可用。"),w!("KeyBoom could not draw the effect. Check that Direct3D 11 and desktop composition are available.")),
                        w!("KeyBoom"),
                        MB_OK | MB_ICONERROR,
                    );
                }
                break;
            }

            if msg.message == DISPLAY_RESET {
                if benchmark {
                    code = 1;
                    break;
                }
                pipe.clear();
                let _ = ShowWindow(overlay, SW_HIDE);
                place(status)?;
                if let Some(s) = &mut session {
                    s.reset(false);
                }
            }
            if !benchmark {
                if msg.message == WM_KEYDOWN
                    && (msg.lParam.0 & (1 << 30) != 0
                        || TranslateAcceleratorW(h, accelerators.0, &msg) != 0)
                {
                    continue;
                }
                let action = command(&msg, status);
                match action {
                    Action::Global => {
                        pipe.clear();
                        let _ = ShowWindow(overlay, SW_HIDE);
                        status.auto = if session.take().is_some() {
                            Auto::Off
                        } else {
                            session = Session::start(h, msg.message == WM_HOTKEY);
                            if session.is_some() {
                                Auto::Active
                            } else {
                                Auto::Blocked
                            }
                        };
                    }
                    Action::ChangeLanguage => {
                        status.language = status.language.other();
                        status.language.remember();
                        let _ = SetWindowTextW(h, panel_title(status.language, false));
                    }
                    Action::Settings => status.settings = !status.settings,
                    Action::Choose(..) | Action::Defaults => {
                        let old = status.prefs;
                        if let Action::Choose(row, col) = action {
                            status.prefs.0[row] = col;
                        } else {
                            status.prefs = Options::DEFAULT;
                        }
                        if old != status.prefs || status.unsaved {
                            let prefs = status.prefs;
                            if old.value(0) != prefs.value(0) {
                                pipe.clear();
                                place(status)?;
                            }
                            if !pipe.tune_peak(prefs.value(1), prefs.value(2)) {
                                code = 1;
                                break;
                            }
                            pipe.volume(prefs.value(3));
                            status.unsaved = prefs.save().is_err();
                        }
                    }
                    Action::Rhythm => {
                        audio_session = audio_session.wrapping_add(1);
                        let session_id = audio_session;
                        let enabled = status.music != Music::On;
                        let started = pipe.music(enabled, move || {
                            let _ = PostMessageW(
                                HWND(parent as _),
                                AUDIO_FAILED,
                                WPARAM(session_id),
                                LPARAM(0),
                            );
                        });
                        if started && enabled {
                            pipe.volume(status.prefs.value(3));
                        }
                        status.music = if !enabled {
                            Music::Off
                        } else if started {
                            Music::On
                        } else {
                            Music::Failed
                        };
                    }
                    Action::AudioFailure => {
                        if msg.wParam.0 == audio_session && status.music == Music::On {
                            status.music = Music::Failed;
                            let _ = pipe.music(false, || {});
                        }
                    }
                    Action::Toggle => {
                        status.shortcut = if status.shortcut == Shortcut::Global {
                            UnregisterHotKey(h, HOTKEY)?;
                            Shortcut::Local
                        } else {
                            register(h)
                        };
                    }
                    Action::MovePeak => {
                        status.corner = status.corner.next();
                        place(status)?;
                        let _ = pipe.tap_peak();
                    }
                    Action::Tap => {
                        place(status)?;
                        let _ = pipe.tap_peak();
                    }
                    Action::Stop => {
                        status.settings = false;
                        session = None;
                        status.auto = Auto::Off;
                        pipe.clear();
                    }
                    Action::Play | Action::Showcase => {
                        if let Some(s) = &mut session {
                            s.reset(msg.message == WM_HOTKEY);
                        }
                        place(status)?;
                        let started = if matches!(action, Action::Showcase) {
                            pipe.showcase()
                        } else {
                            pipe.preview()
                        };
                        if !started {
                            code = 1;
                            break;
                        }
                    }
                    Action::Ignore => (),
                }
                let old = PANEL.get();
                if old.settings != status.settings
                    || old.prefs != status.prefs
                    || old.unsaved != status.unsaved
                    || old.language != status.language
                    || old.music != status.music
                    || old.corner != status.corner
                    || old.shortcut != status.shortcut
                    || old.auto != status.auto
                {
                    PANEL.set(status);
                    tray::refresh(h, &mut tray_icon, status);
                    let _ = InvalidateRect(h, None, false);
                }
            }
        }
        // The panel has commands, no text input. It needs no WM_CHAR conversion.
        DispatchMessageW(&msg);
    }
    drop(session);
    if status.shortcut_ok {
        let _ = UnregisterHotKey(h, AUTO_KEY);
    }
    if status.shortcut == Shortcut::Global {
        let _ = UnregisterHotKey(h, HOTKEY);
    }
    let _ = ShowWindow(overlay, SW_HIDE);
    Ok(code)
}
#[cfg(feature = "diagnostics")]
fn diagnostic_flags() -> (bool, bool, bool) {
    let quick = std::env::args()
        .any(|v| matches!(v.as_str(), "--quick" | "--idle-quick" | "--music-quick"));
    let load = std::env::args().any(|v| {
        matches!(
            v.as_str(),
            "--global-load"
                | "--peak-bench"
                | "--peak-soak"
                | "--music-bench"
                | "--music-quick"
                | "--idle-bench"
                | "--idle-quick"
                | "--composition-bench"
                | "--residency-bench"
        )
    });
    let bench = quick || load || std::env::args().any(|v| v == "--bench");
    (bench, quick, load)
}

fn main() {
    let language = Language::load();
    PANEL.set(Panel {
        language,
        ..Panel::DEFAULT
    });
    if std::env::args().any(|v| v == "--fields") {
        std::process::exit(i32::from(fields::run(language).is_err()));
    }
    #[cfg(feature = "diagnostics")]
    let (bench, quick, load) = diagnostic_flags();
    #[cfg(not(feature = "diagnostics"))]
    let (bench, quick, load) = (false, false, false);
    unsafe {
        let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let exit = run(bench, quick, load, language).unwrap_or_else(|err| {
            if !bench {
                let _ = MessageBoxW(
                    None,
                    &HSTRING::from(format!(
                        "{}\n{err}",
                        PANEL
                            .get()
                            .language
                            .pick("KeyBoom 启动或运行出错。", "KeyBoom encountered an error.")
                    )),
                    w!("KeyBoom"),
                    MB_OK | MB_ICONERROR,
                );
            }
            1
        });
        if initialized {
            CoUninitialize();
        }
        std::process::exit(exit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "routes fixed UI commands through a private Win32 message-only window"]
    fn windows_matches_panel_commands_without_text_conversion() -> Result<()> {
        unsafe {
            let instance = HINSTANCE(GetModuleHandleW(None)?.0);
            let class = WNDCLASSW {
                hInstance: instance,
                lpszClassName: w!("KeyBoomShortcutTest"),
                lpfnWndProc: Some(controller),
                ..Default::default()
            };
            assert_ne!(RegisterClassW(&class), 0);
            let h = CreateWindowExW(
                WS_EX_NOACTIVATE,
                class.lpszClassName,
                w!(""),
                WINDOW_STYLE::default(),
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                None,
                instance,
                None,
            )
            .expect("create private message window");
            let table = Accelerators::new().expect("create application accelerators");
            for (key, expected) in [
                (VK_F6, Accelerators::CORNER),
                (VK_F7, Accelerators::SHOWCASE),
                (VK_F8, Accelerators::MUSIC),
                (VK_F9, Accelerators::SETTINGS),
                (VK_ESCAPE, Accelerators::STOP),
                (VK_RETURN, Accelerators::TAP),
                (VK_SPACE, Accelerators::TAP),
            ] {
                // Pass a local struct directly to the accelerator table. Only
                // read the command generated by our own window procedure.
                let local = MSG {
                    hwnd: h,
                    message: WM_KEYDOWN,
                    wParam: WPARAM(key.0 as usize),
                    ..Default::default()
                };
                assert_ne!(TranslateAcceleratorW(h, table.0, &local), 0);
                let mut action = MSG::default();
                assert!(
                    PeekMessageW(&mut action, h, PANEL_COMMAND, PANEL_COMMAND, PM_REMOVE).as_bool()
                );
                assert_eq!(action.wParam.0, expected as usize);
            }
            DestroyWindow(h).expect("destroy private message window");
            UnregisterClassW(class.lpszClassName, instance).expect("remove test window class");
        }
        Ok(())
    }

    #[test]
    fn peak_taps_ignore_the_key_value_and_suppress_repeats() {
        let status = Panel::DEFAULT;
        for flags in [0, 1 << 24] {
            let msg = MSG {
                message: WM_KEYDOWN,
                wParam: WPARAM(usize::MAX),
                lParam: LPARAM(flags),
                ..Default::default()
            };
            unsafe {
                assert!(matches!(command(&msg, status), Action::Tap));
                let held = MSG {
                    lParam: LPARAM(flags | 1 << 30),
                    ..msg
                };
                assert!(matches!(command(&held, status), Action::Ignore));
            }
        }
        let activate = MSG {
            message: PANEL_COMMAND,
            wParam: WPARAM(Accelerators::TAP as usize),
            ..Default::default()
        };
        unsafe {
            assert!(matches!(command(&activate, status), Action::Tap));
            for retired in [1, 2, 5, 7, 8] {
                let msg = MSG {
                    wParam: WPARAM(retired),
                    ..activate
                };
                assert!(matches!(command(&msg, status), Action::Ignore));
            }
        }
    }

    #[test]
    fn peak_stays_in_its_corner_even_on_negative_monitors() {
        let screen = RECT {
            left: -1920,
            top: -200,
            right: 0,
            bottom: 880,
        };
        let mut corner = Corner::TopRight;
        for _ in 0..4 {
            let area = layer_bounds(screen, corner, 96, 100);
            assert_eq!(size(area), (240, 180));
            assert!(
                area.left >= screen.left
                    && area.right <= screen.right
                    && area.top >= screen.top
                    && area.bottom <= screen.bottom
            );
            corner = corner.next();
        }
        assert_eq!(corner, Corner::TopRight);
    }

    #[test]
    fn music_is_opt_in() {
        assert!(Panel::DEFAULT.music == Music::Off);
        let msg = MSG {
            message: PANEL_COMMAND,
            wParam: WPARAM(Accelerators::MUSIC as usize),
            ..Default::default()
        };
        unsafe {
            assert!(matches!(command(&msg, Panel::DEFAULT), Action::Rhythm));
        }
    }
    #[test]
    fn only_opted_in_background_activity_reaches_the_renderer() {
        let notice = WPARAM(RIM_INPUTSINK as usize);
        assert!(Panel::DEFAULT.auto == Auto::Off);
        assert!(!background_notification(notice, Auto::Off, false));
        assert!(!background_notification(notice, Auto::Blocked, false));
        assert!(!background_notification(notice, Auto::Active, true));
        assert!(!background_notification(WPARAM(0), Auto::Active, false));
        assert!(background_notification(notice, Auto::Active, false));
    }

    #[test]
    fn global_hotkey_is_separate_from_demo_and_tray() {
        let mut status = PANEL.get();
        let mut msg = MSG {
            message: WM_HOTKEY,
            wParam: WPARAM(AUTO_KEY as usize),
            ..Default::default()
        };
        unsafe {
            assert!(matches!(command(&msg, status), Action::Ignore));
            status.shortcut_ok = true;
            assert!(matches!(command(&msg, status), Action::Global));
            msg.wParam = WPARAM(HOTKEY as usize);
            status.shortcut = Shortcut::Global;
            assert!(matches!(command(&msg, status), Action::Play));
            status.shortcut_ok = false;
            msg.message = TOGGLE_AUTO;
            assert!(matches!(command(&msg, status), Action::Global));
        }
    }
}
