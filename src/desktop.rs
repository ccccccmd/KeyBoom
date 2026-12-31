#![windows_subsystem = "windows"]

// Only explicit hotkeys and opt-in, scoped accessibility notifications.
use keyboom::{
    bench, engine,
    fx::Theme,
    guard::{self, Scope, Session},
};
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
mod panel;
mod tray;
const END: u32 = WM_APP + 10;
const FAILED: u32 = WM_APP + 11;
const DISPLAY_RESET: u32 = WM_APP + 12;
const HOTKEY: i32 = 0x4b42;
const AUTO_KEY: i32 = 0x4b43;
const TOGGLE_AUTO: u32 = WM_APP + 16;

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
    Checking,
    Active,
    Blocked,
}

#[derive(Clone, Copy)]
struct Panel {
    theme: Theme,
    shortcut: Shortcut,
    auto: Auto,
    shortcut_ok: bool,
}

thread_local! {static PANEL:Cell<Panel> = const {Cell::new(Panel{theme:Theme::Storm,shortcut:Shortcut::Local,auto:Auto::Off,shortcut_ok:false})};}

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
    if tray::message(
        h,
        m,
        w,
        l,
        matches!(PANEL.get().auto, Auto::Active | Auto::Checking),
    ) {
        return LRESULT(0);
    }
    match m {
        WM_NCHITTEST if panel::point(h, l, true) == panel::Spot::Caption => {
            return LRESULT(HTCAPTION as isize)
        }
        WM_LBUTTONDOWN => match panel::point(h, l, false) {
            panel::Spot::Close => {
                let _ = PostMessageW(h, WM_CLOSE, WPARAM(0), LPARAM(0));
            }
            panel::Spot::Minimize => {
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
    Global,
    Switch(Theme),
    Toggle,
    Play,
    Stop,
    Ignore,
}
fn other(t: Theme) -> Theme {
    if t == Theme::Storm {
        Theme::Blade
    } else {
        Theme::Storm
    }
}
unsafe fn command(msg: &MSG, status: Panel) -> Action {
    use Action::*;
    match msg.message {
        TOGGLE_AUTO => Global,
        WM_HOTKEY if msg.wParam.0 == AUTO_KEY as usize && status.shortcut_ok => Global,
        WM_HOTKEY if msg.wParam.0 == HOTKEY as usize && status.shortcut == Shortcut::Global => Play,
        WM_KEYDOWN
            if msg.lParam.0 & (1 << 30) == 0
                && [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN]
                    .iter()
                    .all(|v| GetKeyState(v.0 as i32) >= 0) =>
        {
            match VIRTUAL_KEY(msg.wParam.0 as u16) {
                VK_F1 => Switch(Theme::Storm),
                VK_LEFT | VK_RIGHT => Switch(other(status.theme)),
                VK_F2 => Switch(Theme::Blade),
                VK_F3 if status.shortcut != Shortcut::Global => Play,
                VK_SPACE | VK_RETURN => Play,
                VK_ESCAPE => Stop,
                VK_F4 => Toggle,
                _ => Ignore,
            }
        }
        WM_LBUTTONDOWN => match panel::point(msg.hwnd, msg.lParam, false) {
            panel::Spot::Shortcut => Toggle,
            panel::Spot::Prev | panel::Spot::Next => Switch(other(status.theme)),
            panel::Spot::Preview => Play,
            panel::Spot::Global => Global,
            _ => Ignore,
        },
        _ => Ignore,
    }
}

unsafe fn run(benchmark: bool, quick: bool, lab: bool, load: bool) -> Result<i32> {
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
    let mut area = display()?;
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
        area.left,
        area.top,
        area.right - area.left,
        area.bottom - area.top,
        None,
        None,
        instance,
        None,
    )?;
    SetLayeredWindowAttributes(overlay, COLORREF(0), 255, LWA_ALPHA)?;
    let style = WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX;
    let dpi = GetDpiForSystem();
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
        if benchmark {
            w!("KeyBoom · 桌面合成测试")
        } else {
            w!("KeyBoom · 全局模式")
        },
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
    let mut status = Panel {
        theme: Theme::Storm,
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
    let tray_icon = if benchmark {
        None
    } else {
        tray::Tray::install(h)
    };
    let _ = ShowWindow(
        h,
        if load {
            SW_HIDE
        } else if benchmark && !lab {
            SW_SHOWNOACTIVATE
        } else {
            SW_SHOW
        },
    );
    let (pipe, renderer) = engine::channel();
    let idle_bench =
        std::env::args().any(|v| matches!(v.as_str(), "--idle-bench" | "--idle-quick"));
    if !benchmark && !std::env::args().any(|v| v == "--keep-canvas") {
        pipe.canvas_idle(Some(engine::CANVAS_IDLE), false);
    }
    let parent = h.0 as usize;
    let surface = overlay.0 as usize;
    let dimensions = size(area);
    thread::spawn(move || {
        if let Err(e) = renderer.run_on(HWND(surface as _), benchmark, Some(dimensions), !load) {
            if benchmark {
                let _ = std::fs::write("measurements/desktop-error.txt", e.to_string());
            }
            let _ = PostMessageW(HWND(parent as _), FAILED, WPARAM(1), LPARAM(0));
        }
    });

    let mut session: Option<Session> = None;
    let mut fixtures = None;
    if lab || load {
        if !pipe.enable() {
            return Ok(1);
        }
        let scope = if load {
            // No real application is eligible during a synthetic load test.
            Scope::Test([0, 0])
        } else {
            let pair = fields::launch().map_err(windows::core::Error::from)?;
            let ids = [pair.0.id(), pair.1.id()];
            fixtures = Some(pair);
            Scope::Test(ids)
        };
        session = Session::start(h, pipe.clone(), status.theme, scope);
        if session.is_none() {
            return Ok(2);
        }
    } else if benchmark {
        let tx = pipe.clone();
        thread::spawn(move || {
            let failed = bench::desktop(tx, quick).is_none();
            let _ = PostMessageW(HWND(parent as _), END, WPARAM(failed as usize), LPARAM(0));
        });
    } else if !pipe.enable() {
        return Ok(1);
    }
    let mut msg = MSG::default();
    let mut code = 0;
    let mut place = || -> Result<()> {
        let next = display()?;
        if next != area {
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
            if size(area) != (w, h) && !pipe.resize(w, h) {
                return Err(windows::core::Error::from(E_FAIL));
            }
            area = next;
        }
        Ok(())
    };
    while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
        if msg.hwnd == h {
            if session.as_ref().is_some_and(|s| s.matches(msg.wParam.0)) {
                match msg.message {
                    guard::STATUS if msg.lParam.0 == 1 => {
                        status.auto = Auto::Active;
                        if load {
                            let tx = pipe.clone();
                            thread::spawn(move || {
                                let failed = if idle_bench {
                                    bench::idle_bench(tx, quick)
                                } else {
                                    bench::global_load(tx)
                                }
                                .is_none();
                                let _ = PostMessageW(
                                    HWND(parent as _),
                                    END,
                                    WPARAM(failed as usize),
                                    LPARAM(0),
                                );
                            });
                        } else if let Some(pair) = fixtures.take() {
                            let tx = pipe.clone();
                            thread::spawn(move || {
                                let failed = bench::fields(tx, pair, quick).is_none();
                                let _ = PostMessageW(
                                    HWND(parent as _),
                                    END,
                                    WPARAM(failed as usize),
                                    LPARAM(0),
                                );
                            });
                        }
                    }
                    guard::STATUS => {
                        session = None;
                        status.auto = Auto::Blocked;
                        if lab || load {
                            code = 4;
                            break;
                        }
                    }
                    guard::MONITOR => place()?,
                    _ => (),
                }
            }
            if matches!(msg.message, END | FAILED) {
                code = msg.wParam.0 as i32;
                if !benchmark && msg.message == FAILED {
                    let _ = ShowWindow(overlay, SW_HIDE);
                    let _ = MessageBoxW(
                        h,
                        w!("透明画布创建或绘制失败。请确认 D3D11 与桌面合成可用。"),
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
                if let Some(s) = &session {
                    s.refresh(status.theme);
                }
            }
            if !benchmark {
                match command(&msg, status) {
                    Action::Global => {
                        pipe.clear();
                        let _ = ShowWindow(overlay, SW_HIDE);
                        status.auto = if session.take().is_some() {
                            Auto::Off
                        } else {
                            session = Session::start(h, pipe.clone(), status.theme, Scope::All);
                            if session.is_some() {
                                Auto::Checking
                            } else {
                                Auto::Blocked
                            }
                        };
                    }
                    Action::Toggle => {
                        status.shortcut = if status.shortcut == Shortcut::Global {
                            UnregisterHotKey(h, HOTKEY)?;
                            Shortcut::Local
                        } else {
                            register(h)
                        };
                    }
                    Action::Switch(theme) => {
                        pipe.clear();
                        status.theme = theme;
                        if let Some(s) = &session {
                            s.refresh(theme);
                        }
                    }
                    Action::Stop => {
                        session = None;
                        status.auto = Auto::Off;
                        pipe.clear();
                    }
                    Action::Play => {
                        place()?;
                        if !pipe.play(status.theme) {
                            code = 1;
                            break;
                        }
                    }
                    Action::Ignore => (),
                }
                let old = PANEL.get();
                if old.theme != status.theme
                    || old.shortcut != status.shortcut
                    || old.auto != status.auto
                {
                    PANEL.set(status);
                    if let Some(t) = &tray_icon {
                        t.update(status.auto == Auto::Active);
                    }
                    let _ = InvalidateRect(h, None, false);
                }
            }
        }
        let _ = TranslateMessage(&msg);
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
fn main() {
    if std::env::args().any(|v| v == "--fields" || v == "--lab-child") {
        std::process::exit(
            if fields::run(std::env::args().any(|v| v == "--lab-child")).is_ok() {
                0
            } else {
                1
            },
        );
    }
    let lab = std::env::args().any(|v| v == "--field-quick" || v == "--field-bench");
    let quick = std::env::args()
        .any(|v| matches!(v.as_str(), "--quick" | "--field-quick" | "--idle-quick"));
    let load = std::env::args().any(|v| {
        matches!(
            v.as_str(),
            "--global-load" | "--idle-bench" | "--idle-quick"
        )
    });
    let bench = quick || lab || load || std::env::args().any(|v| v == "--bench");
    unsafe {
        let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let exit = run(bench, quick, lab, load).unwrap_or_else(|err| {
            if !bench {
                let _ = MessageBoxW(
                    None,
                    &HSTRING::from(err.to_string()),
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
