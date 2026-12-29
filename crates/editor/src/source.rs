// SPDX-License-Identifier: GPL-3.0-or-later
//! Where a city comes from, kept behind one small interface so the editor can switch to the editable city model
//! of the data layer (helper 59 a, `docs/map_editor.md`) later: the rest of the editor only sees [`City`].
//!
//! Phase 1 loads through the game's own readers: a save / scenario / tutorial file with `Session::load` (as
//! `game.exe --save`), a fresh city with the new-city generator (`Session::new_city`, as the New Game screen).

use crate::session::Session;
use crate::setup::{Leader, Setup};
use formats::GameDir;
use sim::world::World;
use std::path::{Path, PathBuf};

/// What to open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// A file: a path, or a name in `Saved Games`, `Scenarios`, `Tutorials`, `Multiplayer Scenarios`.
    File(String),
    /// A new city from the generator with this seed (default set-up: 3 opponents) and the chosen tram avenues /
    /// river course (docs/map_editor.md section 20; empty: the seed's own).
    NewCity(u32, sim::new_city::LayoutEdit),
}

impl Source {
    /// `new:<seed>` (or `new`) is a new city, anything else a file. A new city may choose its layout
    /// (docs/map_editor.md section 20): `new:<seed>:cols=C0,C1,C2,C3:rows=R0,R1,R2,R3:rail=C:station=R:river=S/RUN,
    /// BEND/RUN,BEND...`, each value a number or `-` (the seed's draw); the river values are the course draws (see
    /// `sim::new_city::LayoutEdit`); `rail=off` / `river=off`: a city without railway / river. Run 82 q: `size=huge`
    /// (or `size=WxH`) builds a Fan large city; its `cols` / `rows` have 6 values and `secondary=X/Y,X/Y,X/Y` chooses
    /// its secondary business centres.
    pub fn parse(s: &str) -> Source {
        match s.strip_prefix("new") {
            Some("") => Source::NewCity(1, Default::default()),
            Some(rest) => {
                let mut parts = rest.trim_start_matches([':', '=']).split(':');
                let seed = parts.next().unwrap_or("");
                let layout = parts.try_fold(sim::new_city::LayoutEdit::default(), |mut e, part| parse_layout(&mut e, part).map(|_| e));
                match (seed.parse(), layout) {
                    (Ok(seed), Some(e)) => Source::NewCity(seed, e),
                    _ => Source::File(s.to_string()),
                }
            }
            None => Source::File(s.to_string()),
        }
    }

    pub fn label(&self) -> String {
        match self {
            Source::File(f) => f.clone(),
            Source::NewCity(seed, e) if e.is_empty() => format!("New city (seed {seed}{})", size_label(e)),
            Source::NewCity(seed, e) => format!("New city (seed {seed}{}, edited layout)", size_label(e)),
        }
    }
}

/// A loaded city: the whole game session (the City Plan and the info panel reuse the game's code on it) and the
/// editable model of the data layer (`editor_core::City`, docs/map_editor.md §4), which the edits change; a generated
/// city's model is the game's save of it ([`open`]). `core` is `None` only for a city built without [`open`].
pub struct City {
    pub session: Session,
    pub label: String,
    pub core: Option<editor_core::City>,
    /// Problems `editor_core::City::validate` found (shown in the panel).
    pub issues: Vec<String>,
    /// Undo / redo of the file model (whole-model snapshots) and the revision last saved.
    pub hist: History,
    /// The default file name of Save As when the city came from no file (a generated city: `New city <seed>.01`).
    pub file_name: Option<String>,
}

/// Undo / redo stacks of whole `editor_core::City` snapshots, each with its revision number; [`City::dirty`] compares
/// the current revision with the one last saved (or opened), so undoing back to it clears the mark.
#[derive(Default)]
pub struct History {
    undo: Vec<(editor_core::City, u64)>,
    redo: Vec<(editor_core::City, u64)>,
    rev: u64,
    next: u64,
    saved: u64,
}

impl History {
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

impl City {
    pub fn world(&self) -> &World {
        &self.session.world
    }

    pub fn world_mut(&mut self) -> &mut World {
        &mut self.session.world
    }

    /// The file model as it was before the first edit still in the undo history (the city as opened, unless the
    /// history was cut), `None` before any edit.
    pub fn opened(&self) -> Option<&editor_core::City> {
        self.hist.undo.first().map(|(c, _)| c)
    }

    /// Changes since the file was opened or last saved.
    pub fn dirty(&self) -> bool {
        self.hist.rev != self.hist.saved
    }

    /// Applies one edit to the file model (`editor_core` validates it). On success the model before goes on the undo
    /// stack, the redo stack is cleared and the game session is rebuilt from the edited file; on failure nothing
    /// changes and the error is returned for the panel.
    pub fn apply(&mut self, g: &GameDir, edit: impl FnOnce(&mut editor_core::City) -> editor_core::Result<()>) -> Result<(), String> {
        let core = self.core.as_mut().ok_or("a generated city has no file model yet: open a saved game, scenario or tutorial to edit it")?;
        let before = core.clone();
        if let Err(e) = edit(core) {
            *core = before;
            return Err(e.to_string());
        }
        if let Err(e) = self.rebuild(g) {
            self.core = Some(before);
            return Err(e);
        }
        let h = &mut self.hist;
        h.undo.push((before, h.rev));
        h.redo.clear();
        h.next += 1;
        h.rev = h.next;
        Ok(())
    }

    /// Ctrl+Z: back to the model before the last edit. `Ok(false)`: nothing to undo.
    pub fn undo(&mut self, g: &GameDir) -> Result<bool, String> {
        let Some((model, rev)) = self.hist.undo.pop() else { return Ok(false) };
        let now = std::mem::replace(self.core.as_mut().expect("an edit history needs a file model"), model);
        self.hist.redo.push((now, self.hist.rev));
        self.hist.rev = rev;
        self.rebuild(g).map(|_| true)
    }

    /// Ctrl+Y: the edit undone last again. `Ok(false)`: nothing to redo.
    pub fn redo(&mut self, g: &GameDir) -> Result<bool, String> {
        let Some((model, rev)) = self.hist.redo.pop() else { return Ok(false) };
        let now = std::mem::replace(self.core.as_mut().expect("an edit history needs a file model"), model);
        self.hist.undo.push((now, self.hist.rev));
        self.hist.rev = rev;
        self.rebuild(g).map(|_| true)
    }

    /// Rebuilds the game session (the view's data) from the edited file model: `editor_core::City::to_bytes`, then
    /// the game's own loader `Session::load` (`formats::save::parse` + `World::from_save`, as `game.exe --save` of
    /// the edited file) on a temporary copy, then the validation shown in the panel.
    fn rebuild(&mut self, g: &GameDir) -> Result<(), String> {
        let core = self.core.as_ref().ok_or("no file model")?;
        let bytes = core.to_bytes().map_err(|e| format!("writing the edited city: {e}"))?;
        let tmp = std::env::temp_dir().join(format!("opengoc-editor-{}.tmp", std::process::id()));
        std::fs::write(&tmp, &bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
        let loaded = Session::load(g, &tmp.to_string_lossy());
        let _ = std::fs::remove_file(&tmp);
        let mut session = loaded.map_err(|e| format!("the edited city does not load: {e}"))?;
        session.source = self.session.source.clone();
        self.session = session;
        self.issues = core.validate().into_iter().map(|i| i.what).collect();
        Ok(())
    }

    /// Writes the edited city to `path` (Save As) after [`check_target`], creating the folder. The game install is
    /// never written to; a city that does not validate is not saved.
    pub fn save_as(&mut self, g: &GameDir, path: &Path) -> Result<PathBuf, String> {
        let core = self.core.as_ref().ok_or("a generated city has no file model yet: nothing to save")?;
        let path = check_target(g, path)?;
        if let Some(i) = core.validate().first() {
            return Err(format!("not saved: the city does not validate ({})", i.what));
        }
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        core.save(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        self.hist.saved = self.hist.rev;
        Ok(path)
    }

    /// "Export as scenario" (`crate::scenario::export`): the edited city as `<dir>\<entry.file>` in the scenario
    /// layout, `<dir>\Scenario.txt` (the game's list with the entry) and `<dir>\README.txt`; never into the install.
    pub fn export_scenario(&self, g: &GameDir, dir: &Path, e: &crate::scenario::Entry) -> Result<crate::scenario::Exported, String> {
        let core = self.core.as_ref().ok_or("no file model: nothing to export")?;
        if let Some(i) = core.validate().first() {
            return Err(format!("not exported: the city does not validate ({})", i.what));
        }
        let bytes = core.to_bytes().map_err(|e| format!("writing the city: {e}"))?;
        crate::scenario::export(g, &bytes, dir, e)
    }

    /// The default export folder: `Edited Cities\Scenarios` next to editor.exe.
    pub fn default_scenario_dir() -> PathBuf {
        let dir = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)).unwrap_or_default();
        dir.join("Edited Cities").join("Scenarios")
    }

    /// The default list entry: the file name (without extension, letters / digits / space / _ / - only) as title
    /// (upper case, as the shipped titles) and file name (`.dat`).
    pub fn default_entry(&self) -> crate::scenario::Entry {
        let name = self.file_name.clone().or_else(|| self.session.source.file_stem().map(|n| n.to_string_lossy().into_owned())).unwrap_or_else(|| "Edited city".into());
        let stem = name.split('.').next().unwrap_or("").to_string();
        let mut clean: String = stem.chars().map(|c| if c.is_ascii_alphanumeric() || " _-".contains(c) { c } else { ' ' }).collect::<String>().trim().chars().take(30).collect();
        if clean.is_empty() {
            clean = "Edited city".into();
        }
        crate::scenario::Entry {
            title: clean.to_uppercase(),
            description: format!("{}.~A city made with the map editor.", clean.to_uppercase()),
            file: format!("{clean}.dat"),
        }
    }

    /// The default Save As path: `Edited Cities\<file name>` next to editor.exe (the opened file's name and
    /// extension, so a saved game stays `<name>.0N`).
    pub fn default_save_path(&self) -> PathBuf {
        let dir = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)).unwrap_or_default();
        let name = match &self.file_name {
            Some(n) => n.into(),
            None => self.session.source.file_name().map(|n| n.to_owned()).unwrap_or_else(|| "Edited city.01".into()),
        };
        dir.join("Edited Cities").join(name)
    }
}

/// The absolute form of `p` with the part that exists resolved by the file system (links, junctions, `..`, case),
/// lower case on Windows, for comparing folders. A `..` in the part that does not exist yet is refused (no file
/// name); the file system resolves the ones in the part that exists, as the write would.
fn resolve(p: &Path) -> Result<PathBuf, String> {
    let abs = if p.is_absolute() { p.to_path_buf() } else { std::env::current_dir().map_err(|e| e.to_string())?.join(p) };
    let bad = || format!("{}: not a usable path", p.display());
    let mut base = abs.as_path();
    let mut rest = Vec::new();
    while !base.exists() {
        let name = base.file_name().ok_or_else(bad)?;
        rest.push(name.to_owned());
        base = base.parent().ok_or_else(bad)?;
    }
    // `file_name` is None for a trailing `..`, so `rest` holds plain names only; a `..` left in `base` exists
    let mut out = std::fs::canonicalize(base).map_err(|e| format!("{}: {e}", base.display()))?;
    for n in rest.iter().rev() {
        out.push(n);
    }
    let s = out.to_string_lossy().into_owned();
    let s = s.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(s);
    Ok(PathBuf::from(if cfg!(windows) { s.to_lowercase() } else { s }))
}

/// Refuses a Save As target inside the selected game install; the editor never writes there. Returns the path to write.
pub fn check_target(g: &GameDir, path: &Path) -> Result<PathBuf, String> {
    let text = path.to_string_lossy();
    if text.trim().is_empty() {
        return Err("no file name given".into());
    }
    if path.file_name().is_none() || text.ends_with(['/', '\\']) {
        return Err(format!("{}: give a file name, not a folder", path.display()));
    }
    let target = resolve(path)?;
    // A selected install may contain linked asset folders (e.g. Data is a junction
    // into the real install). Resolving only the root loses that containment.
    let mut roots = vec![g.root.clone()];
    if let Ok(entries) = std::fs::read_dir(&g.root) {
        roots.extend(entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()));
    }
    for root in roots {
        if !root.exists() {
            continue;
        }
        let root = resolve(&root)?;
        if target.starts_with(&root) {
            return Err(format!(
                "refused: {} is inside the game install ({}); the editor never writes there. Save elsewhere, then copy the file yourself.",
                path.display(),
                root.display()
            ));
        }
    }
    if target.is_dir() {
        return Err(format!("{}: is a folder", path.display()));
    }
    Ok(path.to_path_buf())
}

/// The file the game writes for a session: the organiser's Save (`organiser::pages::save_to`, `Game_save` 0x65D320
/// through `World::game_save_with`: `Week_fix_references` first, then the chunks in the order and with the container
/// flags of the file the session came from, packed). For a generated city that is the `Scene1.dat` template's order,
/// as the game's own Save / autosave of a new game writes it (`sim::new_game::to_saved_layout` already gave the
/// World the saved-game layout, so the file is a saved game `V1.0b2...`).
pub fn game_save_bytes(s: &mut Session) -> Result<Vec<u8>, String> {
    let save = s.world.game_save_with(s.raw.clone(), Some(&mut s.tick));
    // run 82 j: `save_file` (the original container, or the Fan V2 layout with its format record for a Fan large city)
    formats::save::write::save_file(&save, None).map_err(|e| format!("writing the generated city: {e}"))
}

/// `", Huge"` (or `", W x H blocks"`) for a Fan large city's label, else nothing.
fn size_label(e: &sim::new_city::LayoutEdit) -> String {
    match e.size {
        s if !s.is_large() => String::new(),
        s if s == sim::map_size::MapSize::HUGE => ", Huge".into(),
        s => format!(", {} x {} blocks", s.blocks_w, s.blocks_h),
    }
}

/// The city size of a `size=` value: `huge`, `original`, or `WxH` blocks (each 1..=255).
pub fn parse_size(v: &str) -> Option<sim::map_size::MapSize> {
    use sim::map_size::MapSize;
    if !cfg!(feature = "fan-edition") && v != "original" && v != "40x32" {
        return None;
    }
    match v {
        "huge" => Some(MapSize::HUGE),
        "original" => Some(MapSize::ORIGINAL),
        _ => {
            let (w, h) = v.split_once('x')?;
            let (w, h): (u32, u32) = (w.parse().ok()?, h.parse().ok()?);
            ((1..=255).contains(&w) && (1..=255).contains(&h)).then(|| MapSize::new(w, h))
        }
    }
}

/// One `key=values` part of a `new:` source (cols / rows: 4 values, river: `S/RUN,BEND/...` or `off` / `on`, rail: a
/// column or `off` / `on`, station: a block row; centre: `X,Y`, growth: `A/B/V`, parks: `X/Y,X/Y...`, run 76 e); `-`
/// keeps the draw.
fn parse_layout(e: &mut sim::new_city::LayoutEdit, part: &str) -> Option<()> {
    let (key, vals) = part.split_once('=')?;
    let num = |v: &str| -> Option<Option<i32>> { if v == "-" { Some(None) } else { v.parse().ok().map(Some) } };
    match key {
        "cols" | "rows" => {
            let v: Vec<Option<i32>> = vals.split(',').map(num).collect::<Option<_>>()?;
            // run 82 q: 6 values are a large city's avenues
            if cfg!(feature = "fan-edition") && v.len() == sim::new_city::large::AVENUES {
                let out = if key == "cols" { &mut e.large.cols } else { &mut e.large.rows };
                *out = v.try_into().ok()?;
            } else {
                let out = if key == "cols" { &mut e.tram_cols } else { &mut e.tram_rows };
                *out = v.try_into().ok()?;
            }
        }
        "size" => e.size = parse_size(vals)?,
        "secondary" if cfg!(feature = "fan-edition") => {
            let v: Vec<Option<(i32, i32)>> = vals
                .split(',')
                .map(|p| if p == "-" { Some(None) } else { p.split_once('/').and_then(|(x, y)| Some(Some((x.parse().ok()?, y.parse().ok()?)))) })
                .collect::<Option<_>>()?;
            if v.len() > sim::new_city::large::SECONDARY {
                return None;
            }
            for (k, s) in v.into_iter().enumerate() {
                e.large.secondary[k] = s;
            }
        }
        "river" if vals == "off" || vals == "on" => e.has_river = Some(vals == "on"),
        "rail" if vals == "off" || vals == "on" => e.has_rail = Some(vals == "on"),
        "rail" => e.rail_col = num(vals)?,
        "station" => e.station_row = num(vals)?,
        // run 76 e (real-map city): the centre block, the growth values A/B/V, the park blocks X/Y,X/Y...
        "centre" => {
            let (x, y) = vals.split_once(',')?;
            e.centre = Some((x.parse().ok()?, y.parse().ok()?));
        }
        "growth" => {
            let v: Vec<Option<i32>> = vals.split('/').map(num).collect::<Option<_>>()?;
            e.growth = v.try_into().ok()?;
        }
        "parks" => {
            e.parks = vals
                .split(',')
                .map(|p| p.split_once('/').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))))
                .collect::<Option<_>>()?;
        }
        "river" => {
            e.river = vals
                .split(['/', ','])
                .map(|v| num(v).and_then(|n| n.map_or(Some(None), |n| u8::try_from(n).ok().map(Some))))
                .collect::<Option<_>>()?;
        }
        _ => return None,
    }
    Some(())
}

/// Opens a city.
///
/// A generated city (`new:<seed>`, the New Game build) has no file: it is saved once as the game would save it right
/// after the new game ([`game_save_bytes`]), that file becomes the editable model, and the view is rebuilt from it
/// (the game's `Session::load`, as `game.exe --save` of the file Save As writes). From then on it edits and saves
/// like any saved game; Save As proposes `Edited Cities\New city <seed>.01`.
pub fn open(g: &GameDir, src: &Source) -> Result<City, String> {
    crate::names::init(g);
    let mut session = match src {
        Source::File(f) => Session::load(g, f)?,
        Source::NewCity(seed, e) => {
            let (s, report) = sim::new_city::with_layout_edit(e, || new_city(g, *seed, e));
            if !report.refused.is_empty() {
                return Err(format!("new city {seed}: refused {}", report.refused.join("; ")));
            }
            // the layout the city got (the river with the seed's own course draws), for the next `new:` edit
            eprintln!("new city {seed}: layout {}", report.spec());
            s?
        }
    };
    let (mut core, file_name) = match src {
        Source::File(_) => (editor_core::City::load(&session.source).map_err(|e| format!("{}: {e:?}", session.source.display()))?, None),
        Source::NewCity(seed, _) => {
            let bytes = game_save_bytes(&mut session)?;
            (editor_core::City::from_bytes(&bytes).map_err(|e| format!("the generated city's save: {e:?}"))?, Some(format!("New city {seed}.01")))
        }
    };
    // the building checks need locations.dat; the view works without it
    let _ = core.set_locations(&g.root);
    let issues = core.validate().into_iter().map(|i| i.what).collect();
    let mut city = City { session, label: src.label(), core: Some(core), issues, hist: History::default(), file_name };
    if matches!(src, Source::NewCity(..)) {
        city.rebuild(g)?;
    }
    Ok(city)
}

/// The new city of `seed` at the edit's size (run 82 q: `size=huge` a Fan large city; the original's size is
/// `Session::new_city` as before).
fn new_city(g: &GameDir, seed: u32, e: &sim::new_city::LayoutEdit) -> Result<Session, String> {
    if e.size.is_large() {
        Session::new_city_sized(g, &Setup::default(), &Leader::default(), seed, &[], e.size)
    } else {
        Session::new_city(g, &Setup::default(), &Leader::default(), seed)
    }
}

/// The layout panel's preview (`crate::layout_panel`): the generated city of `seed` with the layout `e` as the
/// generator builds it (no file model: view only), and what the generator did with the layout (the values the city
/// got, refused choices).
pub fn preview(g: &GameDir, seed: u32, e: &sim::new_city::LayoutEdit) -> (Result<City, String>, sim::new_city::LayoutReport) {
    crate::names::init(g);
    let (s, report) = sim::new_city::with_layout_edit(e, || new_city(g, seed, e));
    let src = Source::NewCity(seed, e.clone());
    let city = s.map(|session| City { session, label: src.label(), core: None, issues: Vec::new(), hist: History::default(), file_name: None });
    (city, report)
}

/// The files the start list offers: (folder, file name) of every file in the install's save folders.
pub fn list_files(g: &GameDir) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for dir in ["Saved Games", "Scenarios", "Tutorials", "Multiplayer Scenarios"] {
        let Ok(rd) = std::fs::read_dir(g.path(dir)) else { continue };
        let mut names: Vec<String> = rd.filter_map(|e| e.ok()).filter(|e| e.path().is_file()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        names.sort_by_key(|n| n.to_lowercase());
        out.extend(names.into_iter().map(|n| (dir.to_string(), n)));
    }
    out
}

/// The path of a listed file.
pub fn listed_path(g: &GameDir, dir: &str, name: &str) -> PathBuf {
    g.path(&format!("{dir}/{name}"))
}

