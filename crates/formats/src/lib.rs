// SPDX-License-Identifier: GPL-3.0-or-later
//! Parsers for the data files of the original game. No game logic lives here.
//!
//! Every parser takes bytes (or text) and returns plain Rust structs; file access is left to the caller
//! except for the small [`GameDir`] helper. Specs: `docs/formats/*.md`.

pub mod bmp;
pub mod chunks;
pub mod help;
pub mod locations;
pub mod names;
pub mod pack;
pub mod pack_write;
pub mod pal;
pub mod save;
pub mod smk;
pub mod sound;
pub mod spr;
pub mod tables;
pub mod tyl;
pub mod vehscript;
// people / vehicle sprites and portrait tables (+ their shared reader)
mod cur;
pub mod heads;
pub mod people;
pub mod vehicles;
pub mod xtx;

use std::fmt;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The data ended before a structure was complete.
    Truncated { what: &'static str, need: usize, have: usize },
    /// A field had a value the format does not allow.
    Invalid(String),
    Io(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Truncated { what, need, have } => write!(f, "{what}: need {need} bytes, have {have}"),
            Error::Invalid(s) => write!(f, "invalid data: {s}"),
            Error::Io(s) => write!(f, "I/O error: {s}"),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

/// The player's selected install folder and the exact executable chosen for its data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameDir {
    pub root: PathBuf,
    executable: Option<PathBuf>,
}


fn missing_game_exe_message(path: Option<&Path>) -> String {
    match path {
        Some(path) => format!("OpenGOC could not identify the game's 32-bit executable in \"{}\". Select the executable file, or choose its folder with --game-dir.", path.display()),
        None => "Choose the game's executable with --game-exe, set OPENGOC_GAME_EXE, or add game_exe = \"...\" to opengoc.toml. A folder may also be supplied with --game-dir, OPENGOC_GAME_DIR, or game_dir.".into(),
    }
}

impl GameDir {
    pub fn new(root: impl Into<PathBuf>) -> GameDir {
        Self::from_root(root.into())
    }

    pub fn from_root(root: PathBuf) -> GameDir {
        let selected = std::env::var_os("OPENGOC_GAME_EXE").map(PathBuf::from).filter(|p| p.parent() == Some(root.as_path()));
        let executable = selected.or_else(|| find_game_executable(&root));
        GameDir { root, executable }
    }

    pub fn from_executable(executable: PathBuf) -> Result<GameDir> {
        if !is_game_executable(&executable) {
            return Err(Error::Io(missing_game_exe_message(executable.parent())));
        }
        let root = executable.parent().unwrap_or_else(|| Path::new(".")).to_path_buf();
        Ok(GameDir { root, executable: Some(executable) })
    }

    /// Finds an explicitly selected executable, then a selected folder. No default install location is searched.
    /// A folder is accepted only when it contains one matching 32-bit PE executable.
    pub fn locate(args: &[String]) -> Result<GameDir> {
        let arg = |name: &str| args.windows(2).find(|w| w[0] == name).map(|w| PathBuf::from(&w[1]));
        let from_toml = |wanted: &str| {
            let text = std::fs::read_to_string("opengoc.toml").ok()?;
            text.lines().filter_map(|l| l.split_once('=')).find_map(|(k, v)| {
                (k.trim() == wanted).then(|| PathBuf::from(v.trim().trim_matches('"')))
            })
        };
        if let Some(exe) = arg("--game-exe") {
            let mut game = Self::from_executable(exe)?;
            if let Some(root) = arg("--game-dir") {
                game.root = root;
            }
            return Ok(game);
        }
        if let Some(root) = arg("--game-dir") {
            return Self::from_selected_root(root);
        }
        if let Some(exe) = std::env::var_os("OPENGOC_GAME_EXE").map(PathBuf::from) {
            return Self::from_executable(exe);
        }
        if let Some(root) = std::env::var_os("OPENGOC_GAME_DIR").map(PathBuf::from) {
            return Self::from_selected_root(root);
        }
        if let Some(exe) = from_toml("game_exe") {
            return Self::from_executable(exe);
        }
        if let Some(root) = from_toml("game_dir") {
            return Self::from_selected_root(root);
        }
        Err(Error::Io(missing_game_exe_message(None)))
    }

    fn from_selected_root(root: PathBuf) -> Result<GameDir> {
        let game = Self::from_root(root);
        if game.executable.is_some() {
            Ok(game)
        } else {
            Err(Error::Io(missing_game_exe_message(Some(&game.root))))
        }
    }

    /// `rel` uses `/` or `\\`; matching is exact on case-sensitive file systems.
    pub fn path(&self, rel: &str) -> PathBuf {
        rel.split(['/', '\\']).fold(self.root.clone(), |p, part| p.join(part))
    }

    pub fn read(&self, rel: &str) -> Result<Vec<u8>> {
        let p = self.path(rel);
        std::fs::read(&p).map_err(|e| Error::Io(format!("{}: {e}", p.display())))
    }

    pub fn read_executable(&self) -> Result<Vec<u8>> {
        let p = self.executable.as_ref().ok_or_else(|| Error::Io(missing_game_exe_message(Some(&self.root))))?;
        std::fs::read(p).map_err(|e| Error::Io(format!("{}: {e}", p.display())))
    }

    pub fn has_executable(&self) -> bool {
        self.executable.as_ref().is_some_and(|p| p.is_file())
    }

    pub fn executable(&self) -> Option<&Path> {
        self.executable.as_deref()
    }

    pub fn exists(&self, rel: &str) -> bool {
        self.path(rel).exists()
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
}

fn find_game_executable(root: &Path) -> Option<PathBuf> {
    let mut matches = std::fs::read_dir(root).ok()?.filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("exe")))
        .filter(|path| is_game_executable(path));
    let first = matches.next()?;
    matches.next().is_none().then_some(first)
}

fn is_game_executable(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else { return false };
    if !(1_000_000..=16_000_000).contains(&meta.len()) {
        return false;
    }
    let Ok(bytes) = std::fs::read(path) else { return false };
    if bytes.len() < 0x40 || &bytes[..2] != b"MZ" {
        return false;
    }
    let pe = u32::from_le_bytes(bytes[0x3c..0x40].try_into().unwrap()) as usize;
    bytes.get(pe..pe.saturating_add(26)).is_some_and(|h| {
        &h[..4] == b"PE\0\0"
            && u16::from_le_bytes([h[4], h[5]]) == 0x14c
            && u16::from_le_bytes([h[24], h[25]]) == 0x10b
    })
}

/// Little-endian reader over a byte slice with bounds-checked accessors.
pub(crate) struct Reader<'a> {
    data: &'a [u8],
    what: &'static str,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(data: &'a [u8], what: &'static str) -> Self {
        Reader { data, what }
    }

    pub(crate) fn bytes(&self, off: usize, len: usize) -> Result<&'a [u8]> {
        off.checked_add(len)
            .and_then(|end| self.data.get(off..end))
            .ok_or(Error::Truncated { what: self.what, need: off.saturating_add(len), have: self.data.len() })
    }

    pub(crate) fn u32(&self, off: usize) -> Result<u32> {
        Ok(u32::from_le_bytes(self.bytes(off, 4)?.try_into().unwrap()))
    }

    pub(crate) fn i16(&self, off: usize) -> Result<i16> {
        Ok(i16::from_le_bytes(self.bytes(off, 2)?.try_into().unwrap()))
    }
}

/// Shared by downstream test crates: selected game data from the explicit environment variables, or `None` when unavailable.
#[doc(hidden)]
pub fn test_game_dir() -> Option<GameDir> {
    if let Some(exe) = std::env::var_os("OPENGOC_GAME_EXE").map(PathBuf::from) {
        return GameDir::from_executable(exe).ok();
    }
    std::env::var_os("OPENGOC_GAME_DIR").map(PathBuf::from).and_then(|p| {
        let game = GameDir::from_root(p);
        game.has_executable().then_some(game)
    })
}

#[cfg(test)]
mod game_dir_tests {
    use super::*;

    #[test]
    fn folder_without_matching_executable_is_rejected() {
        let err = GameDir::locate(&["--game-dir".into(), "not-an-install".into()]).unwrap_err().to_string();
        assert!(err.contains("Select the executable file"));
    }

    #[test]
    fn selected_executable_uses_its_parent_as_root() {
        let root = std::env::temp_dir().join(format!("opengoc-game-dir-test-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let exe = root.join("selected.bin");
        let mut bytes = vec![0; 1_000_000];
        bytes[..2].copy_from_slice(b"MZ");
        bytes[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        bytes[0x80..0x84].copy_from_slice(b"PE\0\0");
        bytes[0x84..0x86].copy_from_slice(&0x14cu16.to_le_bytes());
        bytes[0x98..0x9a].copy_from_slice(&0x10bu16.to_le_bytes());
        std::fs::write(&exe, bytes).unwrap();
        let args = vec!["--game-exe".to_string(), exe.to_string_lossy().into_owned()];
        let game = GameDir::locate(&args).unwrap();
        assert_eq!(game.root(), root.as_path());
        assert_eq!(game.executable(), Some(exe.as_path()));

        let data_root = root.join("data");
        std::fs::create_dir_all(&data_root).unwrap();
        let args = vec![
            "--game-exe".to_string(), exe.to_string_lossy().into_owned(),
            "--game-dir".to_string(), data_root.to_string_lossy().into_owned(),
        ];
        let game = GameDir::locate(&args).unwrap();
        assert_eq!(game.root(), data_root.as_path());
        assert_eq!(game.executable(), Some(exe.as_path()));
        std::fs::remove_dir_all(root).unwrap();
    }
}

/// Whether tests can read game data. Tests must skip rather than consult a machine-specific default.
pub fn test_install_present() -> bool {
    if let Some(exe) = std::env::var_os("OPENGOC_GAME_EXE").map(PathBuf::from) {
        return is_game_executable(&exe);
    }
    std::env::var_os("OPENGOC_GAME_DIR").map(PathBuf::from).is_some_and(|p| find_game_executable(&p).is_some())
}
