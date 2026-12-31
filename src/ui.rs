use keyboom::fx::Theme;
use windows::{
    core::w,
    Win32::{Foundation::*, Graphics::Gdi::*},
};
pub const FIELD: u32 = 0x182337;
pub fn rgb(v: u32) -> COLORREF {
    COLORREF((v & 255) << 16 | (v & 0xff00) | ((v >> 16) & 255))
}
pub struct Style {
    pub field: HBRUSH,
    pub input: HFONT,
    title: HFONT,
    regular: HFONT,
    small: HFONT,
}
impl Style {
    pub unsafe fn new() -> Self {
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
        Self {
            field: CreateSolidBrush(rgb(FIELD)),
            title: font(23, 700),
            regular: font(16, 600),
            input: font(19, 400),
            small: font(14, 400),
        }
    }
    pub unsafe fn paint(&self, dc: HDC, theme: Theme, bench: bool) {
        let foreground = 0xe6edf8;
        let muted = 0xaabbd2;
        let accent = if theme == Theme::Storm {
            0x6cd6ff
        } else {
            0x6df6d0
        };
        let panel = |left, top, right, bottom, col| {
            let b = CreateSolidBrush(rgb(col));
            FillRect(
                dc,
                &RECT {
                    left,
                    top,
                    right,
                    bottom,
                },
                b,
            );
            let _ = DeleteObject(b);
        };
        let label = |x, y, font: HFONT, col, s: &str| {
            let old = SelectObject(dc, font);
            SetTextColor(dc, rgb(col));
            let _ = TextOutW(dc, x, y, &s.encode_utf16().collect::<Vec<u16>>());
            SelectObject(dc, old);
        };
        SetBkMode(dc, TRANSPARENT);
        panel(0, 0, 960, 704, 0x0d1422);
        panel(0, 63, 960, 64, 0x253248);
        panel(0, 604, 960, 605, 0x253248);
        // Two tapering strokes form the brand spark.
        for (x, y, d, col) in [(35, 32, 13, accent), (48, 22, 5, foreground)] {
            for i in -d..=d {
                let w = (d - i32::abs(i)).pow(3) / (d * d);
                panel(x - w, y + i, x + w + 1, y + i + 1, col)
            }
        }
        label(61, 16, self.title, foreground, "KeyBoom");
        label(
            194,
            23,
            self.small,
            muted,
            if bench {
                "合成测试"
            } else {
                "键盘试打"
            },
        );
        if !bench {
            for (x, theme_id, name) in [
                (658, Theme::Storm, "雷霆熔金   F1"),
                (796, Theme::Blade, "次元剑气   F2"),
            ] {
                let active = theme_id == theme;
                if active {
                    panel(x, 12, x + 138, 52, 0x18283b);
                    panel(x + 13, 50, x + 125, 52, accent);
                }
                label(
                    x + 17,
                    21,
                    self.regular,
                    if active { accent } else { muted },
                    name,
                );
            }
        }
        panel(24, 621, 737, 665, FIELD);
        panel(24, 663, 737, 665, accent);
        panel(758, 621, 936, 665, accent);
        label(
            791,
            632,
            self.regular,
            0x0b1523,
            if bench {
                "自动测试中"
            } else {
                "演示八击   F3"
            },
        );
        label(
            26,
            674,
            self.small,
            muted,
            if bench {
                "固定序列  /  请保持窗口可见，完成后自动退出"
            } else {
                "依次敲击  A  S  D  F  J  K  L  Enter    ·    仅在输入框内响应    ·    试打文本不保存"
            },
        );
    }
}
impl Drop for Style {
    fn drop(&mut self) {
        unsafe {
            for f in [self.title, self.regular, self.input, self.small] {
                let _ = DeleteObject(f);
            }
            let _ = DeleteObject(self.field);
        }
    }
}
