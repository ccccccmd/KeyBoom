//! Standalone manual activity test. Deliberately contains no edit control.
//! The preview app must work even when Windows exposes only a window.
use windows::{
    core::{w, Result},
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
};

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_DESTROY {
        PostQuitMessage(0);
        return LRESULT(0);
    }
    DefWindowProcW(h, m, w, l)
}

pub fn run(lang: super::Language) -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let module = HINSTANCE(GetModuleHandleW(None)?.0);
        let name = w!("KeyBoomActivityTest");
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
        let scale = |n: i32| n * GetDpiForSystem() as i32 / 96;
        let h = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            name,
            lang.pick(w!("KeyBoom · 敲击测试"), w!("KeyBoom · Typing test")),
            WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            scale(500),
            scale(176),
            None,
            None,
            module,
            None,
        )?;
        let label = CreateWindowExW(
            WINDOW_EX_STYLE::default(), w!("STATIC"),
            lang.pick(
                w!("先在主面板开启全局特效，再切回这个窗口。\r\n\r\n敲几下空格或回车，观察屏幕角落。\r\n这里没有输入框，请勿使用敏感内容。"),
                w!("Turn on global effects in KeyBoom, then return here.\r\n\r\nPress Space or Enter a few times to try the effect.\r\nThere is no text box. Do not type sensitive information."),
            ),
            WS_CHILD | WS_VISIBLE,
            scale(22), scale(20), scale(452), scale(104), h, None, module, None,
        )?;
        let font = GetStockObject(DEFAULT_GUI_FONT);
        SendMessageW(label, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
        let _ = ShowWindow(h, SW_SHOW);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            DispatchMessageW(&msg);
        }
        Ok(())
    }
}
