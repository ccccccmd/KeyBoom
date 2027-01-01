//! Only an explicit language selection creates a preference file. The
//! portable app and the standalone test look beside their own executable.
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use windows::Win32::Globalization::GetUserDefaultUILanguage;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Language {
    Zh,
    En,
}

impl Language {
    pub fn pick<T>(self, zh: T, en: T) -> T {
        match self {
            Self::Zh => zh,
            Self::En => en,
        }
    }

    pub fn other(self) -> Self {
        self.pick(Self::En, Self::Zh)
    }

    fn system(id: u16) -> Self {
        // The low ten bits of a LANGID are its primary language.
        if id & 0x03ff == 4 {
            Self::Zh
        } else {
            Self::En
        }
    }

    fn path() -> io::Result<PathBuf> {
        Ok(std::env::current_exe()?.with_file_name("KeyBoom-Language.txt"))
    }

    fn read(path: &Path) -> Option<Self> {
        use std::io::Read;
        let mut buf = [0; 3];
        let mut file = fs::File::open(path).ok()?;
        let n = file.read(&mut buf).ok()?;
        match &buf[..n] {
            b"zh" => Some(Self::Zh),
            b"en" => Some(Self::En),
            _ => None,
        }
    }

    pub fn load() -> Self {
        Self::path()
            .ok()
            .and_then(|p| Self::read(&p))
            .unwrap_or_else(|| Self::system(unsafe { GetUserDefaultUILanguage() }))
    }

    fn save(self, path: &Path) -> io::Result<()> {
        fs::write(path, self.pick(b"zh", b"en"))
    }

    pub fn remember(self) {
        // A read-only installation can still switch for this session.
        if let Ok(path) = Self::path() {
            let _ = self.save(&path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_chinese_variants_and_english_fallback() {
        for id in [0x0804, 0x0404, 0x0c04, 0x1004] {
            assert_eq!(Language::system(id), Language::Zh);
        }
        for id in [0x0409, 0x0809, 0x040c, 0] {
            assert_eq!(Language::system(id), Language::En);
        }
    }

    #[test]
    fn only_the_language_code_is_saved() {
        let dir = Path::new("target/language-test");
        fs::create_dir_all(dir).unwrap();
        let path = dir.join(format!("{}.txt", std::process::id()));
        fs::write(&path, b"invalid").unwrap();
        assert_eq!(Language::read(&path), None);
        for lang in [Language::En, Language::Zh] {
            lang.save(&path).unwrap();
            assert_eq!(fs::metadata(&path).unwrap().len(), 2);
            assert_eq!(Language::read(&path), Some(lang));
            assert_eq!(lang.other().other(), lang);
        }
        fs::remove_file(path).unwrap();
    }
}
