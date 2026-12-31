//! A disposable test window in its own process. Only the synthetic child
//! reads one-byte commands on stdin and only updates its OWN controls.
use std::{
    io::{Read, Write},
    process::{Child, Command, Stdio},
    thread,
};
use windows::{
    core::{w, Result, HSTRING},
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::{GetModuleHandleW, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

const STEP: u32 = WM_APP + 50;
const EM_SETPASSWORDCHAR: u32 = 0xcc;
const EM_GETPASSWORDCHAR: u32 = 0xd2;
const EM_GETMODIFY: u32 = 0xb8;
const EM_SETMODIFY: u32 = 0xb9;

pub fn launch() -> std::io::Result<(Child, Child)> {
    Ok((fixture()?, fixture()?))
}

fn fixture() -> std::io::Result<Child> {
    Command::new(std::env::current_exe()?)
        .arg("--lab-child")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_SETFOCUS {
        if let Ok(edit) = FindWindowExW(h, None, w!("EDIT"), None) {
            let _ = SetFocus(edit);
        }
    }
    if m == WM_DESTROY {
        PostQuitMessage(0);
        return LRESULT(0);
    }
    DefWindowProcW(h, m, w, l)
}

pub fn run(automated: bool) -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let module = HINSTANCE(GetModuleHandleW(None)?.0);
        // The lab only loads the system RichEdit, never an app-local DLL.
        let _rich = LoadLibraryExW(w!("msftedit.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
        let name = w!("KeyBoomFieldLab");
        let class = WNDCLASSW {
            hInstance: module,
            lpszClassName: name,
            lpfnWndProc: Some(proc),
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as _),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(windows::core::Error::from_win32());
        }
        let h = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            name,
            w!("KeyBoom · 独立输入测试"),
            WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            550,
            345,
            None,
            None,
            module,
            None,
        )?;
        let font = GetStockObject(DEFAULT_GUI_FONT);
        let mut edits = [HWND::default(); 4];
        for (n, label) in [
            "普通输入框  ·  F6",
            "模拟密码框  ·  F7",
            "第二个普通框  ·  F8",
            "RichEdit  ·  F9",
        ]
        .iter()
        .enumerate()
        {
            let y = 52 + n as i32 * 61;
            let title = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                &HSTRING::from(*label),
                WS_CHILD | WS_VISIBLE,
                20,
                y,
                170,
                24,
                h,
                None,
                module,
                None,
            )?;
            let style = WS_CHILD
                | WS_VISIBLE
                | WS_BORDER
                | WINDOW_STYLE(ES_AUTOHSCROLL as u32)
                | if n == 1 {
                    WINDOW_STYLE(ES_PASSWORD as u32)
                } else {
                    WINDOW_STYLE::default()
                };
            edits[n] = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                if n == 3 {
                    w!("RICHEDIT50W")
                } else {
                    w!("EDIT")
                },
                None,
                style,
                195,
                y - 4,
                305,
                26,
                h,
                None,
                module,
                None,
            )?;
            for el in [title, edits[n]] {
                SendMessageW(el, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
            }
        }
        let note = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("STATIC"),
            if automated {
                w!("自动测试中。仅写入固定样例，请勿操作或输入真实密码。")
            } else {
                w!("请先开启全局特效。仅供测试，请勿输入敏感内容。")
            },
            WS_CHILD | WS_VISIBLE,
            20,
            12,
            502,
            24,
            h,
            None,
            module,
            None,
        )?;
        SendMessageW(note, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
        let _ = ShowWindow(h, SW_SHOW);
        let _ = SetFocus(edits[0]);
        if automated {
            let dest = h.0 as usize;
            thread::spawn(move || {
                let mut buf = [0u8];
                while std::io::stdin().read_exact(&mut buf).is_ok() {
                    if PostMessageW(HWND(dest as _), STEP, WPARAM(buf[0] as usize), LPARAM(0))
                        .is_err()
                    {
                        return;
                    }
                }
                let _ = PostMessageW(HWND(dest as _), WM_CLOSE, WPARAM(0), LPARAM(0));
            });
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            if automated && msg.hwnd == h && msg.message == STEP {
                let mode = msg.wParam.0 as u8;
                let target = match mode {
                    b'p' => edits[1],
                    b'u' => edits[2],
                    b'e' => edits[3],
                    _ => edits[0],
                };
                let mut success = GetForegroundWindow() == h;
                if success && mode != b'?' {
                    if GetFocus() != target {
                        let _ = SetFocus(target);
                    }
                    if mode == b'm' || mode == b'r' {
                        let ch = if mode == b'm' { 42 } else { 0 };
                        SendMessageW(edits[0], EM_SETPASSWORDCHAR, WPARAM(ch), LPARAM(0));
                    }
                    // Deliver a fixed test character directly to our own EDIT.
                    // No desktop input or foreign window receives the message.
                    SendMessageW(target, EM_SETMODIFY, WPARAM(0), LPARAM(0));
                    SendMessageW(target, WM_CHAR, WPARAM(b'x' as usize), LPARAM(1));
                    let modified = SendMessageW(target, EM_GETMODIFY, WPARAM(0), LPARAM(0)).0 != 0;
                    let masked =
                        SendMessageW(target, EM_GETPASSWORDCHAR, WPARAM(0), LPARAM(0)).0 != 0;
                    success =
                        modified && masked == matches!(mode, b'p' | b'm') && GetFocus() == target;
                }
                if std::io::stdout()
                    .write_all(&[u8::from(success)])
                    .and_then(|_| std::io::stdout().flush())
                    .is_err()
                {
                    break;
                }
                continue;
            }
            if msg.message == WM_KEYDOWN && (0x75..=0x78).contains(&msg.wParam.0) {
                let _ = SetFocus(edits[msg.wParam.0 - 0x75]);
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        Ok(())
    }
}
