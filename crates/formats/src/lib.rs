// SPDX-License-Identifier: GPL-3.0-or-later
//! Parsers for the data files of the original game. No game logic lives here.
//!
//! Every parser takes bytes (or text) and returns plain Rust structs; file access is left to the caller
//! except for the small [`GameDir`] helper. Specs: `docs/formats/*.md`.

pub mod actor_desc;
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
pub mod street_masks;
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

/// Classification used to keep simulation data on the install.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetCategory {
    GraphicsSprites, UiArt, MapTiles, ActorSprites, Fonts, Sound, Music, Video, Text, Tables, Scenarios,
}

impl AssetCategory {
    pub fn is_presentation(self) -> bool {
        matches!(self, Self::GraphicsSprites | Self::UiArt | Self::MapTiles | Self::Fonts | Self::Sound | Self::Music | Self::Video)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetPack {
    root: PathBuf,
    packonly: bool,
}

/// The player's selected install folder and the exact executable chosen for its data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameDir {
    pub root: PathBuf,
    executable: Option<PathBuf>,
    pack: Option<AssetPack>,
}


fn missing_game_exe_message(path: Option<&Path>) -> String {
    match path {
        Some(path) => format!(
            "OpenGOC could not find a matching 32-bit game executable in \"{}\". Choose the correct game-install folder, or select the game's executable in the launcher (or pass --game-exe <path>).",
            path.display()
        ),
        None => "Choose the game's executable with --game-exe, set OPENGOC_GAME_EXE, or add game_exe = \"...\" to opengoc.toml. You can instead choose its folder with --game-dir, OPENGOC_GAME_DIR, or game_dir.".into(),
    }
}

impl GameDir {
    pub fn new(root: impl Into<PathBuf>) -> GameDir {
        Self::from_root(root.into())
    }

    pub fn from_root(root: PathBuf) -> GameDir {
        let selected = std::env::var_os("OPENGOC_GAME_EXE").map(PathBuf::from).filter(|p| p.parent() == Some(root.as_path()));
        let executable = selected.or_else(|| find_game_executable(&root));
        GameDir { root, executable, pack: None }
    }

    pub fn from_executable(executable: PathBuf) -> Result<GameDir> {
        if !is_game_executable(&executable) {
            return Err(Error::Io(format!(
                "OpenGOC could not use \"{}\" as the game's 32-bit executable. In the launcher, use Browse... to select the original game's executable, or pass --game-exe <path-to-executable>.",
                executable.display()
            )));
        }
        let root = executable.parent().unwrap_or_else(|| Path::new(".")).to_path_buf();
        Ok(GameDir { root, executable: Some(executable), pack: None })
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
        let selected = std::env::var_os("OPENGOC_GAME_EXE")
            .map(PathBuf::from)
            .filter(|path| path.parent() == Some(root.as_path()) && is_game_executable(path));
        if let Some(executable) = selected {
            return Ok(GameDir { root, executable: Some(executable), pack: None });
        }
        let matches = find_game_executables(&root);
        match matches.len() {
            1 => Ok(GameDir { root, executable: matches.into_iter().next(), pack: None }),
            0 => Err(Error::Io(missing_game_exe_message(Some(&root)))),
            _ => Err(Error::Io(format!(
                "OpenGOC found multiple possible 32-bit game executables in \"{}\". In the launcher, use Browse... to select the original game's executable itself, or pass --game-exe <path-to-executable>.",
                root.display()
            ))),
        }
    }

    /// `rel` uses `/` or `\\`; missing components are matched without ASCII case on case-sensitive filesystems.
    pub fn path(&self, rel: &str) -> PathBuf {
        let mut path = self.root.clone();
        for part in rel.split(['/', '\\']).filter(|part| !part.is_empty()) {
            let exact = path.join(part);
            if exact.exists() {
                path = exact;
                continue;
            }
            let mut matches: Vec<_> = std::fs::read_dir(&path)
                .into_iter()
                .flatten()
                .filter_map(|entry| entry.ok().map(|entry| entry.file_name()))
                .filter(|name| name.to_str().is_some_and(|name| name.eq_ignore_ascii_case(part)))
                .collect();
            matches.sort();
            path = matches.first().map_or(exact, |name| path.join(name));
        }
        path
    }

    pub fn with_pack(mut self, root: impl Into<PathBuf>, packonly: bool) -> Self {
        self.pack = Some(AssetPack { root: root.into(), packonly });
        self
    }

    pub fn has_pack(&self) -> bool {
        self.pack.is_some()
    }

    /// Whether a selected pack permits install fallback for presentation assets.
    pub fn has_mixed_pack(&self) -> bool {
        self.pack.as_ref().is_some_and(|pack| !pack.packonly)
    }

    /// An optional pack-supplied actor description; malformed or unreadable files are errors.
    pub fn pack_actor_description(&self) -> Result<Option<actor_desc::ActorDescription>> {
        let Some(pack) = &self.pack else { return Ok(None) };
        let source = GameDir { root: pack.root.clone(), executable: None, pack: None };
        let json_path = source.path("actors.json");
        let path = if json_path.exists() { json_path } else { source.path("actors.toml") };
        match std::fs::read_to_string(&path) {
            Ok(text) => actor_desc::ActorDescription::parse(&text).map(Some),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(Error::Io(format!("{}: {e}", path.display()))),
        }
    }

    pub fn path_cat(&self, cat: AssetCategory, rel: &str) -> Result<PathBuf> {
        if rel.starts_with(['/', '\\']) || rel.contains(':') || rel.split(['/', '\\']).any(|part| part == "..") {
            return Err(Error::Invalid("asset name must be a relative path without parent components".into()));
        }
        if cat.is_presentation() {
            if let Some(pack) = &self.pack {
                let source = GameDir { root: pack.root.clone(), executable: None, pack: None };
                let path = source.path(rel);
                if pack.packonly || path.exists() { return Ok(path); }
            }
        }
        Ok(self.path(rel))
    }

    pub fn read_cat(&self, cat: AssetCategory, rel: &str) -> Result<Vec<u8>> {
        self.path_cat(cat, rel)?;
        if cat.is_presentation() {
            if let Some(pack) = &self.pack {
                let source = GameDir { root: pack.root.clone(), executable: None, pack: None };
                let path = source.path(rel);
                match std::fs::read(&path) {
                    Ok(bytes) => return Ok(bytes),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound && !pack.packonly => {},
                    Err(e) => return Err(Error::Io(format!("{}: {e}", path.display()))),
                }
            }
        }
        self.read(rel)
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
    let mut matches = find_game_executables(root).into_iter();
    let first = matches.next()?;
    matches.next().is_none().then_some(first)
}

fn find_game_executables(root: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("exe")))
        .filter(|path| is_game_executable(path))
        .collect()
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

    fn temp_game_dir(label: &str) -> (PathBuf, GameDir) {
        let root = std::env::temp_dir().join(format!("opengoc-case-path-{}-{label}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let game = GameDir::new(&root);
        (root, game)
    }

    #[test]
    fn category_reads_pack_before_install_and_respects_boundaries() {
        let (root, game) = temp_game_dir("asset-pack");
        let pack = root.join("pack");
        std::fs::create_dir_all(&pack).unwrap();
        std::fs::write(root.join("art.dat"), b"install").unwrap();
        std::fs::write(pack.join("ART.DAT"), b"pack").unwrap();
        std::fs::write(root.join("fallback.dat"), b"fallback").unwrap();
        assert_eq!(game.read_cat(AssetCategory::UiArt, "art.dat").unwrap(), game.read("art.dat").unwrap());
        let mixed = game.clone().with_pack(&pack, false);
        assert_eq!(mixed.read_cat(AssetCategory::UiArt, "art.dat").unwrap(), b"pack");
        assert_eq!(mixed.read_cat(AssetCategory::UiArt, "fallback.dat").unwrap(), b"fallback");
        assert_eq!(mixed.read_cat(AssetCategory::Tables, "art.dat").unwrap(), b"install");
        let strict = game.with_pack(&pack, true);
        assert!(strict.read_cat(AssetCategory::UiArt, "fallback.dat").is_err());
        assert_eq!(strict.read_cat(AssetCategory::Text, "fallback.dat").unwrap(), b"fallback");
        for rel in ["../art.dat", "a/../art.dat", "a\\..\\art.dat", "/art.dat", "\\art.dat", "C:art.dat"] {
            assert!(strict.read_cat(AssetCategory::UiArt, rel).is_err(), "{rel}");
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn actor_description_prefers_json_and_accepts_legacy_filename() {
        let (root, game) = temp_game_dir("actor-description-name");
        let pack = root.join("pack");
        std::fs::create_dir_all(&pack).unwrap();
        let legacy = r#"{"looks":[],"look_groups":[],"anims":[],"layer_bases":[],"vehicles":{"types":[]},"scripts":[]}"#;
        std::fs::write(pack.join("actors.toml"), legacy).unwrap();
        let packed = game.clone().with_pack(&pack, true);
        assert!(packed.pack_actor_description().unwrap().unwrap().looks.is_empty());
        std::fs::write(pack.join("actors.json"), r#"{"generated":"procedural-v1"}"#).unwrap();
        assert_eq!(packed.pack_actor_description().unwrap().unwrap().looks.len(), 65_536);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn game_dir_resolves_case_insensitively_and_deterministically() {
        let (root, game) = temp_game_dir("resolve");
        std::fs::write(root.join("UPPER.BMP"), b"bitmap").unwrap();
        std::fs::create_dir_all(root.join("Graphics/Interface")).unwrap();
        std::fs::write(root.join("Graphics/Interface/Menu.dat"), b"nested").unwrap();
        std::fs::write(root.join("same.txt"), b"exact").unwrap();
        #[cfg(unix)]
        {
            std::fs::write(root.join("Alpha.TXT"), b"alpha").unwrap();
            std::fs::write(root.join("alpha.txt"), b"lower").unwrap();
        }

        assert_eq!(game.read("Upper.bmp").unwrap(), b"bitmap");
        assert_eq!(game.read("graphics/interface/menu.dat").unwrap(), b"nested");
        assert!(game.exists("gRaPhIcS/INTERFACE"));
        assert_eq!(game.path("same.txt"), root.join("same.txt"), "exact spelling wins");
        #[cfg(unix)]
        assert_eq!(game.read("ALPHA.txt").unwrap(), b"alpha", "sorted tie-break is stable");
        let err = game.read("Missing.dat").unwrap_err().to_string();
        assert!(err.contains("Missing.dat"), "{err}");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn folder_without_matching_executable_is_rejected_with_next_steps() {
        let root = std::env::temp_dir().join(format!("opengoc-empty-game-dir-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let err = GameDir::locate(&["--game-dir".into(), root.to_string_lossy().into_owned()]).unwrap_err().to_string();
        assert!(err.contains("Choose the correct game-install folder"), "{err}");
        assert!(err.contains("select the game's executable"), "{err}");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn multiple_matching_executables_explain_how_to_select_one() {
        let root = std::env::temp_dir().join(format!("opengoc-multiple-game-exes-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        for name in ["first.exe", "second.exe"] {
            let mut bytes = vec![0; 1_000_000];
            bytes[..2].copy_from_slice(b"MZ");
            bytes[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
            bytes[0x80..0x84].copy_from_slice(b"PE\0\0");
            bytes[0x84..0x86].copy_from_slice(&0x14cu16.to_le_bytes());
            bytes[0x98..0x9a].copy_from_slice(&0x10bu16.to_le_bytes());
            std::fs::write(root.join(name), bytes).unwrap();
        }
        let err = GameDir::locate(&["--game-dir".into(), root.to_string_lossy().into_owned()]).unwrap_err().to_string();
        assert!(err.contains("multiple possible 32-bit game executables"), "{err}");
        assert!(err.contains("Browse..."), "{err}");
        assert!(err.contains("--game-exe"), "{err}");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn selected_executable_rejection_explains_how_to_fix_it() {
        let root = std::env::temp_dir().join(format!("opengoc-wrong-game-exe-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let exe = root.join("not-the-game.exe");
        std::fs::write(&exe, b"not a PE executable").unwrap();
        let err = GameDir::from_executable(exe).unwrap_err().to_string();
        assert!(err.contains("could not use"), "{err}");
        assert!(err.contains("Browse..."), "{err}");
        assert!(err.contains("--game-exe"), "{err}");
        let _ = std::fs::remove_dir_all(root);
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
