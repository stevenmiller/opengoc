// SPDX-License-Identifier: GPL-3.0-or-later
//! GU31. The player guide is the source, not a transcription of an install table.
//! The small help window has no scroll bar: show one row at the point of use.
use std::sync::OnceLock;

const GUIDE: &str = include_str!("../../../docs/player/order-skills.md");
const PACK_GUIDE: &str = "Help/order-skills.md";
const BASE: u16 = 0xe000;
const ORDERS: usize = 61;
const RATINGS: usize = 11;

#[derive(Clone, Copy, Debug)]
pub enum Topic {
    Order(u8),
    Rating(usize),
}

#[derive(Clone, Copy, Debug)]
struct Row<'a> {
    name: &'a str,
    check: &'a str,
    detail: &'a str,
}

/// The ratings of a hood card in its order, as the player guide names them.
pub fn ratings() -> &'static [&'static str; RATINGS] {
    static NAMES: OnceLock<[&str; RATINGS]> = OnceLock::new();
    NAMES.get_or_init(|| table(GUIDE).map_or([""; RATINGS], |t| std::array::from_fn(|k| t[ORDERS + k].name)))
}

// Four cells for orders (including ranges), three for rating rows in card order.
// Reject malformed or overlapping entries rather than shifting the following IDs.
fn table(guide: &str) -> Option<[Row<'_>; ORDERS + RATINGS]> {
    let mut rows = [None; ORDERS + RATINGS];
    for line in guide.lines().filter(|s| s.starts_with("| ")) {
        let mut cells = line
            .strip_prefix('|')?
            .strip_suffix('|')?
            .split('|')
            .map(str::trim);
        let id = cells.next()?;
        if matches!(id, "ID" | "Row") {
            continue;
        }
        let name = cells.next()?;
        let check = cells.next()?;
        let detail = cells.next();
        if cells.next().is_some() || name.is_empty() || check.is_empty() || detail == Some("") {
            return None;
        }
        let (first, last) = id.split_once('-').unwrap_or((id, id));
        let first = first.parse::<usize>().ok()?;
        let last = last.parse::<usize>().ok()?;
        let section = if detail.is_some() {
            &mut rows[..ORDERS]
        } else {
            &mut rows[ORDERS..]
        };
        if first > last || last >= section.len() {
            return None;
        }
        for slot in &mut section[first..=last] {
            if slot
                .replace(Row {
                    name,
                    check,
                    detail: detail.unwrap_or(""),
                })
                .is_some()
            {
                return None;
            }
        }
    }
    rows.iter()
        .all(Option::is_some)
        .then(|| rows.map(Option::unwrap))
}

impl Topic {
    /// Hit rectangles are virtual; tooltip anchors are actual frame pixels.
    pub fn zone(self, f: &crate::gfx::Frame, rect: (i32, i32, i32, i32)) {
        let (x, y, w, h) = rect;
        if w > 0 && h > 0 {
            if let Some((text, id)) = self.tip() {
                crate::org_rec::tip_push_guide(rect, f.map(x + w / 2, y + h + 5), text, id);
            }
        }
    }

    pub fn label(
        self,
        f: &crate::gfx::Frame,
        rec: crate::org_rec::Pair<crate::org_rec::TextRec>,
        ox: i32,
        oy: i32,
    ) {
        let (x, y) = rec.at(f, ox, oy);
        let (w, h) = if f.small {
            (
                crate::org_rec::virt_640(rec.r640.w),
                crate::org_rec::virt_640(rec.r640.h),
            )
        } else {
            (rec.r800.w, rec.r800.h)
        };
        self.zone(f, (x, y, w, h));
    }

    fn index(self) -> Option<usize> {
        match self {
            Self::Order(k) if usize::from(k) < ORDERS => Some(usize::from(k)),
            Self::Rating(i) if i < RATINGS => Some(ORDERS + i),
            _ => None,
        }
    }

    pub fn tip(self) -> Option<(String, u16)> {
        static ROWS: OnceLock<[Row<'static>; ORDERS + RATINGS]> = OnceLock::new();
        let i = self.index()?;
        let row = ROWS.get_or_init(|| table(GUIDE).expect("checked order guide"))[i];
        let prefix = match self {
            Self::Order(_)
                if !matches!(
                    row.check,
                    "No direct check"
                        | "Combat if challenged"
                        | "Unverified"
                        | "Internal"
                        | "Staff only"
                ) =>
            {
                "Uses: "
            }
            _ => "",
        };
        Some((
            format!("{} - {prefix}{}", row.name, row.check),
            BASE + i as u16,
        ))
    }
}

pub fn help(g: &formats::GameDir, id: i32) -> Option<String> {
    let index = usize::try_from(id.checked_sub(i32::from(BASE))?).ok()?;
    if index >= ORDERS + RATINGS {
        return None;
    }
    let packed;
    let guide = if g.is_independent() {
        packed = g.pack_file(PACK_GUIDE).ok().flatten()?;
        std::str::from_utf8(&packed).ok()?
    } else {
        GUIDE
    };
    let row = table(guide)?[index];
    Some(
        format!("{}: {}. {}", row.name, row.check, row.detail)
            .trim_end()
            .to_owned(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guide_has_all_orders_and_card_ratings() {
        let rows = table(GUIDE).unwrap();
        assert_eq!(rows[44].name, rows[60].name);
        // Order ID -> rating rows in the card's presentation order, not byte offsets.
        for (kind, ratings) in [
            (12, &[10][..]),
            (15, &[0]),
            (17, &[8, 0]),
            (18, &[8]),
            (19, &[8]),
            (21, &[2]),
            (25, &[7]),
            (28, &[6]),
            (41, &[0]),
        ] {
            let expected = ratings
                .iter()
                .map(|&i| rows[ORDERS + i].name)
                .collect::<Vec<_>>()
                .join(" + ");
            assert_eq!(rows[kind].check, expected);
        }
        assert_eq!(rows[ORDERS..].iter().map(|r| r.name).collect::<Vec<_>>().join("/"),
            "Intelligence/Organisation/Business/Firearms/Fists/Knives/Arson/Explosives/Intimidation/Driving/Stealth");
        assert!(Topic::Order(61).tip().is_none() && Topic::Rating(11).tip().is_none());
        assert!(table(&GUIDE.replace("| 12 |", "| 11 |")).is_none());
        assert!(table(&GUIDE.replace("44-60", "44-59")).is_none());
        for kind in 0..61 {
            let (text, id) = Topic::Order(kind).tip().unwrap();
            assert_eq!(id, BASE + u16::from(kind));
            assert!(!text.contains('%'));
        }
    }

    #[test]
    fn help_uses_selected_source_and_not_a_card_class() {
        let root = std::env::temp_dir().join(format!("opengoc-guide-{}", std::process::id()));
        std::fs::create_dir_all(root.join("Help")).unwrap();
        let g = formats::GameDir::without_executable(root.join("absent"));
        let (_, id) = Topic::Order(21).tip().unwrap();
        assert!(crate::help_win::text(&g, id.into()).contains("last profit"));
        let g = g.with_pack(&root, true).with_independent(vec![]);
        let path = root.join(PACK_GUIDE);
        std::fs::write(&path, GUIDE.replace("last profit", "previous income")).unwrap();
        assert!(crate::help_win::text(&g, id.into()).contains("previous income"));
        std::fs::remove_file(path).unwrap();
        assert!(help(&g, id.into()).is_none());
        std::fs::remove_dir(root.join("Help")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
