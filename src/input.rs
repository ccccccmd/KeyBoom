use std::time::Duration;

pub const DEMO: [usize; 8] = [0x1e, 0x1f, 0x20, 0x21, 0x24, 0x25, 0x26, 0x1c];
pub const MODIFIERS: [usize; 6] = [0x1d, 0x11d, 0x38, 0x138, 0x15b, 0x15c];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Normal,
    Space,
    Enter,
    Delete,
}

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub xy: [f32; 2],
    pub from: Option<[f32; 2]>,
    pub combo: u32,
    pub burst: bool,
    pub kind: Kind,
}

pub fn position(scan: usize) -> Option<([f32; 2], Kind)> {
    let (x, y) = match scan {
        0x02..=0x0b => (0.102 + (scan - 2) as f32 * 0.067, 0.20),
        0x10..=0x19 => (0.143 + (scan - 16) as f32 * 0.067, 0.36),
        0x1e..=0x26 => (0.164 + (scan - 30) as f32 * 0.067, 0.52),
        0x2c..=0x32 => (0.196 + (scan - 44) as f32 * 0.067, 0.68),
        0x0e => return Some(([0.86, 0.20], Kind::Delete)),
        0x1c => return Some(([0.855, 0.52], Kind::Enter)),
        0x39 => return Some(([0.48, 0.82], Kind::Space)),
        _ => return None,
    };
    Some(([x, y], Kind::Normal))
}

pub struct Input {
    down: [bool; 512],
    last: Option<(Duration, usize)>,
    count: u32,
}

impl Default for Input {
    fn default() -> Self {
        Self::new()
    }
}
impl Input {
    pub fn new() -> Self {
        Self {
            down: [false; 512],
            last: None,
            count: 0,
        }
    }
    // Keys already held when the edit gets focus are blocked until release.
    pub fn hold(&mut self, scan: usize) {
        self.down[scan] = true;
    }
    pub fn key(&mut self, scan: usize, pressed: bool, now: Duration) -> Option<Hit> {
        let held = self.down.get_mut(scan)?;
        if std::mem::replace(held, pressed) || !pressed {
            return None;
        }
        if MODIFIERS.iter().any(|&i| self.down[i]) {
            return None;
        }
        let (xy, kind) = position(scan)?;
        if kind == Kind::Delete {
            return Some(Hit {
                xy,
                kind,
                from: None,
                combo: 0,
                burst: false,
            });
        }
        let mut from = None;
        if let Some((time, code)) = self.last {
            let gap = now.saturating_sub(time);
            if gap > Duration::from_millis(960) {
                self.count = 0
            }
            if code != scan && gap <= Duration::from_millis(370) {
                from = position(code).map(|p| p.0);
            }
        }
        self.last = Some((now, scan));
        self.count = self.count.saturating_add(1);
        Some(Hit {
            xy,
            kind,
            from,
            combo: self.count,
            burst: self.count.is_multiple_of(8),
        })
    }

    pub fn tap(&mut self, scan: usize, time: Duration) -> Option<Hit> {
        let h = self.key(scan, true, time);
        self.key(scan, false, time);
        h
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }
    #[test]
    fn boundaries() {
        for (gap, link, combo) in [
            (200, true, 2),
            (370, true, 2),
            (371, false, 2),
            (500, false, 2),
            (960, false, 2),
            (961, false, 1),
            (1200, false, 1),
        ] {
            let mut i = Input::new();
            i.tap(30, at(0));
            let h = i.tap(38, at(gap)).unwrap();
            assert_eq!((h.from.is_some(), h.combo), (link, combo));
        }
    }
    #[test]
    fn hold_and_shortcuts() {
        let mut i = Input::new();
        assert!(i.key(30, true, at(0)).is_some());
        assert!(i.key(30, true, at(2000)).is_none());
        i.key(30, false, at(2001));
        for m in MODIFIERS {
            i.key(m, true, at(2010));
            assert!(i.key(46, true, at(2011)).is_none());
            i.key(m, false, at(2012));
            assert!(i.key(46, true, at(2013)).is_none());
            i.key(46, false, at(2014));
        }
        i.key(42, true, at(2020));
        assert_eq!(i.tap(30, at(2020)).unwrap().combo, 1);
    }
    #[test]
    fn focus_reset_and_resync() {
        let mut i = Input::new();
        for k in &DEMO[..7] {
            i.tap(*k, at(0));
        }
        i = Input::new();
        i.hold(30);
        assert!(i.key(30, true, at(100)).is_none());
        i.key(30, false, at(120));
        assert_eq!(i.tap(30, at(150)).unwrap().combo, 1);
    }
    #[test]
    fn eight_twice() {
        let mut i = Input::new();
        for k in 0..16 {
            let h = i.tap(DEMO[k % 8], at(k as u64 * 150)).unwrap();
            assert_eq!(h.combo as usize, k + 1);
            assert_eq!(h.burst, k == 7 || k == 15);
            if k == 4 {
                assert!(h.xy[0] > 0.5 && h.from.unwrap()[0] < 0.5)
            }
            if k == 7 {
                assert_eq!(h.kind, Kind::Enter)
            }
        }
    }
    #[test]
    fn same_key_backspace_space() {
        let mut i = Input::new();
        i.tap(30, at(0));
        assert!(i.tap(30, at(150)).unwrap().from.is_none());
        assert_eq!(i.tap(14, at(900)).unwrap().kind, Kind::Delete);
        let space = i.tap(57, at(1200)).unwrap();
        assert_eq!(space.combo, 1);
        assert!(i.tap(0x11c, at(1210)).is_none());
        assert_eq!((0..512).filter(|&i| position(i).is_some()).count(), 39)
    }
}
