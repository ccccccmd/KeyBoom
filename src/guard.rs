//! Desktop activity has no key, text, scan code, input device or control.
//! An opt-in session keeps only the current window and live animation state.
mod activity;

use crate::{
    engine::Pipe,
    fx::Theme,
    input::{Hit, Kind},
};
use std::time::{Duration, Instant};
use windows::{
    core::PWSTR,
    Win32::{
        Foundation::{CloseHandle, HWND},
        System::{SystemInformation::GetTickCount, Threading::*},
        UI::WindowsAndMessaging::{GetForegroundWindow, GetMessageTime, GetWindowThreadProcessId},
    },
};

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub(crate) struct Foreground {
    window: usize,
    pid: u32,
}
impl Foreground {
    fn current() -> Option<Self> {
        unsafe {
            let window = GetForegroundWindow();
            let mut pid = 0;
            if window.0.is_null()
                || GetWindowThreadProcessId(window, Some(&mut pid)) == 0
                || pid == 0
                || pid == std::process::id()
            {
                return None;
            }
            Some(Self {
                window: window.0 as usize,
                pid,
            })
        }
    }
    pub(crate) fn focused(self) -> bool {
        Self::current() == Some(self)
    }
}

fn exclusions() -> std::io::Result<Vec<String>> {
    use std::{fs, io::ErrorKind};
    let path = std::env::current_exe()?.with_file_name("KeyBoom-Exclude.txt");
    let mut rules = vec![
        "consent.exe",
        "logonui.exe",
        "credentialuibroker.exe",
        "keepass.exe",
        "keepassxc.exe",
        "bitwarden.exe",
        "1password.exe",
        "mstsc.exe",
        "windowsterminal.exe",
        "conhost.exe",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect::<Vec<_>>();
    match fs::read_to_string(path) {
        Ok(s) => {
            for line in s.trim_start_matches('\u{feff}').lines().map(str::trim) {
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                if !line.to_ascii_lowercase().ends_with(".exe")
                    || line.contains(['/', '\\', '*', '?'])
                {
                    return Err(std::io::Error::new(
                        ErrorKind::InvalidData,
                        "Invalid exclusion",
                    ));
                }
                rules.push(line.to_owned())
            }
        }
        Err(e) if e.kind() == ErrorKind::NotFound => (),
        Err(e) => return Err(e),
    }
    Ok(rules)
}

fn allowed_name(exe: &str, rules: &[String]) -> bool {
    !rules.iter().any(|rule| rule.eq_ignore_ascii_case(exe))
}

// Match the basename on a foreground transition. Never retain the path,
// inspect a window title, query an editor or access another process's memory.
fn allowed_process(pid: u32, rules: &[String]) -> bool {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let mut path = [0u16; 1024];
        let mut n = path.len() as u32;
        let ok =
            QueryFullProcessImageNameW(p, PROCESS_NAME_FORMAT(0), PWSTR(path.as_mut_ptr()), &mut n)
                .is_ok();
        let _ = CloseHandle(p);
        if !ok || n == 0 {
            return false;
        }
        let name = path[..n as usize]
            .rsplit(|c| *c == 92)
            .next()
            .unwrap_or_default();
        let Ok(exe) = String::from_utf16(name) else {
            return false;
        };
        allowed_name(&exe, rules)
    }
}

// The visual travels between a few anchors. Neither its position nor its colour
// encodes what the user typed. There is no key-to-position map in this path.
#[derive(Default)]
pub(crate) struct Rhythm {
    pairs: activity::Pairs,
    tail: Option<(Instant, [f32; 2])>,
    count: u32,
    last_burst: Option<Instant>,
}
impl Rhythm {
    pub(crate) fn notify(&mut self, at: Instant) -> Option<Hit> {
        self.pairs.strike(at).then(|| self.next(at))
    }

    #[cfg(feature = "diagnostics")]
    pub(crate) fn synthetic_tap(&mut self, at: Instant) -> Option<Hit> {
        // Feed the same pair estimator as the desktop without registering
        // any devices or synthesizing input into an application.
        let hit = self.notify(at)?;
        self.notify(at + Duration::from_millis(40))
            .is_none()
            .then_some(hit)
    }

    pub(crate) fn next(&mut self, at: Instant) -> Hit {
        let gap = self.tail.map(|(t, _)| at.saturating_duration_since(t));
        if gap.is_none_or(|g| g > Duration::from_millis(960)) {
            self.count = 0;
        }
        let from = self.tail.and_then(|(t, p)| {
            (at.saturating_duration_since(t) <= Duration::from_millis(370)).then_some(p)
        });
        let i = self.count % 12;
        let x = if i < 6 { i } else { 11 - i };
        let xy = [
            0.24 + 0.104 * x as f32,
            0.55 + [
                -0.035, 0.018, 0.052, -0.012, -0.067, 0.015, 0.08, 0.036, -0.018, 0.044, 0.005,
                -0.072,
            ][i as usize],
        ];
        self.count = self.count.saturating_add(1);
        self.tail = Some((at, xy));
        let burst = self.count.is_multiple_of(30)
            && self
                .last_burst
                .is_none_or(|t| at.saturating_duration_since(t) >= Duration::from_secs(15));
        if burst {
            self.last_burst = Some(at);
        }
        Hit {
            xy,
            from,
            combo: self.count,
            burst,
            kind: if burst { Kind::Enter } else { Kind::Normal },
        }
    }
}

#[derive(Default)]
struct Activity {
    foreground: Option<Foreground>,
    allowed: bool,
    rhythm: Rhythm,
}

impl Activity {
    fn switch(&mut self, foreground: Option<Foreground>, allowed: bool) {
        *self = Self {
            foreground,
            allowed,
            ..Self::default()
        };
    }

    fn pulse(&mut self, now: Instant) -> Option<Hit> {
        if self.foreground.is_some() && self.allowed {
            self.rhythm.notify(now)
        } else {
            None
        }
    }
}

pub struct Session {
    _subscription: activity::Subscription,
    excluded: Vec<String>,
    current: Activity,
    ready: Instant,
}

// Windows message time and the tick counter wrap together. Small negative
// differences are possible with the coarse clock. Use a monotonic deadline
// for activation so a long-running session never ages out after 24 days.
fn fresh(now: u32, time: u32, armed_for: Option<Duration>) -> bool {
    let age = now.wrapping_sub(time) as i32;
    (-16..=80).contains(&age)
        && armed_for.is_some_and(|d| {
            d + Duration::from_millis(16) >= Duration::from_millis(age.max(0) as u64)
        })
}

impl Session {
    pub fn start(panel: HWND, shortcut: bool) -> Option<Self> {
        let excluded = exclusions().ok()?;
        let subscription = activity::Subscription::start(panel).ok()?;
        let mut session = Self {
            _subscription: subscription,
            excluded,
            current: Activity::default(),
            ready: Instant::now(),
        };
        session.reset(shortcut);
        Some(session)
    }

    pub fn reset(&mut self, shortcut: bool) {
        self.current = Activity::default();
        // Ignore releases from the activation shortcut, without inspecting keys.
        self.ready = Instant::now() + Duration::from_millis(if shortcut { 250 } else { 0 });
    }

    // Only the window thread calls this. No message arguments enter the
    // activity or rendering path. The packet is left entirely to Windows.
    pub fn notify_activity(
        &mut self,
        pipe: &Pipe,
        theme: Theme,
        place: impl FnOnce() -> windows::core::Result<()>,
    ) -> windows::core::Result<()> {
        let now = Instant::now();
        if !fresh(
            unsafe { GetTickCount() },
            unsafe { GetMessageTime() } as u32,
            now.checked_duration_since(self.ready),
        ) {
            self.current.rhythm.pairs = activity::Pairs::default();
            return Ok(());
        }
        let foreground = Foreground::current();
        if self.current.foreground != foreground {
            if self.current.foreground.is_some() {
                pipe.clear();
            }
            let allowed = foreground.is_some_and(|fg| allowed_process(fg.pid, &self.excluded));
            self.current.switch(foreground, allowed);
        }
        if let (Some(foreground), Some(hit)) = (foreground, self.current.pulse(now)) {
            place()?;
            pipe.guarded(hit, now, theme, pipe.epoch(), foreground);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn foreground(pid: u32) -> Foreground {
        Foreground {
            window: pid as usize + 1,
            pid,
        }
    }

    #[test]
    fn application_identity_only_controls_exclusions() {
        let rules = vec!["private.exe".into()];
        for name in [
            "Weixin.exe",
            "WeChat.exe",
            "rider64.exe",
            "idea64.exe",
            "Code.exe",
            "devenv.exe",
            "notepad++.exe",
            "unlisted-editor.exe",
        ] {
            assert!(allowed_name(name, &rules));
        }
        assert!(!allowed_name("PRIVATE.EXE", &rules));
    }

    #[test]
    fn ordinary_apps_need_no_control_or_text_and_never_inherit_a_pair() {
        let mut state = Activity::default();
        let t = Instant::now();
        assert!(state.pulse(t).is_none());
        state.switch(Some(foreground(10)), true);
        assert_eq!(state.pulse(t).unwrap().combo, 1);
        state.switch(Some(foreground(20)), false);
        assert!(state.pulse(t).is_none());
        state.switch(Some(foreground(30)), true);
        for i in 0..96 {
            let at = t + Duration::from_millis(100 * i);
            assert_eq!(state.pulse(at).unwrap().combo, i as u32 + 1);
            assert!(state.pulse(at + Duration::from_millis(40)).is_none());
        }
        state.switch(None, false);
        assert!(state.pulse(t).is_none());
    }

    #[test]
    fn stale_notifications_and_shortcut_releases_are_ignored() {
        let armed = Some(Duration::from_secs(1));
        assert!(!fresh(100, 90, None));
        assert!(!fresh(190, 90, armed));
        assert!(fresh(8, u32::MAX - 5, armed));
        assert!(fresh(350, 350, Some(Duration::ZERO)));
        assert!(fresh(341, 350, armed));
        assert!(!fresh(350, 280, Some(Duration::from_millis(10))));
    }

    #[test]
    fn everyday_cooldown() {
        let start = Instant::now();
        let mut rhythm = Rhythm::default();
        for i in 1..=120 {
            let h = rhythm.next(start + Duration::from_millis(200 * i));
            assert_eq!(h.burst, i == 30 || i == 120);
        }
        let after = rhythm.next(start + Duration::from_secs(26));
        assert_eq!((after.combo, after.from), (1, None))
    }
}
