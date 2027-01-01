use super::{Auto, Panel};
use std::{cell::Cell, mem::size_of};
use windows::{
    core::w,
    Win32::{
        Foundation::*,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};
const TRAY: u32 = WM_APP + 28;
pub const REFRESH: u32 = WM_APP + 29;
thread_local! {
    static AVAILABLE:Cell<bool>=const{Cell::new(false)};
    static TASKBAR_CREATED: Cell<u32> = const {Cell::new(0)};
}
pub struct Tray(NOTIFYICONDATAW);
fn tip(n: &mut NOTIFYICONDATAW, panel: Panel) {
    let s = match panel.auto {
        Auto::Active => panel
            .language
            .pick("KeyBoom · 全局特效已开启", "KeyBoom · Global effects on"),
        Auto::Off => panel
            .language
            .pick("KeyBoom · 全局特效已关闭", "KeyBoom · Global effects off"),
        Auto::Blocked => panel.language.pick(
            "KeyBoom · 全局特效开启失败",
            "KeyBoom · Global effects unavailable",
        ),
    };
    n.szTip.fill(0);
    for (dst, c) in n.szTip.iter_mut().zip(s.encode_utf16()) {
        *dst = c
    }
}
impl Tray {
    pub unsafe fn install(h: HWND, panel: Panel) -> Option<Self> {
        TASKBAR_CREATED.set(RegisterWindowMessageW(w!("TaskbarCreated")));
        let icon = super::panel::icon(GetSystemMetrics(SM_CXSMICON)).ok()?;
        let mut n = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: h,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: TRAY,
            hIcon: icon,
            ..Default::default()
        };
        tip(&mut n, panel);
        if !Shell_NotifyIconW(NIM_ADD, &n).as_bool() {
            let _ = DestroyIcon(icon);
            return None;
        }
        AVAILABLE.set(true);
        Some(Self(n))
    }
    unsafe fn update(&self, panel: Panel) {
        let mut data = self.0;
        tip(&mut data, panel);
        AVAILABLE.set(
            Shell_NotifyIconW(NIM_MODIFY, &data).as_bool()
                || Shell_NotifyIconW(NIM_ADD, &data).as_bool(),
        );
    }
}
// Explorer may lose the tray during a hotkey toggle as well as on restart.
// Do not strand a hidden panel if neither updating nor adding the icon works.
pub unsafe fn refresh(h: HWND, icon: &mut Option<Tray>, panel: Panel) {
    if icon.is_none() {
        *icon = Tray::install(h, panel);
    }
    if let Some(t) = icon {
        t.update(panel);
    }
    if !AVAILABLE.get() && !IsWindowVisible(h).as_bool() {
        let _ = ShowWindow(h, SW_SHOWMINNOACTIVE);
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            AVAILABLE.set(false);
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.0);
            let _ = DestroyIcon(self.0.hIcon);
        }
    }
}
unsafe fn restore(h: HWND) {
    let _ = ShowWindow(h, SW_RESTORE);
    let _ = SetForegroundWindow(h);
}
pub unsafe fn message(h: HWND, m: u32, w: WPARAM, l: LPARAM, panel: Panel) -> bool {
    if m != 0 && m == TASKBAR_CREATED.get() {
        AVAILABLE.set(false);
        let _ = PostMessageW(h, REFRESH, WPARAM(0), LPARAM(0));
        return true;
    }
    if !AVAILABLE.get() {
        return false;
    }
    if m == WM_CLOSE {
        let _ = ShowWindow(h, SW_MINIMIZE);
        return true;
    }
    if m == WM_SIZE && w.0 as u32 == SIZE_MINIMIZED {
        let _ = ShowWindow(h, SW_HIDE);
        return true;
    }
    if m != TRAY {
        return false;
    }
    match l.0 as u32 {
        WM_LBUTTONUP => restore(h),
        WM_RBUTTONUP => {
            if let Ok(menu) = CreatePopupMenu() {
                let lang = panel.language;
                let _ = AppendMenuW(
                    menu,
                    MF_STRING,
                    1,
                    lang.pick(w!("打开 KeyBoom"), w!("Open KeyBoom")),
                );
                let _ = AppendMenuW(
                    menu,
                    MF_STRING,
                    2,
                    if panel.auto == Auto::Active {
                        lang.pick(w!("暂停全局特效"), w!("Pause global effects"))
                    } else {
                        lang.pick(w!("开启全局特效"), w!("Enable global effects"))
                    },
                );
                let _ = AppendMenuW(menu, MF_STRING, 4, lang.pick(w!("English"), w!("简体中文")));
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
                let _ = AppendMenuW(
                    menu,
                    MF_STRING,
                    3,
                    lang.pick(w!("退出 KeyBoom"), w!("Quit KeyBoom")),
                );
                let mut p = POINT::default();
                let _ = GetCursorPos(&mut p);
                let _ = SetForegroundWindow(h);
                let cmd =
                    TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, h, None).0;
                let _ = DestroyMenu(menu);
                match cmd {
                    1 => restore(h),
                    2 => {
                        let _ = PostMessageW(h, super::TOGGLE_AUTO, WPARAM(0), LPARAM(0));
                    }
                    3 => PostQuitMessage(0),
                    4 => {
                        let _ = PostMessageW(h, super::TOGGLE_LANGUAGE, WPARAM(0), LPARAM(0));
                    }
                    _ => {}
                }
                let _ = PostMessageW(h, WM_NULL, WPARAM(0), LPARAM(0));
            }
        }
        _ => {}
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Language;

    #[test]
    fn tip_refreshes_language_and_clears_the_previous_status() {
        let mut icon = NOTIFYICONDATAW::default();
        for (language, auto, expected) in [
            (
                Language::En,
                Auto::Blocked,
                "KeyBoom · Global effects unavailable",
            ),
            (Language::Zh, Auto::Off, "KeyBoom · 全局特效已关闭"),
            (Language::En, Auto::Active, "KeyBoom · Global effects on"),
        ] {
            tip(
                &mut icon,
                Panel {
                    language,
                    auto,
                    ..Panel::DEFAULT
                },
            );
            let units = icon.szTip;
            let text = String::from_utf16(&units).unwrap();
            assert_eq!(text.trim_end_matches('\0'), expected);
        }
    }
}
