#![windows_subsystem = "windows"]
mod ui;

use fx::Theme;
use input::{Input, DEMO};
use keyboom::{bench, engine, fx, input};
use std::{cell::RefCell, mem::size_of, thread, time::Instant};
use windows::{
    core::{w, Result, HSTRING},
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::*,
            Input::{KeyboardAndMouse::*, *},
            WindowsAndMessaging::*,
        },
    },
};

const FINISH: u32 = WM_APP + 1;
const FAILED: u32 = WM_APP + 2;
const DEMO_TIMER: usize = 71;

struct App {
    edit: HWND,
    pipe: engine::Pipe,
    keys: Input,
    start: Instant,
    demo: usize,
    theme: Theme,
    bench: bool,
    style: ui::Style,
}
thread_local! {static APP:RefCell<Option<App>>=const{RefCell::new(None)};}
fn app(f: impl FnOnce(&mut App)) {
    APP.with_borrow_mut(|state| {
        if let Some(a) = state {
            f(a)
        }
    });
}

impl App {
    unsafe fn clear(&mut self, hwnd: HWND) {
        let _ = KillTimer(hwnd, DEMO_TIMER);
        self.demo = DEMO.len();
        self.keys = Input::new();
        self.pipe.clear()
    }
    unsafe fn focus(&mut self, hwnd: HWND) {
        self.clear(hwnd);
        for scan in (1..=0x39).chain(input::MODIFIERS) {
            if input::position(scan).is_none() && !input::MODIFIERS.contains(&scan) {
                continue;
            }
            let code = if scan >= 256 {
                0xe000 | (scan & 255)
            } else {
                scan
            };
            let vk = MapVirtualKeyW(code as u32, MAPVK_VSC_TO_VK_EX);
            if vk != 0 && GetKeyState(vk as i32) < 0 {
                self.keys.hold(scan);
            }
        }
    }
    unsafe fn simulate(&mut self, hwnd: HWND) {
        if self.demo >= DEMO.len() || GetForegroundWindow() != hwnd || GetFocus() != self.edit {
            self.clear(hwnd);
            return;
        }
        let at = Instant::now();
        if let Some(h) = self
            .keys
            .tap(DEMO[self.demo], at.duration_since(self.start))
        {
            self.pipe.send(h, at, self.theme);
        }
        self.demo += 1;
        if self.demo == DEMO.len() {
            let _ = KillTimer(hwnd, DEMO_TIMER);
            self.keys = Input::new();
        }
    }
    unsafe fn raw(&mut self, hwnd: HWND, lp: LPARAM, at: Instant) {
        if self.bench || GetForegroundWindow() != hwnd || GetFocus() != self.edit {
            return;
        }
        let mut raw = RAWINPUT::default();
        let mut n = size_of::<RAWINPUT>() as u32;
        let bytes = GetRawInputData(
            HRAWINPUT(lp.0 as _),
            RID_INPUT,
            Some((&mut raw as *mut RAWINPUT).cast()),
            &mut n,
            size_of::<RAWINPUTHEADER>() as u32,
        );
        if bytes == u32::MAX || raw.header.dwType != RIM_TYPEKEYBOARD.0 {
            return;
        }
        let k = raw.data.keyboard;
        if k.MakeCode == 0 || k.MakeCode > 127 || k.Flags & 4 != 0 {
            return;
        }
        let scan = k.MakeCode as usize + if k.Flags & 2 != 0 { 256 } else { 0 };
        if self.demo < DEMO.len() {
            // In particular, releasing F3 must not cancel the demo it started.
            if k.Flags & 1 != 0
                || (input::position(scan).is_none() && !input::MODIFIERS.contains(&scan))
            {
                return;
            }
            self.clear(hwnd);
        }
        if let Some(h) = self
            .keys
            .key(scan, k.Flags & 1 == 0, at.duration_since(self.start))
        {
            self.pipe.send(h, at, self.theme);
        }
    }
}

unsafe fn action(hwnd: HWND, cmd: u32) {
    let mut edit = HWND::default();
    app(|a| {
        if !a.bench {
            edit = a.edit
        }
    });
    if edit.0.is_null() {
        return;
    }
    let _ = SetFocus(edit);
    app(|a| {
        if cmd == 0 {
            return;
        }
        a.focus(hwnd);
        match cmd {
            1 => a.theme = Theme::Storm,
            2 => a.theme = Theme::Blade,
            3 => {
                a.demo = 0;
                SetTimer(hwnd, DEMO_TIMER, 150, None);
                a.simulate(hwnd);
            }
            _ => {}
        }
        let _ = InvalidateRect(hwnd, None, false);
    });
}

unsafe extern "system" fn window(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut paint);
            app(|a| a.style.paint(dc, a.theme, a.bench));
            let _ = EndPaint(hwnd, &paint);
        }
        WM_CTLCOLOREDIT => {
            let dc = HDC(wp.0 as _);
            SetTextColor(dc, ui::rgb(0xe9f4ff));
            SetBkColor(dc, ui::rgb(ui::FIELD));
            let mut brush = 0;
            app(|a| brush = a.style.field.0 as isize);
            return LRESULT(brush);
        }
        WM_SETFOCUS => action(hwnd, 0),
        WM_LBUTTONDOWN => {
            let x = lp.0 & 65535;
            let y = (lp.0 >> 16) & 65535;
            let cmd = match (x, y) {
                (658..=790, 12..=52) => 1,
                (791..=938, 12..=52) => 2,
                (758..=936, 621..=664) => 3,
                _ => 0,
            };
            action(hwnd, cmd)
        }
        WM_ACTIVATEAPP if wp.0 == 0 => app(|a| {
            if !a.bench {
                a.clear(hwnd)
            }
        }),
        WM_COMMAND => app(|a| {
            if lp.0 == a.edit.0 as isize && !a.bench {
                match (wp.0 >> 16) as u32 {
                    EN_SETFOCUS => a.focus(hwnd),
                    EN_KILLFOCUS => a.clear(hwnd),
                    _ => {}
                }
            }
        }),
        WM_INPUT => {
            let at = Instant::now();
            if wp.0 == 0 {
                app(|a| a.raw(hwnd, lp, at));
            }
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        WM_TIMER if wp.0 == DEMO_TIMER => app(|a| {
            if a.demo < DEMO.len() {
                a.simulate(hwnd)
            }
        }),
        FAILED => {
            let _ = MessageBoxW(
                hwnd,
                w!("D3D11 初始化或绘制失败，当前设备需要支持功能级别 11.0。"),
                w!("KeyBoom"),
                MB_OK | MB_ICONERROR,
            );
            PostQuitMessage(1);
        }
        FINISH => {
            PostQuitMessage(wp.0 as i32);
        }
        WM_CLOSE => {
            app(|a| a.clear(hwnd));
            PostQuitMessage(0);
        }
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

unsafe extern "system" fn stage(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_LBUTTONDOWN {
        if let Ok(parent) = GetParent(hwnd) {
            action(parent, 0)
        }
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

unsafe fn run(bench: bool, quick: bool) -> Result<i32> {
    let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let instance = HINSTANCE(GetModuleHandleW(None)?.0);
    let name = w!("KeyBoomWindow");
    let preview = w!("KeyBoomPreview");
    let class = WNDCLASSW {
        hInstance: instance,
        hCursor: LoadCursorW(None, IDC_ARROW)?,
        lpszClassName: name,
        lpfnWndProc: Some(window),
        ..Default::default()
    };
    if RegisterClassW(&class) == 0
        || RegisterClassW(&WNDCLASSW {
            lpszClassName: preview,
            lpfnWndProc: Some(stage),
            ..class
        }) == 0
    {
        return Err(windows::core::Error::from_win32());
    }
    let flags = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
    let mut size = RECT {
        left: 0,
        top: 0,
        right: 960,
        bottom: 704,
    };
    AdjustWindowRect(&mut size, flags, false)?;
    let caption = if bench {
        w!("KeyBoom · 本地合成测试")
    } else {
        w!("KeyBoom · 试打")
    };
    let hwnd = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        name,
        caption,
        flags,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        size.right - size.left,
        size.bottom - size.top,
        None,
        None,
        instance,
        None,
    )?;
    let view = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        preview,
        None,
        WS_CHILD | WS_VISIBLE,
        0,
        64,
        960,
        540,
        hwnd,
        None,
        instance,
        None,
    )?;
    let edit = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("EDIT"),
        None,
        WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
        40,
        630,
        680,
        27,
        hwnd,
        None,
        instance,
        None,
    )?;
    let style = ui::Style::new();
    SendMessageW(edit, WM_SETFONT, WPARAM(style.input.0 as usize), LPARAM(1));
    SendMessageW(edit, 0x00c5, WPARAM(2048), LPARAM(0)); // EM_SETLIMITTEXT
    let cue = if bench {
        w!("正在使用合成事件测试，不采集键盘输入")
    } else {
        w!("试打   A  S  D  F    J  K  L    Enter")
    };
    SendMessageW(edit, 0x1501, WPARAM(1), LPARAM(cue.as_ptr() as isize)); // EM_SETCUEBANNER
    let (pipe, renderer) = engine::channel();
    APP.with_borrow_mut(|slot| {
        *slot = Some(App {
            edit,
            pipe: pipe.clone(),
            start: Instant::now(),
            demo: 8,
            keys: Input::new(),
            theme: Theme::Storm,
            bench,
            style,
        })
    });
    if !bench {
        RegisterRawInputDevices(
            &[RAWINPUTDEVICE {
                usUsagePage: 1,
                usUsage: 6,
                hwndTarget: hwnd,
                ..Default::default()
            }],
            size_of::<RAWINPUTDEVICE>() as u32,
        )?;
    }
    let _ = ShowWindow(hwnd, if bench { SW_SHOWNOACTIVATE } else { SW_SHOW });
    if !bench {
        let _ = SetFocus(edit);
    }
    let parent = hwnd.0 as usize;
    let surface = view.0 as usize;
    thread::spawn(move || {
        if let Err(e) = renderer.run(HWND(surface as _), bench) {
            if bench {
                let _ = std::fs::write("measurements/gpu-error.txt", e.to_string());
            }
            let _ = PostMessageW(
                HWND(parent as _),
                if bench { FINISH } else { FAILED },
                WPARAM(1),
                LPARAM(0),
            );
        }
    });
    if bench {
        thread::spawn(move || {
            let failed =
                bench::run(pipe, quick, std::env::args().any(|a| a == "--recheck")).is_none();
            let _ = PostMessageW(
                HWND(parent as _),
                FINISH,
                WPARAM(failed as usize),
                LPARAM(0),
            );
        });
    } else {
        pipe.enable();
    }
    let mut msg = MSG::default();
    while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
        if !bench
            && msg.message == WM_KEYDOWN
            && (0x70..=0x72).contains(&msg.wParam.0)
            && [VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN]
                .iter()
                .all(|k| GetKeyState(k.0 as i32) >= 0)
        {
            if msg.lParam.0 & (1 << 30) == 0 {
                action(hwnd, msg.wParam.0 as u32 - 0x6f);
            }
            continue;
        }
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    Ok(msg.wParam.0 as i32)
}

fn main() {
    let quick = std::env::args().any(|a| a == "--quick");
    let bench = quick || std::env::args().any(|a| a == "--bench" || a == "--recheck");
    unsafe {
        match run(bench, quick) {
            Ok(status) => std::process::exit(status),
            Err(e) => {
                if !bench {
                    let _ = MessageBoxW(
                        None,
                        &HSTRING::from(e.to_string()),
                        w!("KeyBoom"),
                        MB_ICONERROR,
                    );
                }
                std::process::exit(1)
            }
        }
    }
}
