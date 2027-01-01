//! Subscribe only while the user has explicitly turned global effects on.
//! The window receives an activity notification. Never request the packet.
use std::{
    mem::size_of,
    time::{Duration, Instant},
};
use windows::{
    core::Result,
    Win32::{
        Foundation::HWND,
        UI::Input::{RegisterRawInputDevices, RAWINPUTDEVICE, RIDEV_INPUTSINK, RIDEV_REMOVE},
    },
};

// Only one device class. Leave legacy delivery and system shortcuts intact.
// Own the registration on the same thread that owns the visible controller.
pub(super) struct Subscription;
impl Subscription {
    pub(super) fn start(panel: HWND) -> Result<Self> {
        let device = RAWINPUTDEVICE {
            usUsagePage: 1,
            usUsage: 6,
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: panel,
        };
        unsafe {
            RegisterRawInputDevices(&[device], size_of::<RAWINPUTDEVICE>() as u32)?;
        }
        Ok(Self)
    }
}
impl Drop for Subscription {
    fn drop(&mut self) {
        let device = RAWINPUTDEVICE {
            usUsagePage: 1,
            usUsage: 6,
            dwFlags: RIDEV_REMOVE,
            hwndTarget: HWND::default(),
        };
        unsafe {
            let _ = RegisterRawInputDevices(&[device], size_of::<RAWINPUTDEVICE>() as u32);
        }
    }
}

// Without the packet there is no key or direction. Respond immediately to
// the first notification of a pair. An overlap may move the next effect to
// the first release. Never queue a speculative effect for a later time.
#[derive(Default)]
pub(super) struct Pairs {
    pending: Option<Instant>,
}
impl Pairs {
    pub(super) fn strike(&mut self, now: Instant) -> bool {
        if self
            .pending
            .take()
            .is_some_and(|t| now.saturating_duration_since(t) < Duration::from_secs(2))
        {
            false
        } else {
            self.pending = Some(now);
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "checks the process's Windows registration, without pumping input messages"]
    fn subscription_exists_only_for_its_owner_lifetime() -> Result<()> {
        use windows::{
            core::w,
            Win32::UI::{Input::GetRegisteredRawInputDevices, WindowsAndMessaging::*},
        };

        fn registrations() -> Vec<RAWINPUTDEVICE> {
            let mut slots = [RAWINPUTDEVICE::default(); 4];
            let mut count = slots.len() as u32;
            let read = unsafe {
                GetRegisteredRawInputDevices(
                    Some(slots.as_mut_ptr()),
                    &mut count,
                    size_of::<RAWINPUTDEVICE>() as u32,
                )
            };
            assert_ne!(read, u32::MAX);
            slots[..read as usize].to_vec()
        }

        // A private message-only window, no message loop or raw input reader.
        unsafe {
            let h = CreateWindowExW(
                WS_EX_NOACTIVATE,
                w!("STATIC"),
                w!(""),
                WINDOW_STYLE::default(),
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                None,
                None,
                None,
            )?;
            assert!(registrations().is_empty());
            for _ in 0..3 {
                let subscription = Subscription::start(h)?;
                let active = registrations();
                drop(subscription);
                assert_eq!(active.len(), 1);
                let d = active[0];
                assert_eq!((d.usUsagePage, d.usUsage), (1, 6));
                assert_eq!(d.dwFlags, RIDEV_INPUTSINK);
                assert_eq!(d.hwndTarget, h);
                assert!(registrations().is_empty());
            }
            DestroyWindow(h)?;
        }
        Ok(())
    }

    #[test]
    fn isolated_taps_produce_one_immediate_beat_each() {
        let t = Instant::now();
        let mut p = Pairs::default();
        for n in 0..96 {
            let start = t + Duration::from_millis(n * 130);
            assert!(p.strike(start));
            assert!(!p.strike(start + Duration::from_millis(67)));
        }
    }

    #[test]
    fn overlap_does_not_multiply_the_number_of_beats() {
        let mut p = Pairs::default();
        let t = Instant::now();
        let beats: Vec<_> = [0, 32, 80, 121]
            .into_iter()
            .filter(|ms| p.strike(t + Duration::from_millis(*ms)))
            .collect();
        assert_eq!(beats, [0, 80]);
        assert!(p.strike(t + Duration::from_secs(1)));
        assert!(p.strike(t + Duration::from_secs(4)));
    }
}
