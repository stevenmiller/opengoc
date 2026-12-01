// SPDX-License-Identifier: GPL-3.0-or-later
//! The edits of phase 2 (docs/map_editor.md §3), one path for the window (keys N, W, L, B, M, O, F, Ctrl+Z / Ctrl+Y, Ctrl+S) and
//! the command line (`--rename`, `--swap`, `--lot`, `--build`, `--multi`, `--move-hq`, `--remove`, `--clear-block`, `--sell-lots`, `--open` / `--close`, `--sell` / `--unsell`, `--undo`, `--redo`, `--save-as`): each goes through
//! [`crate::source::City::apply`], which lets `editor_core` validate the edit, keeps the undo snapshot and rebuilds
//! the view's game session from the edited file.

use crate::source::City;
use editor_core::Axis;
use formats::GameDir;

/// One edit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edit {
    /// Rename street `index` of `axis` (chunk 13).
    Rename { axis: Axis, index: usize, name: String },
    /// Swap the looks of the one-tile buildings on two tiles.
    Swap { a: (u32, u32), b: (u32, u32) },
    /// Swap the looks of two whole multi-tile buildings (any tile of each).
    SwapMulti { a: (u32, u32), b: (u32, u32) },
    /// Clear an unowned one-tile business to a lot.
    Lot { at: (u32, u32) },
    /// Build an unowned one-tile business on a lot, copied from a one-tile building (the template).
    Build { lot: (u32, u32), template: (u32, u32) },
    /// Move gang `gang`'s HQ to another of its HQ buildings (`crate::hq`).
    MoveHq { gang: usize, to: (u32, u32) },
    /// Give gang `gang` the building at `at` as a new HQ (the HQ business built on its block centre) and move its HQ
    /// there (`crate::hq::new_hq_file`); `lieutenant`: run by a new HQ lieutenant as the start HQs (run 67 h).
    NewHq { gang: usize, at: (u32, u32), lieutenant: bool },
    /// The building at `at` to gang `to` (`None`: nobody): its owner alone, or (`run`) its controller and owner
    /// (`crate::owner`, run 66 a).
    Owner { at: (u32, u32), to: Option<usize>, run: bool },
    /// Make the block of `at` a park with the layout of the park block of `template` (`crate::blocks`).
    Park { at: (u32, u32), template: (u32, u32) },
    /// Split the lot group of `at` into park blocks with the tiles of the park block of `template` (`crate::blocks`,
    /// run 67 j).
    SplitLot { at: (u32, u32), template: (u32, u32) },
    /// Merge the blocks of the rectangle `a`..`b` into one lot group with the tiles of the lot group of `template`
    /// (in the file `from`, else this city) (`crate::blocks`, run 68 b).
    MergeLot { a: (u32, u32), b: (u32, u32), template: (u32, u32), from: LotFrom },
    /// Remove the building at `at` (any tile of it): its tiles become lots (`crate::remove`, run 67 a).
    Remove { at: (u32, u32) },
    /// Remove every building of the block of `at` (`crate::remove::clear_block_file`).
    ClearBlock { at: (u32, u32) },
    /// Sell the lots of the block of `at` that a gang runs, as the week end sells them (`crate::remove::sell_lots_file`).
    SellLots { at: (u32, u32) },
    /// Open (`true`) or close a gang's business.
    Open { at: (u32, u32), open: bool },
    /// Put a gang's building up for sale (`true`) or take it off.
    Sale { at: (u32, u32), sale: bool },
}

/// Where [`Edit::MergeLot`] finds its template lot group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LotFrom {
    /// This city as it is.
    This,
    /// Another file (`--lot-template <file>`).
    File(std::path::PathBuf),
    /// This city as opened (before the first edit in the undo history; key Shift+U after a split).
    Opened,
}

/// The street of a block edge that a tile belongs to, as the info panel shows it ("Streets: <row> / <column>"):
/// the horizontal street of the block row, the vertical street of the block column.
pub fn street_of(axis: Axis, tx: i32, ty: i32) -> usize {
    match axis {
        Axis::Horizontal => (ty / 5) as usize,
        Axis::Vertical => (tx / 5) as usize,
    }
}

pub fn axis_name(axis: Axis) -> &'static str {
    match axis {
        Axis::Horizontal => "east-west street (row)",
        Axis::Vertical => "north-south street (column)",
    }
}

impl Edit {
    /// Applies the edit; the text for the panel on success.
    pub fn run(&self, city: &mut City, g: &GameDir) -> Result<String, String> {
        match self {
            Edit::Rename { axis, index, name } => {
                // the shipped names are upper case; the editor types in upper case
                let name = name.to_uppercase();
                let old = city.core.as_ref().and_then(|c| c.street_name(*axis, *index)).unwrap_or_default();
                city.apply(g, |c| c.set_street_name(*axis, *index, &name))?;
                Ok(format!("renamed {old} to {name}"))
            }
            Edit::Swap { a, b } => {
                city.apply(g, |c| c.swap_building_looks(*a, *b))?;
                Ok(format!("swapped the looks of {},{} and {},{}", a.0, a.1, b.0, b.1))
            }
            Edit::SwapMulti { a, b } => {
                city.apply(g, |c| c.swap_multi_looks(*a, *b))?;
                Ok(format!("swapped the looks of the buildings at {},{} and {},{}", a.0, a.1, b.0, b.1))
            }
            Edit::Lot { at } => {
                city.apply(g, |c| c.clear_to_lot(*at))?;
                Ok(format!("cleared {},{} to a lot", at.0, at.1))
            }
            Edit::Build { lot, template } => {
                city.apply(g, |c| c.build_on_lot(*lot, *template))?;
                Ok(format!("built on the lot {},{} (copy of the building at {},{})", lot.0, lot.1, template.0, template.1))
            }
            Edit::MoveHq { gang, to } => {
                let core = city.core.as_ref().ok_or("no file model")?;
                let from = core.hqs().get(*gang).copied().flatten();
                let (bytes, changed) = crate::hq::move_hq_file(g, core, *gang, *to)?;
                city.apply(g, |c| c.replace_file(&bytes))?;
                let from = from.map(|(x, y)| format!(" from {x},{y}")).unwrap_or_default();
                Ok(format!("moved gang {gang}'s HQ{from} to {},{} (members' positions and homes moved with it; chunks {changed:?})", to.0, to.1))
            }
            Edit::NewHq { gang, at, lieutenant } => {
                let core = city.core.as_ref().ok_or("no file model")?;
                let from = core.hqs().get(*gang).copied().flatten();
                let (bytes, changed, site) = crate::hq::new_hq_file(g, core, *gang, *at, *lieutenant)?;
                city.apply(g, |c| c.replace_file(&bytes))?;
                let from = from.map(|(x, y)| format!(" (the old HQ {x},{y} stays the gang's)")).unwrap_or_default();
                let lt = if *lieutenant { ", run by a new HQ lieutenant" } else { "" };
                Ok(format!(
                    "gave gang {gang} the building at {},{} as a new HQ{lt}: HQ business on {},{}, the gang's HQ moved there{from}; chunks {changed:?}",
                    site.building.0, site.building.1, site.centre.0, site.centre.1
                ))
            }
            Edit::Owner { at, to, run } => {
                let core = city.core.as_ref().ok_or("no file model")?;
                let (bytes, changed, site) = crate::owner::change_owner_file(g, core, *at, *to, *run)?;
                city.apply(g, |c| c.replace_file(&bytes))?;
                let who = to.map_or("nobody".to_string(), |g| format!("gang {g}"));
                let what = if *run { "controller and owner" } else { "owner" };
                Ok(format!("the building at {},{}: {what} now {who}; chunks {changed:?}", site.at.0, site.at.1))
            }
            Edit::Park { at, template } => crate::blocks::make_park(city, g, *at, *template),
            Edit::SplitLot { at, template } => crate::blocks::split_lot(city, g, *at, *template),
            Edit::MergeLot { a, b, template, from } => crate::blocks::merge_lot(city, g, *a, *b, *template, from),
            Edit::Remove { at } => {
                let core = city.core.as_ref().ok_or("no file model")?;
                let (bytes, changed, site) = crate::remove::remove_file(g, core, *at)?;
                city.apply(g, |c| c.replace_file(&bytes))?;
                Ok(format!("removed the building at {},{} ({} tile(s) now lots); chunks {changed:?}", site.at.0, site.at.1, site.tiles.len()))
            }
            Edit::ClearBlock { at } => {
                let core = city.core.as_ref().ok_or("no file model")?;
                let (bytes, changed, gone) = crate::remove::clear_block_file(g, core, *at)?;
                city.apply(g, |c| c.replace_file(&bytes))?;
                Ok(format!("cleared block ({}, {}): removed {} building(s) at {gone:?}; chunks {changed:?}", at.0 / 5, at.1 / 5, gone.len()))
            }
            Edit::SellLots { at } => {
                let core = city.core.as_ref().ok_or("no file model")?;
                let (bytes, changed, sold) = crate::remove::sell_lots_file(g, core, *at)?;
                city.apply(g, |c| c.replace_file(&bytes))?;
                let total: i64 = sold.iter().map(|s| i64::from(s.1)).sum();
                let lots: Vec<(u32, u32)> = sold.iter().map(|s| s.0).collect();
                Ok(format!("block ({}, {}): sold {} gang lot(s) at {lots:?} for {total} in all; chunks {changed:?}", at.0 / 5, at.1 / 5, sold.len()))
            }
            Edit::Open { at, open } => {
                city.apply(g, |c| c.set_building_open(*at, *open))?;
                Ok(format!("{} the business at {},{}", if *open { "opened" } else { "closed" }, at.0, at.1))
            }
            Edit::Sale { at, sale } => {
                city.apply(g, |c| c.set_for_sale(*at, *sale))?;
                Ok(format!("{} the building at {},{}", if *sale { "put up for sale" } else { "took off sale" }, at.0, at.1))
            }
        }
    }

    /// `--open X,Y`, `--close X,Y`, `--sell X,Y`, `--unsell X,Y`.
    pub fn parse_state(opt: &str, s: &str) -> Result<Edit, String> {
        let at = parse_tile(s).ok_or_else(|| format!("{opt} {s:?}: expected X,Y"))?;
        Ok(match opt {
            "--open" => Edit::Open { at, open: true },
            "--close" => Edit::Open { at, open: false },
            "--sell" => Edit::Sale { at, sale: true },
            _ => Edit::Sale { at, sale: false },
        })
    }

    /// `--rename h:<index>:<name>` / `v:<index>:<name>`.
    pub fn parse_rename(s: &str) -> Result<Edit, String> {
        let mut it = s.splitn(3, ':');
        let (Some(a), Some(i), Some(name)) = (it.next(), it.next(), it.next()) else {
            return Err(format!("--rename {s:?}: expected h:<index>:<name> or v:<index>:<name>"));
        };
        let axis = match a {
            "h" | "H" => Axis::Horizontal,
            "v" | "V" => Axis::Vertical,
            _ => return Err(format!("--rename {s:?}: the axis is h (east-west) or v (north-south)")),
        };
        let index = i.trim().parse().map_err(|_| format!("--rename {s:?}: {i:?} is not a street number"))?;
        Ok(Edit::Rename { axis, index, name: name.to_string() })
    }

    /// `--swap X,Y:X2,Y2`.
    pub fn parse_swap(s: &str) -> Result<Edit, String> {
        let (a, b) = Self::two_tiles("--swap", s)?;
        Ok(Edit::Swap { a, b })
    }

    /// `--multi X,Y:X2,Y2`.
    pub fn parse_multi(s: &str) -> Result<Edit, String> {
        let (a, b) = Self::two_tiles("--multi", s)?;
        Ok(Edit::SwapMulti { a, b })
    }

    /// `--build X,Y:TX,TY` (the lot, then the template building).
    pub fn parse_build(s: &str) -> Result<Edit, String> {
        let (lot, template) = Self::two_tiles("--build", s)?;
        Ok(Edit::Build { lot, template })
    }

    /// `--move-hq G:X,Y` (gang 0..=3; Fan 0..=7 in a city of more gangs; the new HQ tile).
    pub fn parse_move_hq(s: &str) -> Result<Edit, String> {
        let bad = || format!("--move-hq {s:?}: expected G:X,Y (gang 0..=3, 0..=7 in a Fan city of more gangs; the new HQ tile)");
        let (gang, at) = s.split_once(':').ok_or_else(bad)?;
        let gang: usize = gang.trim().parse().map_err(|_| bad())?;
        let to = parse_tile(at).ok_or_else(bad)?;
        Ok(Edit::MoveHq { gang, to })
    }

    /// `--new-hq G:X,Y` (gang 0..=3; Fan 0..=7; any tile of the new HQ building); `G:X,Y:lt` = run by a new HQ lieutenant.
    pub fn parse_new_hq(s: &str) -> Result<Edit, String> {
        let bad = || format!("--new-hq {s:?}: expected G:X,Y or G:X,Y:lt (gang 0..=3, 0..=7 in a Fan city of more gangs; a tile of the new HQ building, lt = a new HQ lieutenant runs it)");
        let (gang, at) = s.split_once(':').ok_or_else(bad)?;
        let gang: usize = gang.trim().parse().map_err(|_| bad())?;
        let (at, lieutenant) = match at.split_once(':') {
            Some((at, opt)) if opt.trim().eq_ignore_ascii_case("lt") => (at, true),
            Some(_) => return Err(bad()),
            None => (at, false),
        };
        let at = parse_tile(at).ok_or_else(bad)?;
        Ok(Edit::NewHq { gang, at, lieutenant })
    }

    /// `--park X,Y:TX,TY` (a tile of the block, then a tile of the park block whose layout it takes).
    pub fn parse_park(s: &str) -> Result<Edit, String> {
        let (at, template) = Self::two_tiles("--park", s)?;
        Ok(Edit::Park { at, template })
    }

    /// `--split-lot X,Y:TX,TY` (a tile of the lot group, then a tile of the park block whose tiles it takes).
    pub fn parse_split_lot(s: &str) -> Result<Edit, String> {
        let (at, template) = Self::two_tiles("--split-lot", s)?;
        Ok(Edit::SplitLot { at, template })
    }

    /// `--merge-lot X,Y:X2,Y2:TX,TY` (two corner tiles of the blocks, then a tile of the template lot group; `from`:
    /// the file of `--lot-template`).
    pub fn parse_merge_lot(s: &str, from: Option<std::path::PathBuf>) -> Result<Edit, String> {
        let from = from.map_or(LotFrom::This, LotFrom::File);
        let bad = || format!("--merge-lot {s:?}: expected X,Y:X2,Y2:TX,TY (two corner tiles of the blocks, a tile of the template lot group)");
        let p: Vec<&str> = s.split(':').collect();
        let [a, b, t] = p[..] else { return Err(bad()) };
        Ok(Edit::MergeLot { a: parse_tile(a).ok_or_else(bad)?, b: parse_tile(b).ok_or_else(bad)?, template: parse_tile(t).ok_or_else(bad)?, from })
    }

    /// `--lot X,Y`.
    pub fn parse_lot(s: &str) -> Result<Edit, String> {
        let at = parse_tile(s).ok_or_else(|| format!("--lot {s:?}: expected X,Y"))?;
        Ok(Edit::Lot { at })
    }

    fn two_tiles(opt: &str, s: &str) -> Result<((u32, u32), (u32, u32)), String> {
        s.split_once(':').and_then(|(a, b)| Some((parse_tile(a)?, parse_tile(b)?))).ok_or_else(|| format!("{opt} {s:?}: expected X,Y:X2,Y2"))
    }
}

fn parse_tile(t: &str) -> Option<(u32, u32)> {
    let (x, y) = t.split_once(',')?;
    Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
}

/// How to play an edited city (the panel note after a save, and the command line's output).
pub fn play_note(path: &std::path::Path) -> String {
    format!(
        "To play it: copy {} into the Saved Games folder and load it on the Load Game page, or start game.exe --save \"{}\".",
        path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        path.display()
    )
}
