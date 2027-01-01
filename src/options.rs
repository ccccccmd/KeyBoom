//! Portable preferences for the Rift Peak panel. Only these four explicit
//! selections are saved. Sound and global activation always start off.
use std::{
    fs,
    io::{self, Read},
    path::Path,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Options(pub [u8; 4]);

impl Options {
    pub const DEFAULT: Self = Self([1, 1, 2, 2]);
    const VALUES: [[u8; 3]; 4] = [[75, 100, 125], [45, 100, 135], [50, 75, 100], [30, 60, 100]];
    pub fn value(self, row: usize) -> u8 {
        Self::VALUES[row][self.0[row] as usize]
    }

    fn read(path: &Path) -> Option<Self> {
        let mut buf = [0; 32];
        let n = fs::File::open(path).ok()?.read(&mut buf).ok()?;
        if n == buf.len() {
            return None;
        }
        let mut numbers = std::str::from_utf8(&buf[..n])
            .ok()?
            .split_ascii_whitespace();
        let mut choices = Self::DEFAULT;
        for (row, levels) in Self::VALUES.iter().enumerate() {
            let v = numbers.next()?.parse::<u8>().ok()?;
            choices.0[row] = levels.iter().position(|&item| item == v)? as u8;
        }
        numbers.next().is_none().then_some(choices)
    }
    pub fn load() -> Self {
        std::env::current_exe()
            .ok()
            .and_then(|p| Self::read(&p.with_file_name("KeyBoom-Peak.txt")))
            .unwrap_or(Self::DEFAULT)
    }
    pub fn save(self) -> io::Result<()> {
        let path = std::env::current_exe()?.with_file_name("KeyBoom-Peak.txt");
        fs::write(
            path,
            format!(
                "{} {} {} {}\n",
                self.value(0),
                self.value(1),
                self.value(2),
                self.value(3)
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn read_only_the_four_supported_levels() {
        let path = std::env::temp_dir().join(format!("keyboom-options-{}.txt", std::process::id()));
        for (line, expected) in [
            ("75 45 50 60\n", Some(Options([0, 0, 0, 1]))),
            ("100 100 100 100", Some(Options::DEFAULT)),
            ("100 200 100 100", None),
            ("125 45 50", None),
            ("125 45 50 60 1", None),
        ] {
            fs::write(&path, line).unwrap();
            assert_eq!(Options::read(&path), expected);
        }
        fs::remove_file(path).unwrap();
    }
}
