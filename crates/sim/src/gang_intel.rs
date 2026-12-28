// SPDX-License-Identifier: GPL-3.0-or-later
//! A computer gang's intel records on its rivals (gang `+0x5A4 + 0x94 g`, g = 0..3) and their writer
//! `GangIntel_update` 0x6DEED0 (docs/systems/gang_intel.md). The records are **not saved** (`Gang_load` 0x6CCD60
//! reads nothing of `+0x5A4..+0x7F4`); `Gang_ai_turn` 0x6D6070 rebuilds every record but its own before the
//! planning, so they are rebuilt here at the start of the goal-tree turn (`crate::gang_ai_turn::tree_turn`).
//! Checked against the emulated original (tools/intelcase.py, test `intel_update_golden`).

use crate::plans::{gbit, grid, gset};
use crate::world::{ObjData, ObjId, Ref, World};
use formats::save::objects::BitGrid;

/// One record (0x94 bytes). Positions are the tile bytes `+0x04/+0x05` of the listed tiles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntelRecord {
    /// `+0x04` blocks with a building of g that we know of, widened by one block all round (40 × 32).
    pub grid: BitGrid,
    /// `+0x14` g's illegal businesses (kind 2 tiles controlled by g).
    pub illegal: Vec<(u16, u16)>,
    /// `+0x34` g's legal businesses (kind 3 / 9 anchors controlled by g).
    pub legal: Vec<(u16, u16)>,
    /// `+0x74` kind 3 / 9 anchors owned by g (`+0x30`) but not controlled by g.
    pub owned: Vec<(u16, u16)>,
    /// `+0x54` g's people marked for us, in `Gang_list_people` 0x6D93B0 order (accountant, lawyer, the gang's hoods
    /// `+0x13C` / `+0x15C` and gangsters `+0x1BC`, then per lieutenant of `+0xFC` / `+0x11C` the lieutenant and his
    /// lists), minus those whose `HoodBase_marked_for_gang` 0x461600 bit (`+0x84` bit 8 + our index) is clear.
    /// **Nothing in the shipped exe reads this list**: the only code that computes a record's address
    /// (`gang + 0x5A4 + 0x94 g`) is `Gang_ctor` 0x6CAB20, `Gang_week_update` 0x6CFB30 (the writer 0x6DF4C0),
    /// `Gang_ai_turn` 0x6D6070 (the writer 0x6DEED0) and Attack Enemy 0x73A3D0, which reads `+0x00` only (those are
    /// the exe's only `0x5A4` sites, `FieldUses`). Attack People 28 0x73B3A0, the one handler that scores enemy
    /// people, calls 0x6D93B0 into a local list of its own instead of reading the record, and no code creates node
    /// 28. Kept for completeness of the verified writer.
    pub people: Vec<ObjId>,
}

impl Default for IntelRecord {
    /// An empty record. The record ctor 0x6DEC60 (via 0x404F5C, `Gang_ctor`'s vector ctor of `+0x5A4`) makes the grid
    /// `BitGrid_ctor`(`Map_width_blocks`, `Map_height_blocks`) = 40 × 32 on the 200 × 160 city (run 48 C).
    fn default() -> Self {
        IntelRecord {
            grid: crate::map_size::MapSize::FIXED.block_grid(),
            illegal: vec![],
            legal: vec![],
            owned: vec![],
            people: vec![],
        }
    }
}

impl IntelRecord {
    /// `BitGrid_count` of the grid.
    pub fn blocks(&self) -> i32 {
        crate::plans::gcount(&self.grid)
    }
}

/// The tile virtuals `GangIntel_update` reads (a linked part of a kind-3/9 building answers as its anchor).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IntelTile {
    /// Virtual `+0x20` (a signed byte: 1..10 = buildings).
    pub kind: u8,
    /// Virtual `+0x90(our index)` `Tile_gang_knows` 0x5256A0.
    pub known: bool,
    /// Virtual `+0x58(g)` `Tile_controlled_by_gang` 0x61FBE0.
    pub controlled: bool,
    /// Virtual `+0x60(g)` `Tile_owned_by_gang` 0x61FCA0 (owner `+0x30` is gang object g, byte `+0xF8`).
    pub owned: bool,
    /// Virtual `+0x11C` non-zero (a linked part; only kinds 3 / 9 are asked).
    pub linked: bool,
}

pub trait IntelMap {
    /// `Map_width_blocks` / `Map_height_blocks`.
    fn blocks(&self) -> (i32, i32);
    /// The tile at map position (x, y) as seen by gang `me` about gang `g`.
    fn tile(&self, x: i32, y: i32, me: u8, g: u8) -> IntelTile;
}

/// `GangIntel_update` 0x6DEED0 (thiscall record; our index, g): the lists `+0x34`, `+0x14`, `+0x74`, `+0x54` and
/// the grid `+0x04` cleared; blocks row by row (y outer, x inner), in each the inner tiles x offset 1..3 (outer),
/// y offset 1..3 (inner): kind 1..10, known to us, then
/// - controlled by g: block bit set; kind 2 → `+0x14`; kind 3 / 9 that is no linked part → `+0x34`;
/// - else owned by g: block bit set; kind 3 / 9 that is no linked part → `+0x74`.
///
/// Appends skip a tile already listed (0x434C60 / 0x434F60). Then every set block sets its 3 × 3 neighbours
/// (clipped; from a copy, so it widens by one block only). The people list `+0x54` needs the World's child lists
/// and is added by [`intel_update_world`] through [`people_of`]. No draws. Verified (EmuCases, tools/intelcase.py:
/// 8 cases).
pub fn intel_update(m: &dyn IntelMap, me: u8, g: u8, size: (u32, u32)) -> IntelRecord {
    let mut r = IntelRecord { grid: grid(size.0, size.1), ..Default::default() };
    let (w, h) = m.blocks();
    // run 82 t: the "already listed" test of the appends never holds here (each tile is visited once and goes to
    // one list at most), so it is not made (it was quadratic in the list length on a Huge city)
    let push = |l: &mut Vec<(u16, u16)>, x: i32, y: i32| {
        debug_assert!(!l.contains(&(x as u16, y as u16)));
        l.push((x as u16, y as u16));
    };
    for by in 0..h {
        for bx in 0..w {
            for a in 1..4 {
                for b in 1..4 {
                    let (x, y) = (bx * 5 + a, by * 5 + b);
                    let t = m.tile(x, y, me, g);
                    if !(1..11).contains(&(t.kind as i8)) || !t.known {
                        continue;
                    }
                    let anchor = (t.kind == 3 || t.kind == 9) && !t.linked;
                    if t.controlled {
                        gset(&mut r.grid, bx, by);
                        if t.kind == 2 {
                            push(&mut r.illegal, x, y);
                        } else if anchor {
                            push(&mut r.legal, x, y);
                        }
                    } else if t.owned {
                        gset(&mut r.grid, bx, by);
                        if anchor {
                            push(&mut r.owned, x, y);
                        }
                    }
                }
            }
        }
    }
    let local = r.grid.clone();
    for x in 0..w {
        for y in 0..h {
            if gbit(&local, x, y) {
                for dx in -1..=1 {
                    for dy in -1..=1 {
                        gset(&mut r.grid, x + dx, y + dy);
                    }
                }
            }
        }
    }
    r
}

/// The World as an [`IntelMap`]. A linked part (kind 3 / 9 with `a != -1`) answers as the tile at in-block offset
/// (`a`, `b`), its anchor (as `crate::gang_ai_handlers6::WorldScan`): the part's controller / owner slots `+0xA8`
/// 0x6B7880 / `+0xB0` 0x6B78B0 call the anchor `+0x6C`'s (run 49 a). A kind-6 / 7 / 8 part forwards only `+0xA8`
/// to its anchor (0x52D030 / 0x55ED70 / 0x6FDAD0); its owner `+0xB0` 0x526560 and the "known" bits `+0x90` 0x5256A0
/// are its own. An owner `+0x30` that is not a gang object is
/// taken as nobody's (the original compares its byte `+0xF8`); not reachable (run 49 c2): `Tile_set_owner`
/// 0x526570 itself treats the owner as a gang (grid `+0x54C`, list `+0x21C`, presence `+0x6A + g`) and every caller
/// passes a gang (the acting gangster's `+0x74`, the new-city / succession gang) or 0.
pub struct WorldIntel<'a> {
    w: &'a World,
    links: std::sync::Arc<crate::world::fast_hash::LinkMap>,
    /// The place map with the door records, made at the first kind-6 / 7 / 8 tile asked for its controller.
    map: std::cell::OnceCell<std::sync::Arc<crate::map::Map>>,
}

impl<'a> WorldIntel<'a> {
    pub fn new(w: &'a World) -> Self {
        WorldIntel { w, links: crate::world::fast_hash::link_map(&w.tile_links), map: std::cell::OnceCell::new() }
    }

    fn link(&self, x: i32, y: i32) -> (Ref, Ref) {
        let bw = self.w.game.city.blocks_w as i32;
        let key = (((y / 5) * bw + x / 5) as u32, ((y % 5) * 5 + x % 5) as u8);
        self.links.get(&key).copied().unwrap_or((Ref::Null, Ref::Null))
    }

    /// The rival scan at 0x6DEED0 uses the same controller bits (0x61FBE0) as the purchase scan.
    fn ctrl_gang(&self, c: Ref) -> u8 {
        let Some(c) = c.obj() else { return 0xF };
        let o = self.w.obj(c);
        match o.data.entity().map_or(0, |e| e.kind) {
            0x1C..=0x1F => o.data.hood_base().map_or(0xF, |h| (h.flags & 0x1F) as u8),
            _ => 0xF,
        }
    }

    /// Virtual `+0xA8` of the (already forwarded) tile at (x, y) of `kind`: a kind-6 / 7 / 8 part asks its anchor.
    fn controller(&self, x: i32, y: i32, kind: u8) -> Ref {
        if matches!(kind, 6..=8) {
            let map = self.map.get_or_init(|| self.w.place_map_shared());
            return crate::tick::tile_virtuals::controller_xy(self.w, map, x as i16, y as i16).map_or(Ref::Null, Ref::To);
        }
        self.link(x, y).0
    }

    fn owner_gang(&self, o: Ref) -> Option<u8> {
        match &self.w.obj(o.obj()?).data {
            ObjData::Gang(g) => Some(g.gang_index),
            _ => None,
        }
    }
}

impl IntelMap for WorldIntel<'_> {
    fn blocks(&self) -> (i32, i32) {
        (self.w.game.city.blocks_w as i32, self.w.game.city.blocks_h as i32)
    }

    fn tile(&self, x: i32, y: i32, me: u8, g: u8) -> IntelTile {
        let (kind, known, linked, ctrl, owner, building) = self.facts(x, y, me);
        IntelTile { kind, known, controlled: building && ctrl == g, owned: building && owner == g, linked }
    }
}

impl WorldIntel<'_> {
    /// [`IntelMap::tile`] without the gang: kind, known, linked, the controller's gang (0xF none), the owner's gang
    /// (0xFF none), whether a building.
    fn facts(&self, x: i32, y: i32, me: u8) -> (u8, bool, bool, u8, u8, bool) {
        let tile = |x, y| crate::gang_ai_recruit::saved_tile(self.w, x, y);
        let none = (IntelTile::default().kind, false, false, 0xF, 0xFF, false);
        let Some(t) = tile(x, y) else { return none };
        let linked = (t.kind == 3 || t.kind == 9) && t.a != -1;
        let (ax, ay) = if linked && (0..5).contains(&t.a) && (0..5).contains(&t.b) { (x / 5 * 5 + t.a, y / 5 * 5 + t.b) } else { (x, y) };
        let Some(at) = tile(ax, ay) else { return none };
        let building = (1..=10).contains(&at.kind);
        let o = self.link(ax, ay).1;
        (
            at.kind,
            crate::gang_ai_handlers7::building_bits_28(&at.body).is_some_and(|b| if me < 4 { b >> me & 1 != 0 } else { crate::gang_bits::knows_at(self.w, ax, ay, me as usize) }),
            linked,
            if building { self.ctrl_gang(self.controller(ax, ay, at.kind)) } else { 0xF },
            if building { self.owner_gang(o).unwrap_or(0xFF) } else { 0xFF },
            building,
        )
    }
}

/// Run 82 t: what [`WorldIntel::tile`] reads of every inner tile (offsets 1..3 of each block, the only tiles
/// [`intel_update`] asks for) for gang `me`, kept so the answers for the three other gangs are built from one read
/// of the tiles: kind, known, linked, whether a building, the controller's gang and the owner's gang. Answers as
/// [`WorldIntel::tile`] for those tiles (the others are read from the World as before).
struct TileFacts<'a> {
    m: &'a WorldIntel<'a>,
    me: u8,
    blocks: (i32, i32),
    /// By (block, 3 · (a − 1) + (b − 1)): kind, known, linked, controller gang (0xF: none), owner gang (0xFF: none),
    /// building.
    facts: Vec<(u8, bool, bool, u8, u8, bool)>,
}

impl<'a> TileFacts<'a> {
    fn new(m: &'a WorldIntel<'a>, me: u8) -> Self {
        let (w, h) = m.blocks();
        let mut facts = Vec::with_capacity((w.max(0) * h.max(0) * 9) as usize);
        for by in 0..h {
            for bx in 0..w {
                for a in 1..4 {
                    for b in 1..4 {
                        facts.push(m.facts(bx * 5 + a, by * 5 + b, me));
                    }
                }
            }
        }
        TileFacts { m, me, blocks: (w, h), facts }
    }
}

impl IntelMap for TileFacts<'_> {
    fn blocks(&self) -> (i32, i32) {
        self.blocks
    }

    fn tile(&self, x: i32, y: i32, me: u8, g: u8) -> IntelTile {
        let (a, b) = (x % 5, y % 5);
        let (bx, by) = (x / 5, y / 5);
        if me != self.me || x < 0 || y < 0 || !(1..4).contains(&a) || !(1..4).contains(&b) || bx >= self.blocks.0 || by >= self.blocks.1 {
            return self.m.tile(x, y, me, g);
        }
        let (kind, known, linked, ctrl, owner, building) = self.facts[((by * self.blocks.0 + bx) * 9 + (a - 1) * 3 + (b - 1)) as usize];
        IntelTile { kind, known, controlled: building && ctrl == g, owned: building && owner == g, linked }
    }
}

/// `HoodBase_marked_for_gang` 0x461600(g): bit `8 + g` of the person's `+0x84` (the rule `tick::order_steps4` also
/// keeps; g >= 8 never matches).
pub(crate) fn marked_for_gang(w: &World, id: ObjId, g: u8) -> bool {
    g < 8 && w.obj(id).data.hood_base().is_some_and(|h| h.flags & (1 << (8 + u32::from(g))) != 0)
}

/// `GangIntel_update` 0x6DEED0 step 4 on the World: `Gang_list_people` 0x6D93B0 of gang slot `g` (the walk of
/// `tick::captive::gang_people`, add-unique 0x434960) minus every person whose `HoodBase_marked_for_gang` 0x461600
/// for our index is clear (the original unlinks those in place). A slot without a gang gives nothing
/// (`Game_gang_by_index` null skips the step).
pub fn people_of(w: &World, me: usize, g: usize) -> Vec<ObjId> {
    let Some(slot) = w.gangs.get(g) else { return vec![] };
    let me = me as u8;
    crate::tick::captive::gang_people(w, slot.boss).into_iter().filter(|&id| marked_for_gang(w, id, me)).collect()
}

/// `GangIntel_update` for every gang slot g = 0..3 but ours (`me`), on the World (grids 40 × 32): index g; our own
/// record stays empty, as in the original.
pub fn intel_update_world(w: &World, me: usize) -> Vec<IntelRecord> {
    // run 82 t: the inner tiles read once for the three gangs ([`TileFacts`]), not once per gang
    let wi = WorldIntel::new(w);
    let m = TileFacts::new(&wi, me as u8);
    (0..4u8)
        // run 82 f: the rule size's block grids (40 × 32 unless a Fan large city)
        .map(|g| {
            if usize::from(g) == me {
                IntelRecord { grid: w.rule_size().block_grid(), ..IntelRecord::default() }
            } else {
                IntelRecord { people: people_of(w, me, usize::from(g)), ..intel_update(&m, me as u8, g, w.rule_size().blocks()) }
            }
        })
        .collect()
}

/// `Tile_anchor` 0x5C4610 of map position (x, y) on the World ([`crate::path::tile_anchor`]): a linked kind-3 / 9
/// part (`a != -1`, class 0x781260) gives its anchor's own `+4/+5` ([`linked_anchor_bytes`]); kinds 6 / 7 / 8 the
/// door searches 0x5C4950 / 0x5C4700 / 0x5C4A60 from the tile's own bytes (on [`World::place_map`], built only for
/// those kinds; without door records a kind-6 / 7 tile gives itself: a port-only case, the World without assets —
/// the original loads the door bytes with the look records at start-up, before any map exists, see
/// [`crate::path::tile_anchor`]; closed run 50 c2); any other tile gives (x, y).
/// Run 35 I emulator `anch` / `gx5_anch` (`crates/sim/tests/run35_gx5.rs`). Run 34 AG and before: kinds 6 / 7 / 8
/// gave (x, y) (`tile_anchor_39`).
pub fn tile_anchor_world(w: &World, x: i32, y: i32) -> (i32, i32) {
    match crate::gang_ai_recruit::saved_tile(w, x, y).map(|t| t.kind) {
        Some(3 | 9) => linked_anchor_bytes(w, x, y).unwrap_or((x, y)),
        Some(6..=8) => crate::path::tile_anchor(&w.place_map_shared(), x, y),
        _ => (x, y),
    }
}

/// The tile a linked kind-3 / 9 part forwards its virtuals to (`+0x6C`, the block's slot (`a`, `b`) of its own
/// block, `Block_read` 0x54EE90), as a map position; any other tile: (x, y). Not `Tile_anchor` (which returns that
/// tile's own bytes): the two differ only after a GX5 build (docs/BUGS.md).
pub fn slot_anchor(w: &World, x: i32, y: i32) -> (i32, i32) {
    match crate::gang_ai_recruit::saved_tile(w, x, y) {
        Some(t) if (t.kind == 3 || t.kind == 9) && t.a != -1 && (0..5).contains(&t.a) && (0..5).contains(&t.b) => (x / 5 * 5 + t.a, y / 5 * 5 + t.b),
        _ => (x, y),
    }
}

/// `Tile_anchor` 0x5C4610 of the position bytes `+4` / `+5` of the tile at map (x, y), the original's usual call
/// (`x = tile+4; y = tile+5; Tile_anchor(&x, &y)`, e.g. the place of Attack IBusiness / Protection / LBusiness
/// 0x73C3B0 / 0x73D500 / 0x73DEE0, `Block_tiles_week` 0x557A40, the kind-6 / 7 / 8 controller slots): the anchor
/// search starts at the tile `Map_tile_at` gives at the bytes. Equal to [`tile_anchor_world`] of (x, y) except when
/// the bytes are not the position (docs/BUGS.md GX5: every inner tile of the big building, the anchor too, then
/// gives (x0 + click x % 5, x0 + click y % 5) or that tile's own anchor).
pub fn tile_anchor_own(w: &World, x: i32, y: i32) -> (i32, i32) {
    let p = crate::gang_ai_recruit::saved_tile(w, x, y).map_or((x, y), |t| (i32::from(t.base.b_4), i32::from(t.base.b_5)));
    tile_anchor_world(w, p.0, p.1)
}

/// A linked kind-3 / 9 part at map (x, y) (`a != -1`, in-block `a` / `b` in range): the position bytes `+4` / `+5`
/// of its anchor `+0x6C` (the block's pointer `5 a + b`, `Block_read` 0x54EE90), which is what `Tile_anchor`
/// 0x5C4610 returns (vt `+0x11C`, then the anchor's own bytes; run 34 AC emulator front / gx5_front). The anchor's
/// map position (where the part's virtuals forward) is (x0 + `a`, y0 + `b`); the two differ only after a GX5
/// build (docs/BUGS.md).
pub fn linked_anchor_bytes(w: &World, x: i32, y: i32) -> Option<(i32, i32)> {
    let t = crate::gang_ai_recruit::saved_tile(w, x, y)?;
    if !((t.kind == 3 || t.kind == 9) && t.a != -1 && (0..5).contains(&t.a) && (0..5).contains(&t.b)) {
        return None;
    }
    let a = crate::gang_ai_recruit::saved_tile(w, x / 5 * 5 + t.a, y / 5 * 5 + t.b)?;
    Some((i32::from(a.base.b_4), i32::from(a.base.b_5)))
}

/// A listed / linked tile as 55 / 57 read it: position bytes, `Tile_anchor` 0x5C4610 and the controller (vt
/// `+0xA8` = `+0x2C`; a linked part forwards `+0xA8` to its anchor `+0x6C`, 0x6B7880): its `ObjId` index and its
/// home bytes `+0x3E/+0x3F` (the kill order's place). A controller without the actor part gives no kill order
/// (the original reads those bytes of any object). Not reached (run 50 c2): the controller classes
/// `tile_controller::set_controller` knows (0x0F, 0x18, 0x1C, 0x1E, 0x1F, 0x20..0x22) all have the Actor part, and so
/// do all 6 050 tile controllers of the three shipped saves (tests/run50c2_week_cases.rs `probe_saves`).
///
/// (x, y) names the tile (a list entry / `Map_tile_at` position); `pos` is its own bytes, `anchor` the
/// `Tile_anchor` of those bytes ([`tile_anchor_own`], as 0x73C3B0 / 0x73DEE0: `x = tile+4; y = tile+5;
/// Tile_anchor`), the controller that of the tile its vt `+0xA8` forwards to ([`slot_anchor`]). Run 35 I: all three
/// went through the anchor's bytes / the map position, which differ after a GX5 build (docs/BUGS.md).
fn biz_tile(w: &World, m: &WorldIntel, x: i32, y: i32) -> crate::gang_ai_handlers4::BizTile {
    // off the map: the byte the original's (x, y) truncates to (as before run 81 g)
    let pos = crate::gang_ai_recruit::saved_tile(w, x, y).map_or((u16::from(x as u8), u16::from(y as u8)), |t| (t.base.b_4, t.base.b_5));
    let (ax, ay) = tile_anchor_own(w, x, y);
    let (cx, cy) = slot_anchor(w, x, y);
    let controller = m.link(cx, cy).0.obj().and_then(|c| w.obj(c).data.actor().map(|a| (c.0, (a.f_3e.0, a.f_3f.0))));
    crate::gang_ai_handlers4::BizTile { pos, anchor: (ax as u16, ay as u16), controller }
}

/// The intel list of 55 (`illegal`: record `+0x14`) / 57 (`+0x34`) on the World as [`BizIntel`]
/// (`crate::gang_ai_handlers4`). For 55 the tile at the business's `+0x56/+0x58` (kind-2 record `rec_56`,
/// `Map_tile_at` 0x664D50) is linked when its vt `+0x20` is 3 (a linked part answers with its anchor's kind).
pub fn biz_intel_world(w: &World, r: &IntelRecord, illegal: bool) -> Vec<crate::gang_ai_handlers4::BizIntel> {
    use formats::save::city::TileBody;
    let m = WorldIntel::new(w);
    let list = if illegal { &r.illegal } else { &r.legal };
    list.iter()
        .map(|&(x, y)| {
            let (x, y) = (i32::from(x), i32::from(y));
            let linked = if illegal {
                match crate::gang_ai_recruit::saved_tile(w, x, y).map(|t| &t.body) {
                    Some(TileBody::Kind2 { k2, .. }) => {
                        let (lx, ly) = (i32::from(k2.rec_56.a as i16), i32::from(k2.rec_56.b as i16));
                        // vt +0x20 of the tile at +0x56 / +0x58 (a linked part answers its anchor's kind, slot_anchor)
                        let (ax, ay) = slot_anchor(w, lx, ly);
                        crate::gang_ai_recruit::saved_tile(w, ax, ay).filter(|t| t.kind == 3).map(|_| biz_tile(w, &m, lx, ly))
                    }
                    _ => None,
                }
            } else {
                None
            };
            crate::gang_ai_handlers4::BizIntel { tile: biz_tile(w, &m, x, y), linked }
        })
        .collect()
}

impl WorldIntel<'_> {
    /// [`crate::gang_ai_handlers4::BlockCandidates`] on the World: the inner 3 × 3 tiles of block (bx, by), x offset
    /// 1..3 outer, y offset 1..3 inner, of kind 3 / 9 with `a == -1` (no linked part) whose controller (`+0x2C`) gives
    /// no gang (vt `+0x68` = 0xF, as [`Self::ctrl_gang`]).
    pub fn uncontrolled_anchors(&self, bx: i32, by: i32) -> Vec<(u16, u16)> {
        let mut out = vec![];
        for a in 1..4 {
            for b in 1..4 {
                let (x, y) = (bx * 5 + a, by * 5 + b);
                let Some(t) = crate::gang_ai_recruit::saved_tile(self.w, x, y) else { continue };
                if (t.kind == 3 || t.kind == 9) && t.a == -1 && self.ctrl_gang(self.link(x, y).0) == 0xF {
                    out.push((x as u16, y as u16));
                }
            }
        }
        out
    }
}

impl WorldIntel<'_> {
    /// vt `+0x68` `Tile_controller_gang` 0x61FC30 for `snap_uncontrolled` (`None`: no tile): 0xF unless the tile is
    /// a building (kind 1..10; a linked part asks its anchor) whose controller gives a gang ([`Self::ctrl_gang`]).
    pub fn gang_ctrl(&self, x: i32, y: i32) -> Option<u8> {
        let t = crate::gang_ai_recruit::saved_tile(self.w, x, y)?;
        // a linked part forwards vt +0x68 to its anchor +0x6C (the block's slot, [`slot_anchor`]; run 35 I: it was
        // the anchor's own bytes, another tile after GX5)
        let (ax, ay) = slot_anchor(self.w, x, y);
        Some(if (1..=10).contains(&t.kind) { self.ctrl_gang(self.link(ax, ay).0) } else { 0xF })
    }

    /// [`Self::gang_ctrl`] with every building's own `Tile_anchor` 0x5C4610 (`world_anchor`): a linked kind-3 / 9 part
    /// forwards vt `+0x68` to its anchor tile (0x6B7D80), kinds 6 / 7 / 8 ask their anchor's controller in vt `+0xA8`
    /// (0x52D030 / 0x55ED70 / 0x6FDAD0, from the exe's vtables; run 34 J: the snap 0x60DCC0 of Attack Protection on
    /// sds.02).
    pub fn gang_ctrl_anchored(&self, k8: &crate::population_week::Kind8Anchors, x: i32, y: i32) -> Option<u8> {
        let t = crate::gang_ai_recruit::saved_tile(self.w, x, y)?;
        if !(1..=10).contains(&t.kind) {
            return Some(0xF);
        }
        let (ax, ay) = crate::gang_ai_handlers7::world_anchor(self.w, k8, x, y);
        Some(self.ctrl_gang(self.link(ax, ay).0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use formats::GameDir;

    fn load(name: &str) -> Option<World> {
        let g = GameDir::locate(&[]).unwrap_or_else(|_| GameDir::new(std::path::PathBuf::new()));
        let bytes = std::fs::read(g.path(&format!("Saved Games/{name}"))).ok()?;
        let tables = formats::tables::Tables::load(&g).ok()?;
        Some(World::from_save(formats::save::parse(&bytes).expect("save parses"), tables).after_game_load())
    }

    /// `GangIntel_update` 0x6DEED0 step 4: the record's people list `+0x54` is `Gang_list_people` 0x6D93B0 of the
    /// target gang (the walk `tick::captive::gang_people` ports) minus everyone not marked for our gang
    /// (`HoodBase_marked_for_gang` 0x461600, `+0x84` bit 8 + our index). Marks three of gang 1's people for gang 0
    /// and checks the record keeps exactly those, in walk order; the own record stays empty. Skips without a save.
    #[test]
    fn people_list_is_the_marked_part_of_the_gangs_walk() {
        let Some(mut w) = load("Week 10.012") else {
            eprintln!("no save: skipped");
            return;
        };
        let Some(slot) = w.gangs.get(1).map(|g| g.boss) else { return };
        let all = crate::tick::captive::gang_people(&w, slot);
        assert!(!all.is_empty(), "gang 1 has people in this save");
        let marked: Vec<ObjId> = all.iter().copied().filter(|_| true).take(3).collect();
        for &id in &all {
            if let Some(h) = crate::tick::people::hood_base_mut(&mut w.obj_mut(id).data) {
                h.flags &= !0x0000_0F00;
            }
        }
        for &id in &marked {
            if let Some(h) = crate::tick::people::hood_base_mut(&mut w.obj_mut(id).data) {
                h.flags |= 1 << 8;
            }
        }
        assert_eq!(people_of(&w, 0, 1), marked, "the marked people, in Gang_list_people order");
        assert!(people_of(&w, 1, 1).is_empty(), "nothing is marked for gang 1");
        let recs = intel_update_world(&w, 0);
        assert_eq!(recs[1].people, marked, "record 1 on gang 0");
        assert!(recs[0].people.is_empty(), "our own record stays empty");
        assert_eq!(people_of(&w, 0, 9), Vec::<ObjId>::new(), "an empty slot has no people");
        // the bit is per gang: marking the same three for gang 1 does not mark them for gang 0
        for &id in &marked {
            if let Some(h) = crate::tick::people::hood_base_mut(&mut w.obj_mut(id).data) {
                h.flags = (h.flags & !0x0000_0F00) | 1 << 9;
            }
        }
        assert!(people_of(&w, 0, 1).is_empty(), "gang 1's bits do not mark for gang 0");
        assert_eq!(people_of(&w, 1, 1), marked, "gang 1's bits mark for gang 1");
    }

    /// A kind-6 / 7 / 8 part asks its anchor for the controller (vt `+0xA8`), while its owner (vt `+0xB0`) and its
    /// known bits (vt `+0x90`) are its own: a gang that knows only a side part of a rival's apartment house counts
    /// the block (found in a paired replay, week 9: the rival's explore orders started from another block).
    #[test]
    fn a_known_part_of_an_apartment_house_counts_for_the_gang_that_controls_its_anchor() {
        let Ok(dir) = GameDir::locate(&[]) else {
            eprintln!("skipped: the apartment check needs a scenario");
            return;
        };
        let save = formats::save::parse(&dir.read("Scenarios/Scene1.dat").unwrap()).unwrap();
        let locations = formats::locations::parse_locations(&dir.read("Graphics/Map Graphics/locations.dat").unwrap()).unwrap();
        let doors = locations.records.iter().map(|r| r.b.to_le_bytes().map(|b| b as i8)).collect();
        let mut w = World::from_save(save, formats::tables::Tables::load(&dir).unwrap())
            .with_assets(crate::world::GameAssets { doors, ..Default::default() });
        let (bw, bh) = (w.game.city.blocks_w as i32, w.game.city.blocks_h as i32);
        let set_bits = |w: &mut World, x: i32, y: i32, bits: u8| {
            let t = &mut w.game.city.blocks[(y / 5 * bw + x / 5) as usize].tiles[(y % 5 * 5 + x % 5) as usize];
            use formats::save::city::TileBody::*;
            match &mut t.body {
                Kind6 { building, .. } | Kind7 { building, .. } | Kind8 { building, .. } => building.bits_28 = bits as _,
                _ => panic!("an apartment tile"),
            }
        };
        let map = w.place_map_shared();
        let inner = |v: i32| (1..4).contains(&(v % 5));
        let kind = |w: &World, x, y| crate::gang_ai_recruit::saved_tile(w, x, y).map_or(0, |t| t.kind);
        let ((x, y), (ax, ay)) = (0..bh * 5)
            .flat_map(|y| (0..bw * 5).map(move |x| (x, y)))
            .filter(|&(x, y)| inner(x) && inner(y) && matches!(kind(&w, x, y), 6..=8))
            .map(|(x, y)| ((x, y), crate::path::tile_anchor(&map, x, y)))
            .find(|&(p, a)| p != a && matches!(kind(&w, a.0, a.1), 6..=8))
            .expect("a part with another anchor");
        let boss = w.gangs[2].boss;
        let slot = |x: i32, y: i32| ((y / 5 * bw + x / 5) as usize, (y % 5 * 5 + x % 5) as usize);
        let (ab, ak) = slot(ax, ay);
        w.tile_links.find_mut(ab, ak).unwrap().f_2c = Ref::To(boss);
        let (pb, pk) = slot(x, y);
        w.tile_links.find_mut(pb, pk).unwrap().f_2c = Ref::Null;
        set_bits(&mut w, ax, ay, 0);
        set_bits(&mut w, x, y, 1 << 3);

        let t = WorldIntel::new(&w).tile(x, y, 3, 2);
        assert!(t.known && t.controlled, "the part answers with its anchor's controller: {t:?}");
        assert!(!WorldIntel::new(&w).tile(ax, ay, 3, 2).known, "the anchor itself is not known");
        assert!(gbit(&intel_update_world(&w, 3)[2].grid, x / 5, y / 5), "the block counts");

        // the owner is the part's own, not the anchor's
        w.tile_links.find_mut(ab, ak).unwrap().f_2c = Ref::Null;
        w.tile_links.find_mut(ab, ak).unwrap().f_30 = Ref::To(boss);
        w.tile_links.find_mut(pb, pk).unwrap().f_30 = Ref::Null;
        let t = WorldIntel::new(&w).tile(x, y, 3, 2);
        assert!(!t.controlled && !t.owned, "{t:?}");
    }
}
