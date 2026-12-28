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
pub mod streets;
pub mod tables;
pub mod tyl;
pub mod street_masks;
pub mod vehscript;
// people / vehicle sprites and portrait tables (+ their shared reader)
mod cur;
pub mod heads;
pub mod independent;
pub mod people;
pub mod read_trace;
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
    /// Independent mode (docs/status/stage5-step2.md): implies `packonly`; every family the pack can supply is
    /// required from it, and anything else still read from the install must be named in `allow`.
    independent: bool,
    allow: Vec<String>,
}

/// The player's selected install folder and the exact executable chosen for its data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameDir {
    pub root: PathBuf,
    executable: Option<PathBuf>,
    pack: Option<AssetPack>,
}


/// How the player selects the executable: the launcher's Browse... button exists only on Windows.
fn select_exe_hint() -> &'static str {
    if cfg!(windows) {
        "In the launcher, use Browse... to select the original game's executable, or pass --game-exe <path-to-executable>."
    } else {
        "Start ./opengoc.sh (or ./opengoc) with --game-exe <path-to-executable>."
    }
}

fn missing_game_exe_message(path: Option<&Path>) -> String {
    match path {
        Some(path) => format!(
            "OpenGOC could not find a matching 32-bit game executable in \"{}\". Choose the correct game-install folder, or select the game's executable. {}",
            path.display(),
            select_exe_hint()
        ),
        None => "Choose the game's executable with --game-exe, set OPENGOC_GAME_EXE, or add game_exe = \"...\" to opengoc.toml. You can instead choose its folder with --game-dir, OPENGOC_GAME_DIR, or game_dir.".into(),
    }
}

impl GameDir {
    pub fn new(root: impl Into<PathBuf>) -> GameDir {
        Self::from_root(root.into())
    }

    /// For a standalone pack, the optional data directory is not evidence
    /// of an installation. Do not enumerate it or probe an executable.
    pub fn without_executable(root: impl Into<PathBuf>) -> GameDir {
        GameDir { root: root.into(), executable: None, pack: None }
    }

    pub fn from_root(root: PathBuf) -> GameDir {
        let selected = std::env::var_os("OPENGOC_GAME_EXE").map(PathBuf::from).filter(|p| p.parent() == Some(root.as_path()));
        let executable = selected.or_else(|| find_game_executable(&root));
        GameDir { root, executable, pack: None }
    }

    pub fn from_executable(executable: PathBuf) -> Result<GameDir> {
        if !is_game_executable(&executable) {
            return Err(Error::Io(format!(
                "OpenGOC could not use \"{}\" as the game's 32-bit executable. {}",
                executable.display(),
                select_exe_hint()
            )));
        }
        let root = executable.parent().unwrap_or_else(|| Path::new(".")).to_path_buf();
        Ok(GameDir { root, executable: Some(executable), pack: None })
    }

    /// Finds an explicitly selected executable, then a selected folder. No default install location is searched.
    /// A folder is accepted when [`choose_game_executable`] settles on one matching 32-bit PE executable.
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
        match choose_game_executable(find_game_executables(&root)) {
            Ok(executable) => Ok(GameDir { root, executable: Some(executable), pack: None }),
            Err(left) if left.is_empty() => Err(Error::Io(missing_game_exe_message(Some(&root)))),
            Err(left) => Err(Error::Io(multiple_game_exes_message(&root, &left))),
        }
    }

    /// `rel` uses `/` or `\\`; missing components are matched without ASCII case on case-sensitive filesystems.
    /// A caller that takes this path and reads it itself is recorded by [`read_trace`] (kind `path`).
    pub fn path(&self, rel: &str) -> PathBuf {
        let path = self.resolve(rel);
        read_trace::record(&self.root, &path, "path");
        path
    }

    /// [`GameDir::path`] without the trace entry (used by the reads that record themselves, and for pack folders).
    fn resolve(&self, rel: &str) -> PathBuf {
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
        self.pack = Some(AssetPack { root: root.into(), packonly, independent: false, allow: Vec::new() });
        self
    }

    /// Explicit independent mode for the selected pack (no effect without one): presentation reads are pack-only,
    /// every input family the pack can supply is required from it (no install fallback), and each input still read
    /// from the install must be named in `allow` (ids of [`independent::INPUTS`], or `*` for all). A start that
    /// breaks this fails naming the inputs ([`GameDir::check_independent`]). `allow` is the owner's explicit
    /// acknowledgement of a mixed start; it is not independence.
    pub fn with_independent(mut self, allow: Vec<String>) -> Self {
        if let Some(pack) = &mut self.pack {
            pack.packonly = true;
            pack.independent = true;
            pack.allow = allow;
        }
        self
    }

    pub fn is_independent(&self) -> bool {
        self.pack.as_ref().is_some_and(|p| p.independent)
    }

    /// The inputs the independent-mode allow list accepts from the install (empty outside independent mode).
    pub fn independent_allow(&self) -> &[String] {
        self.pack.as_ref().map_or(&[], |p| &p.allow)
    }

    /// Whether the selected pack has `rel` (case-insensitive path under the pack root).
    pub fn pack_has(&self, rel: &str) -> bool {
        let Some(pack) = &self.pack else { return false };
        let source = GameDir { root: pack.root.clone(), executable: None, pack: None };
        source.resolve(rel).is_file()
    }

    /// Independent mode's start check; `Ok` outside independent mode. See [`independent::check`].
    pub fn check_independent(&self) -> Result<()> {
        independent::check(self)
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
        self.actor_description(false)
    }

    /// The generated turntables describe *drawing*, not the simulation's animation durations,
    /// vehicle parts or turns. Use the install for those in mixed mode, or on explicit opt-in
    /// with strict pictures. Independent mode and authored actor descriptions are unaffected.
    pub fn simulation_actor_description(&self) -> Result<Option<actor_desc::ActorDescription>> {
        self.actor_description(true)
    }

    fn actor_description(&self, simulation: bool) -> Result<Option<actor_desc::ActorDescription>> {
        let Some(pack) = &self.pack else { return Ok(None) };
        let source = GameDir { root: pack.root.clone(), executable: None, pack: None };
        let json_path = source.resolve("actors.json");
        let path = if json_path.exists() { json_path } else { source.resolve("actors.toml") };
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                if simulation && !pack.independent {
                    let header: serde_json::Value = serde_json::from_str(&text)
                        .map_err(|e| Error::Invalid(format!("actor description: {e}")))?;
                    if actor_desc::ActorDescription::is_generated(&header) && (!pack.packonly || header["simulation"] == "install") {
                        return Ok(None);
                    }
                }
                actor_desc::ActorDescription::parse(&text).map(Some)
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(Error::Io(format!("{}: {e}", path.display()))),
        }
    }

    /// A table family the selected pack supplies: the bytes of `tables/<id>.txt` in the pack root (`id` is a
    /// loader family name such as `HIT_TABLE`: ASCII capitals, digits and `_`). `Ok(None)` when no pack is selected
    /// or the pack has no such file; any other read problem (a directory, no permission) is an error, never a quiet
    /// install fallback. The pack route is not exact: the caller validates the content and must not fall back to
    /// the install once this returns `Some`.
    pub fn pack_table(&self, id: &str) -> Result<Option<Vec<u8>>> {
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_') {
            return Err(Error::Invalid(format!("table family id {id:?} must be capitals, digits and underscores")));
        }
        let Some(pack) = &self.pack else { return Ok(None) };
        let source = GameDir { root: pack.root.clone(), executable: None, pack: None };
        let path = source.resolve(&format!("tables/{id}.txt"));
        match std::fs::read(&path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(Error::Io(format!("{}: {e}", path.display()))),
        }
    }

    fn check_rel(rel: &str) -> Result<()> {
        if rel.starts_with(['/', '\\']) || rel.contains(':') || rel.split(['/', '\\']).any(|part| part == "..") {
            return Err(Error::Invalid("asset name must be a relative path without parent components".into()));
        }
        Ok(())
    }

    /// Optional resources such as help indexes: independent games may
    /// omit them, but never borrow them from a nearby installation.
    pub fn optional_resource(&self, rel: &str) -> Option<Vec<u8>> {
        if self.is_independent() {
            self.pack_file(rel).ok().flatten()
        } else {
            self.read(rel).ok()
        }
    }

    /// Any other file the selected pack supplies, by path under its root (for example `world/names.json`): the
    /// bytes, `Ok(None)` when no pack is selected or the pack lacks the file, an error for an unsafe path or any
    /// other read problem (never a quiet install fallback). The caller validates the content.
    pub fn pack_file(&self, rel: &str) -> Result<Option<Vec<u8>>> {
        Self::check_rel(rel)?;
        let Some(pack) = &self.pack else { return Ok(None) };
        let source = GameDir { root: pack.root.clone(), executable: None, pack: None };
        let path = source.resolve(rel);
        match std::fs::read(&path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(Error::Io(format!("{}: {e}", path.display()))),
        }
    }

    pub fn path_cat(&self, cat: AssetCategory, rel: &str) -> Result<PathBuf> {
        Self::check_rel(rel)?;
        if cat.is_presentation() {
            if let Some(pack) = &self.pack {
                let source = GameDir { root: pack.root.clone(), executable: None, pack: None };
                let path = source.resolve(rel);
                if pack.packonly || path.exists() {
                    if pack.packonly && !path.exists() {
                        read_trace::record_pack_miss(rel);
                    }
                    return Ok(path);
                }
            }
        }
        Ok(self.path(rel))
    }

    pub fn read_cat(&self, cat: AssetCategory, rel: &str) -> Result<Vec<u8>> {
        Self::check_rel(rel)?;
        if cat.is_presentation() {
            if let Some(pack) = &self.pack {
                let source = GameDir { root: pack.root.clone(), executable: None, pack: None };
                let path = source.resolve(rel);
                match std::fs::read(&path) {
                    Ok(bytes) => return Ok(bytes),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound && !pack.packonly => {},
                    Err(e) => {
                        if e.kind() == std::io::ErrorKind::NotFound {
                            read_trace::record_pack_miss(rel);
                        }
                        return Err(Error::Io(format!("{}: {e}", path.display())));
                    }
                }
            }
        }
        self.read(rel)
    }

    pub fn read(&self, rel: &str) -> Result<Vec<u8>> {
        let p = self.resolve(rel);
        read_trace::record(&self.root, &p, "read");
        std::fs::read(&p).map_err(|e| Error::Io(format!("{}: {e}", p.display())))
    }

    pub fn read_executable(&self) -> Result<Vec<u8>> {
        let p = self.executable.as_ref().ok_or_else(|| Error::Io(missing_game_exe_message(Some(&self.root))))?;
        read_trace::record(&self.root, p, "read");
        std::fs::read(p).map_err(|e| Error::Io(format!("{}: {e}", p.display())))
    }

    pub fn has_executable(&self) -> bool {
        self.executable.as_ref().is_some_and(|p| p.is_file())
    }

    pub fn executable(&self) -> Option<&Path> {
        self.executable.as_deref()
    }

    pub fn exists(&self, rel: &str) -> bool {
        let p = self.resolve(rel);
        read_trace::record(&self.root, &p, "exists");
        p.exists()
    }

    /// The install folder. A caller that builds paths from it is recorded by [`read_trace`] as `.` (kind `root`).
    pub fn root(&self) -> &Path {
        read_trace::record(&self.root, &self.root, "root");
        &self.root
    }
}

fn multiple_game_exes_message(root: &Path, left: &[PathBuf]) -> String {
    let names: Vec<String> = left.iter().map(|p| file_name_lossy(p)).collect();
    let mut text = format!(
        "OpenGOC found multiple possible 32-bit game executables in \"{}\": {}.",
        root.display(),
        names.join(", ")
    );
    if cfg!(windows) {
        text.push_str(" In the launcher, use Browse... to select the original game's executable itself, or pass --game-exe <path-to-executable>.");
    } else {
        text.push_str(" ./opengoc.sh cannot choose between them. Start it once with the game's executable; it is remembered for later runs:");
        for path in left {
            text.push_str(&format!("\n  ./opengoc.sh --game-exe \"{}\"", path.display()));
        }
    }
    text
}

fn file_name_lossy(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Picks the game among the matching 32-bit executables of one folder. A single match is used as before. With
/// several, only those the port can read its executable data from are kept ([`tables::exe::exe_texts_readable`],
/// the reader the game itself uses); the one left is used. Never by file name or size.
/// `Err` holds the candidates still left: the readable ones, or every match when none or several are readable
/// (empty when nothing matched).
fn choose_game_executable(mut matches: Vec<PathBuf>) -> std::result::Result<PathBuf, Vec<PathBuf>> {
    matches.sort();
    if matches.len() > 1 {
        let readable: Vec<PathBuf> = matches
            .iter()
            .filter(|path| std::fs::read(path).is_ok_and(|bytes| tables::exe::exe_texts_readable(&bytes)))
            .cloned()
            .collect();
        if !readable.is_empty() {
            matches = readable;
        }
    }
    match <[PathBuf; 1]>::try_from(matches) {
        Ok([only]) => Ok(only),
        Err(left) => Err(left),
    }
}

fn find_game_executable(root: &Path) -> Option<PathBuf> {
    choose_game_executable(find_game_executables(root)).ok()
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
            // Default macOS volumes ignore case. Only create a tie when both
            // names can coexist; otherwise this would overwrite the first file.
            if !root.join("alpha.txt").exists() {
                std::fs::write(root.join("alpha.txt"), b"lower").unwrap();
            }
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

    /// A fabricated 32-bit PE header padded to the smallest size the finder accepts (no game bytes).
    fn write_fake_pe32(path: &Path) {
        std::fs::write(path, tables::exe::fake_pe32_header(1_000_000)).unwrap();
    }

    fn locate_folder(root: &Path) -> Result<GameDir> {
        GameDir::locate(&["--game-dir".into(), root.to_string_lossy().into_owned()])
    }

    #[test]
    fn multiple_matching_executables_explain_how_to_select_one() {
        let root = std::env::temp_dir().join(format!("opengoc-multiple-game-exes-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        for name in ["first.exe", "second.exe"] {
            write_fake_pe32(&root.join(name));
        }
        let err = locate_folder(&root).unwrap_err().to_string();
        assert!(err.contains("multiple possible 32-bit game executables"), "{err}");
        assert!(err.contains("first.exe, second.exe."), "{err}");
        assert!(err.contains("--game-exe"), "{err}");
        if cfg!(windows) {
            assert!(err.contains("Browse..."), "{err}");
        } else {
            assert!(!err.contains("Browse..."), "{err}");
            assert!(err.contains("./opengoc.sh cannot choose"), "{err}");
            assert!(err.contains(&format!("./opengoc.sh --game-exe \"{}\"", root.join("second.exe").display())), "{err}");
        }
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_executable_the_port_can_read_is_picked_from_several() {
        let root = std::env::temp_dir().join(format!("opengoc-readable-exe-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        assert!(!tables::exe::exe_texts_readable(&tables::exe::fake_pe32_header(1_000_000)));
        std::fs::write(root.join("game_a.exe"), tables::exe::fake_readable_exe()).unwrap();
        for name in ["helper.exe", "launcher.exe"] {
            write_fake_pe32(&root.join(name));
        }
        assert_eq!(locate_folder(&root).unwrap().executable(), Some(root.join("game_a.exe").as_path()));
        assert_eq!(find_game_executable(&root), Some(root.join("game_a.exe")));

        // Two readable candidates: the port cannot choose, and only those two are listed.
        std::fs::write(root.join("game_b.exe"), tables::exe::fake_readable_exe()).unwrap();
        let err = locate_folder(&root).unwrap_err().to_string();
        assert!(err.contains("game_a.exe, game_b.exe."), "{err}");
        assert!(!err.contains("helper.exe"), "{err}");
        assert_eq!(find_game_executable(&root), None);
        let _ = std::fs::remove_dir_all(root);
    }

    /// A real install folder (`OPENGOC_GAME_DIR`, only read): wherever it holds several 32-bit executables, exactly
    /// one is readable and the folder alone selects it.
    #[test]
    fn install_folder_selects_its_one_readable_executable() {
        let Some(dir) = std::env::var_os("OPENGOC_GAME_DIR").map(PathBuf::from) else {
            eprintln!("skipped: OPENGOC_GAME_DIR not set");
            return;
        };
        let matches = find_game_executables(&dir);
        let readable: Vec<&PathBuf> =
            matches.iter().filter(|p| tables::exe::exe_texts_readable(&std::fs::read(p).unwrap())).collect();
        eprintln!("{} matching executables, {} readable", matches.len(), readable.len());
        assert_eq!(readable.len(), 1, "{matches:?}");
        assert_eq!(choose_game_executable(matches.clone()), Ok(readable[0].clone()));
    }

    #[test]
    fn selected_executable_rejection_explains_how_to_fix_it() {
        let root = std::env::temp_dir().join(format!("opengoc-wrong-game-exe-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let exe = root.join("not-the-game.exe");
        std::fs::write(&exe, b"not a PE executable").unwrap();
        let err = GameDir::from_executable(exe).unwrap_err().to_string();
        assert!(err.contains("could not use"), "{err}");
        assert_eq!(err.contains("Browse..."), cfg!(windows), "{err}");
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
