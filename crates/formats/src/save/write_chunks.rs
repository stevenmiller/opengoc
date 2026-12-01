// SPDX-License-Identifier: GPL-3.0-or-later
//! Serialisers for every save chunk, the inverse of the typed parsers (docs/formats/save_write.md): game chunks
//! 0–3, 11, 13, 16, 18–21, 23–25 ([`game_chunks`]), 4 ([`names_used`]), the object chunks 5–10, 14, 15, 22
//! ([`object_chunks`], via `objects::Wr`) and the references, chunk 12 ([`refs`]). Each one gives exactly the bytes
//! its parser consumed (checked on all 28 shipped files).

use super::header::Layout;
use super::report::{self, EntryData, Rec6, ReportObject};
use super::{city, economy, game::GameState, header, misc, names_used, objects, Save};

#[derive(Default)]
struct W(Vec<u8>);

impl W {
    fn u8(&mut self, v: u8) -> &mut Self {
        self.0.push(v);
        self
    }
    fn u16(&mut self, v: u16) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }
    fn u32(&mut self, v: u32) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }
    /// One byte per gang (run 82 y): the original's four (debug-checked: gangs 4..7 are 0), [`super::gang_width`]
    /// in a Fan V2 file of more gangs.
    fn gang_bytes(&mut self, v: super::objects::GangBytes) -> &mut Self {
        let n = super::gang_width();
        if n == super::objects::ORIGINAL_GANGS {
            self.u32(super::objects::write::write_gang_bytes(v))
        } else {
            self.0.extend_from_slice(&v.0[..n]);
            self
        }
    }
    /// A tile position kept as u16 in memory (run 81 g, Fan large city step 3): the original layouts' byte, u16 in the
    /// Fan V2 layout (run 82 b, step 4; [`super::wide`]).
    fn pos(&mut self, v: u16) -> &mut Self {
        if super::wide() {
            self.u16(v)
        } else {
            debug_assert!(v < 256 || v == super::POS_NONE, "tile position {v} does not fit the save's byte");
            self.u8(v as u8)
        }
    }
    fn bytes(&mut self, b: &[u8]) -> &mut Self {
        self.0.extend_from_slice(b);
        self
    }
    /// `u32 len; bytes`
    fn blob32(&mut self, b: &[u8]) -> &mut Self {
        self.u32(b.len() as u32).bytes(b)
    }
}

/// Chunk 24.
pub fn version(v: &header::Version) -> Vec<u8> {
    let mut w = W::default();
    w.blob32(&v.raw);
    w.0
}

/// Chunk 25.
pub fn settings(s: &header::Settings) -> Vec<u8> {
    let mut w = W::default();
    for &v in &s.g_25a8 {
        w.u32(v);
    }
    for o in [&s.objective, &s.next_scenario] {
        match o {
            None => w.u8(0),
            Some(b) => w.u8(1).blob32(b),
        };
    }
    w.0
}

/// Chunk 4.
pub fn names_used(n: &names_used::NamesUsed) -> Vec<u8> {
    let mut w = W::default();
    for g in &n.groups {
        for b in g {
            w.u32(b.firsts).u32(b.lasts).blob32(&b.bytes);
        }
    }
    w.bytes(&n.tail);
    w.0
}

/// Chunk 0.
pub fn chunk0(c: &misc::Chunk0) -> Vec<u8> {
    let mut w = W::default();
    if super::wide() {
        w.u32(c.history.len() as u32);
    }
    for h in &c.history {
        w.u32(h.value).u32(h.step);
    }
    w.pos(c.g_14d8).pos(c.g_14d9).u32(c.g_2dc);
    w.0
}

/// Chunk 3.
pub fn block_maps(m: &misc::BlockMaps) -> Vec<u8> {
    // run 82 z: the planes of the save's gang width (four in the original layouts)
    let n = super::gang_width();
    debug_assert!(m.maps[n..].iter().all(|p| p.iter().all(|&b| b == 0)), "territory edge planes of gangs 4..7 in a four-gang save");
    // every plane one byte per block (a game of 5..7 gangs has planes past its gangs that nothing wrote: zeros)
    let len = m.maps.iter().map(Vec::len).max().unwrap_or(0);
    let mut out = Vec::with_capacity(n * len);
    for p in &m.maps[..n] {
        out.extend_from_slice(p);
        out.resize(out.len() + len - p.len(), 0);
    }
    out
}

/// Chunk 11.
pub fn chunk11(c: &misc::Chunk11) -> Vec<u8> {
    c.g_1220.clone()
}

/// Chunk 13.
pub fn street_names(s: &misc::StreetNames) -> Vec<u8> {
    let mut w = W::default();
    for n in s.vertical.iter().chain(&s.horizontal) {
        w.u8(n.len() as u8).bytes(n);
    }
    w.0
}

/// Chunk 16.
pub fn chunk16(v: &[misc::Chunk16Entry]) -> Vec<u8> {
    let mut w = W::default();
    w.u32(v.len() as u32);
    for e in v {
        w.bytes(&e.b).u8(e.b8).u32(e.v4);
    }
    w.0
}

/// Chunk 19 (map markers, their effects, type-7 animations: [`misc::write_chunk19`]).
pub fn chunk19(v: &misc::Chunk19) -> Vec<u8> {
    misc::write_chunk19(v)
}

/// Chunk 20 (the arrest markers, [`misc::Chunk20`]).
pub fn chunk20(v: &misc::Chunk20) -> Vec<u8> {
    let mut w = W::default();
    w.u32(v.entries.len() as u32);
    for e in &v.entries {
        w.u8(e.kind).u16(e.x as u16).u16(e.y as u16).u8(e.sx).u8(e.sy);
        w.u32(e.f_8).u32(e.size).u32(e.f_10).u32(e.sign).u32(e.done).u32(e.serial).u32(e.global);
    }
    w.0
}

/// Chunk 21.
pub fn chunk21(v: &[misc::Chunk21Entry]) -> Vec<u8> {
    let mut w = W::default();
    w.u8(v.len() as u8);
    for e in v {
        w.u8(e.b0).u8(e.items.len() as u8);
        for i in &e.items {
            w.bytes(i);
        }
    }
    w.0
}

/// Chunk 23.
pub fn chunk23(c: &misc::Chunk23) -> Vec<u8> {
    let mut w = W::default();
    w.u8(c.g_2554).u8(c.g_2555).u8(c.packed).bytes(&c.g_2578);
    w.0
}

fn rec6(w: &mut W, r: &Rec6) {
    w.u16(r.a).u16(r.b).u8(r.c).u8(r.d);
}

fn report_object(w: &mut W, o: &ReportObject, layout: Layout) {
    w.bytes(&o.flags).u16(o.w_0).u16(o.w_2).u16(o.global_79d59c).u16(o.w_4).u8(o.b_c).u8(o.b_d);
    match layout {
        Layout::Saved => w.u32(o.v_1c),
        Layout::Scenario => w.u16(o.v_1c as u16),
    };
    w.u8(o.b_20).u8(o.b_45).u8(o.b_44).u8(o.b_e);
    for b in &o.bitmaps {
        w.u32(b.firsts).u32(b.lasts).blob32(&b.bytes);
    }
    rec6(w, &o.rec_10);
    rec6(w, &o.rec_46);
}

/// Chunk 18 in the given layout (the phrases are written only in [`Layout::Saved`]).
pub fn last_week_report(r: &report::LastWeekReport, layout: Layout) -> Vec<u8> {
    let mut w = W::default();
    if layout == Layout::Saved {
        for p in r.phrases.iter().flatten() {
            w.blob32(p);
        }
    }
    let count = r.entries.len() as u32;
    w.u32(count);
    if count != 0 {
        // Header (writer 0x437510): x = the number of leading entries not linked into the kind filter (`+0x1C`
        // = 0); only when x < count is y (the kind of entry x) stored, and the reader 0x437740 reads y exactly
        // then. The World does not model the filter links, so a loaded (x < count, y) pair is kept as long as it
        // still fits the entry count; otherwise x = count (no filtered entry, as in every shipped file). A stale
        // x left below the count after entries were added (or a missing x) made the reader take the first
        // entry's kind / id as the header ("report entry kind 6628"). The filter state at save time has no effect
        // in play: every reader of the filtered view rebuilds it first (0x439A50 / 0x43A580 / 0x43A8F0 / 0x43AA00,
        // see `report::LastWeekReport::x`), and no shipped or saved file (517, run 50 h) has x < count.
        match (r.x, r.y) {
            (Some(x), Some(y)) if (x as i32) < count as i32 => {
                w.u32(x).u32(y);
            }
            _ => {
                w.u32(count);
            }
        }
    }
    for e in &r.entries {
        w.u32(e.kind).u32(e.v0);
        match &e.data {
            EntryData::WithList { object, v4, items, d, e } => {
                report_object(&mut w, object, layout);
                w.u32(*v4).u32(items.len() as u32);
                for i in items {
                    w.bytes(i);
                }
                w.pos(*d).pos(*e);
            }
            EntryData::Plain { d, e } => {
                w.pos(*d).pos(*e);
            }
            EntryData::OptObject { object, v4, d, e } => {
                w.u32(object.is_some() as u32);
                if let Some(o) = object {
                    report_object(&mut w, o, layout);
                }
                w.u32(*v4).pos(*d).pos(*e);
            }
            EntryData::Value { v8, d, e } => {
                w.u32(*v8).pos(*d).pos(*e);
            }
            EntryData::Object { object, d, e } => {
                report_object(&mut w, object, layout);
                w.pos(*d).pos(*e);
            }
            EntryData::Kind6 { b0, b1, v8, bits_c, d, e, strings, .. } => {
                w.bytes(b0).bytes(b1).u32(*v8).bytes(bits_c).pos(*d).pos(*e).u32(strings.is_some() as u32);
                for s in strings.iter().flatten() {
                    w.u8(s.len() as u8).bytes(s);
                }
            }
            EntryData::Byte8 { b8, d, e } => {
                w.u8(*b8).pos(*d).pos(*e);
            }
            EntryData::Kind9 { v } => {
                w.u32(*v);
            }
            EntryData::Empty => {}
            EntryData::Kind12 { b, v } => {
                w.u8(*b).u32(*v);
            }
            EntryData::Kind13 { d, e, b } => {
                w.pos(*d).pos(*e).u8(*b);
            }
            EntryData::Byte { b } => {
                w.u8(*b);
            }
        }
    }
    w.u32(r.pairs.len() as u32);
    for p in &r.pairs {
        w.bytes(p);
    }
    w.u32(r.v_320).u32(r.v_324).bytes(&super::report::block_20_for(&r.block_20, super::gang_width()));
    w.0
}

fn str8(w: &mut W, s: &[u8]) {
    w.u8(s.len() as u8).bytes(s);
}

fn phrases5(w: &mut W, p: &Option<[Vec<u8>; 5]>) {
    for s in p.iter().flatten() {
        str8(w, s);
    }
}

/// `u8 columns; 16 × columns × i16`.
fn table16(w: &mut W, t: &[Vec<i16>]) {
    w.u8(t.first().map_or(0, |r| r.len()) as u8);
    for v in t.iter().flatten() {
        w.u16(*v as u16);
    }
}

/// Chunk 1 (economy) in the layout its strings were parsed with.
pub fn economy(e: &economy::Economy) -> Vec<u8> {
    let mut w = W::default();
    w.u32(e.total);
    for &v in e.group_counts.iter().chain(&e.group_first) {
        w.u32(v);
    }
    w.bytes(e.e_84.saved()).bytes(e.e_74.saved());
    for b in &e.businesses {
        if let Some(n) = &b.name {
            str8(&mut w, n);
        }
        w.u8(b.profit_group).u8(b.running_cost_group).u8(b.lv_min).u8(b.lv_max).u8(b.time).u16(b.protection);
        w.bytes(&b.b_3c);
        for &v in &b.i_58 {
            w.u32(v);
        }
        w.bytes(b.b_70.saved()).bytes(b.b_78.saved()).bytes(&b.b_4e).bytes(&b.pout).bytes(&b.b_53);
        phrases5(&mut w, &b.phrases);
    }
    w.u32(e.e_44).u8(e.e_6c);
    table16(&mut w, &e.running_costs);
    table16(&mut w, &e.income_groups);
    table16(&mut w, &e.empty_land_cost);
    w.u8(e.market_share.len() as u8).bytes(&e.market_share).bytes(&e.land_value_reductions);
    for b in &e.illegal {
        if let Some(n) = &b.name {
            str8(&mut w, n);
        }
        w.bytes(&b.b_41).bytes(b.b_56.saved()).bytes(b.b_5e.saved()).u16(b.u_68).u16(b.u_6c).bytes(&b.b_50);
        phrases5(&mut w, &b.phrases);
    }
    w.u32(e.profit_rows).u32(e.profit_cols);
    for &v in &e.profit {
        w.u32(v);
    }
    w.0
}

fn building(w: &mut W, b: &city::Building) {
    w.u8(b.bits_28).u8(b.b_34).u8(b.b_35).u16(b.bits_40_hi).u8(b.bits_38_a).u16(b.bits_38_b).u16(b.bits_38_c);
    // bits 2..5 hold the runtime land band (tile +0x40 bits 2..5, not saved: 0 in every shipped / test save)
    w.u8(b.b_3c).u8(b.bits_40_lo & 0xC3);
}

fn kind2(w: &mut W, k: &city::Kind2) {
    w.u8(k.b_54).u8(k.b_44).u16(k.w_46).u32(k.v_48).u32(k.v_4c).u32(k.v_50);
    rec6(w, &k.rec_56);
    w.u8(k.b_5c).u8(k.b_5d).u16(k.w_5e).u8(k.b_60);
    for &v in &k.w_62 {
        w.u16(v);
    }
    w.u32(k.v_70);
}

fn kind3(w: &mut W, k: &city::Kind3) {
    w.u8(k.b_44).u16(k.w_4e).u16(k.w_54).u8(k.b_50).u8(k.b_51).u16(k.w_56).u8(k.b_52);
    for &v in &k.w_58 {
        w.u16(v);
    }
    w.u8(k.b_4c).u32(k.v_48);
    for &v in &k.w_64 {
        w.u16(v);
    }
    w.u32(k.v_60);
}

fn tile_list(w: &mut W, items: &[city::TileListItem]) {
    w.u32(items.len() as u32);
    for i in items {
        w.u8(i.kind);
    }
}

/// One tile's record as its save slot `+0xC` writes it (`Tile_write` 0x61F690 and the class part), without the block
/// reader's `u8 kind; i32 a; i32 b` in front (run 34 AA: compared with the emulated writer).
pub fn tile_record(t: &city::Tile) -> Vec<u8> {
    let mut w = W::default();
    tile(&mut w, t);
    w.0.split_off(9)
}

fn tile(w: &mut W, t: &city::Tile) {
    use city::TileBody as B;
    w.u8(t.kind).u32(t.a as u32).u32(t.b as u32);
    let b = &t.base;
    w.u8(b.b_7).pos(b.b_4).pos(b.b_5).u8(b.b_6).u32(b.sub_count);
    for s in &b.subs {
        w.u8(s.b_e).u8(s.b_10).u8(s.b_f).u16(s.w_c).u8(s.b_11).u8(s.kind);
        rec6(w, &s.pos);
    }
    w.u8(b.b_8).u8(b.path_words.len() as u8);
    for &v in &b.path_words {
        w.u16(v);
    }
    w.bytes(&b.path_bytes).u16(b.path_c).u16(b.path_e).u16(b.path_10).u8(b.path_12);
    match &t.body {
        B::Kind0 { b_29, b_28, bits_2c } => {
            w.u8(*b_29).u8(*b_28).bytes(bits_2c);
        }
        B::Kind0B { b_29, b_28, bits_2c, bits_30 } => {
            w.u8(*b_29).u8(*b_28).bytes(bits_2c);
            if super::wide() {
                w.u32(*bits_30);
            } else {
                w.u16(city::junction_word_to_v1(*bits_30));
            }
        }
        B::Kind1 { building: bd } | B::Kind10 { building: bd } => building(w, bd),
        B::Kind2 { building: bd, k2 } => {
            building(w, bd);
            kind2(w, k2);
        }
        B::Kind3 { building: bd, k3 } => {
            building(w, bd);
            kind3(w, k3);
        }
        B::Kind4 { building: bd, k2, b_78 } => {
            building(w, bd);
            kind2(w, k2);
            w.bytes(b_78);
        }
        B::Kind5 { building: bd, k3, items } => {
            building(w, bd);
            kind3(w, k3);
            tile_list(w, items);
        }
        B::Kind6 { building: bd, w_64, v_6c, items } => {
            building(w, bd);
            for &v in w_64 {
                w.u16(v);
            }
            w.u32(*v_6c);
            tile_list(w, items);
        }
        B::Kind7 { building: bd, v_44 } => {
            building(w, bd);
            for &v in v_44 {
                w.u32(v);
            }
        }
        B::Kind8 { building: bd, b_44 } => {
            building(w, bd);
            w.u8(*b_44);
        }
        B::Kind9 { building: bd, k3, v_6c } => {
            building(w, bd);
            kind3(w, k3);
            w.u32(*v_6c);
        }
        B::Plain => {}
    }
}

/// Chunk 2 (city).
pub fn city(c: &city::City) -> Vec<u8> {
    let mut w = W::default();
    w.u32(c.seed).u32(c.g_86d4).u32(c.blocks_w).u32(c.blocks_h).u32(c.g_16f4).u32(c.g_16e0);
    w.u8(c.g_16d8).u8(c.g_16d9).u32(c.g_16dc).u32(c.g_944);
    if super::gang_width() == 4 {
        w.u32(super::objects::write::write_gang_bytes(c.g_20c));
    } else {
        w.bytes(&c.g_20c.0[..super::gang_width()]);
    }
    w.u32(c.g_16ec);
    w.u32(c.g_2594).u32(c.g_849c).u32(c.g_84a0).bytes(c.g_2598.saved());
    for p in &c.per_player {
        w.u32(p[0]).u32(p[1]);
    }
    if super::wide() {
        // Fan V2 (run 82 c): the avenues past the fourth
        w.u32(c.avenues_more.len() as u32);
        for p in &c.avenues_more {
            w.u32(p[0]).u32(p[1]);
        }
    }
    for r in &c.recs_23f0 {
        rec6(&mut w, r);
    }
    if super::wide() {
        // Fan V2: the junction table has (w + 1)(h + 1) entries (`sim::map_size::MapSize::junction_slots`)
        w.u32(c.slots.len() as u32);
    }
    for s in &c.slots {
        match s {
            None => w.u32(0),
            Some(s) => {
                w.u32(1).u8(s.kind).pos(s.x).pos(s.y).u8(s.packed_4);
                for p in &s.pairs {
                    w.bytes(p);
                }
                &mut w
            }
        };
    }
    for b in &c.blocks {
        w.u8(b.b_68).u8(b.b_69).u8(b.b_6e).u8(b.b_6f).u32(b.v_64).gang_bytes(b.v_6a).u8(b.b_78).gang_bytes(b.v_79);
        for t in &b.tiles {
            tile(&mut w, t);
        }
    }
    w.u32(c.cart.len() as u32);
    for a in &c.cart {
        for l in &a.lists {
            w.u8(l.len() as u8);
        }
        for e in a.lists.iter().flatten() {
            w.bytes(e);
        }
    }
    w.0
}

/// The chunks this module can serialise for a game state, as `(id, bytes)`.
pub fn game_chunks(g: &GameState) -> Vec<(u8, Vec<u8>)> {
    vec![
        (24, version(&g.version)),
        (25, settings(&g.settings)),
        (0, chunk0(&g.chunk0)),
        (3, block_maps(&g.block_maps)),
        (11, chunk11(&g.chunk11)),
        (13, street_names(&g.street_names)),
        (16, chunk16(&g.chunk16)),
        (19, chunk19(&g.chunk19)),
        (20, chunk20(&g.chunk20)),
        (21, chunk21(&g.chunk21)),
        (23, chunk23(&g.chunk23)),
        (18, last_week_report(&g.report, g.layout)),
        (1, economy(&g.economy)),
        (2, city(&g.city)),
    ]
}

/// Object chunks 5–10, 14, 15, 22 in the given layout (inverse of [`objects::chunks::Objects::parse`]).
pub fn object_chunks(o: &objects::chunks::Objects, layout: Layout) -> Vec<(u8, Vec<u8>)> {
    use objects::Wr;
    fn b<T: Wr>(v: &T) -> Vec<u8> {
        let mut w = Vec::new();
        v.wr(&mut w);
        w
    }
    let fmt = match layout {
        Layout::Scenario => objects::Format::Scenario,
        Layout::Saved => objects::Format::Save,
    };
    objects::with_format(fmt, || {
        let mut v = vec![
            (5, b(&o.chunk5)),
            (6, b(&o.chunk6)),
            (7, b(&o.chunk7)),
            (9, b(&o.chunk9)),
            (10, b(&o.chunk10)),
            (14, b(&o.chunk14)),
            (15, b(&o.chunk15)),
            (22, b(&o.chunk22)),
        ];
        // a Fan V2 file of two gangs has no chunk 8 (run 82 ab)
        v.extend(o.chunk8.as_ref().map(|g| (8, b(g))));
        v.extend(o.more_gangs.iter().enumerate().map(|(k, g)| (objects::chunks::GANG_CHUNK_MORE + k as u8, b(g))));
        v
    })
}

mod refs_w {
    //! Chunk 12 (inverse of [`crate::save::refs`]).
    use super::W;
    use crate::save::refs::*;

    pub(super) struct R {
        pub w: W,
        pub scenario: bool,
    }

    impl R {
        fn opt(&mut self, v: &Option<u32>) {
            match v {
                None => self.w.u32(0),
                Some(id) => self.w.u32(1).u32(*id),
            };
        }
        /// `i32 n; n × u32`.
        fn ids(&mut self, v: &[u32]) {
            self.w.u32(v.len() as u32);
            for &id in v {
                self.w.u32(id);
            }
        }
        fn tiles(&mut self, v: &[[u16; 2]]) {
            self.w.u32(v.len() as u32);
            for t in v {
                self.w.pos(t[0]).pos(t[1]);
            }
        }
        fn actor(&mut self, a: &ActorRefs) {
            self.opt(&a.f_48);
            self.w.u8(a.count);
            for &id in &a.f_2c {
                self.w.u32(id);
            }
        }
        fn route(&mut self, r: &RouteRefs) {
            for s in &r.steps {
                self.opt(&s.target);
            }
            self.opt(&r.f_1c);
        }
        fn routes(&mut self, rs: &[RouteRefs]) {
            for r in rs {
                self.route(r);
            }
        }
        fn civ(&mut self, c: &CivRefs) {
            self.actor(&c.person.actor);
            if let Some(r) = &c.person.route {
                self.route(r);
            }
            self.opt(&c.f_68);
        }
        fn t11(&mut self, p: &Type11Refs) {
            self.civ(&p.civ);
            self.routes(&p.routes);
            self.opt(&p.f_88);
            self.opt(&p.f_8c);
        }
        fn t12(&mut self, p: &Type12Refs) {
            self.t11(&p.base);
            for m in &p.members {
                self.t11(m);
            }
            self.opt(&p.f_a);
            if let Some(v) = &p.vehicle {
                self.vehicle(v);
            }
            self.opt(&p.f_b);
        }
        fn t19(&mut self, p: &Type19Refs) {
            self.civ(&p.civ);
            if self.scenario {
                self.w.u32(p.f_70.unwrap_or(0));
            } else {
                self.opt(&p.f_70);
            }
        }
        fn t23(&mut self, p: &Type23Refs) {
            self.civ(&p.civ);
            for m in &p.members {
                self.t19(m);
            }
            self.w.u32(p.events.len() as u32);
            for &(a, b) in &p.events {
                self.w.u32(a).u32(b);
            }
        }
        fn hood_base(&mut self, p: &HoodBaseRefs) {
            self.civ(&p.civ);
            self.routes(&p.routes);
            self.opt(&p.f_74);
            self.opt(&p.f_78);
            self.opt(&p.f_a4);
        }
        fn hood(&mut self, p: &HoodRefs) {
            self.hood_base(&p.base);
            self.opt(&p.f_bc);
            self.opt(&p.f_c0);
        }
        fn t1a(&mut self, p: &Type1ARefs) {
            self.hood_base(&p.base);
            self.routes(&p.routes);
            self.opt(&p.f_f4);
        }
        fn t1b(&mut self, p: &Type1BRefs) {
            self.hood_base(&p.base);
            self.ids(&p.ids_ac);
            for i in &p.items {
                self.opt(i);
            }
            for &id in &p.pairs {
                self.w.u32(id);
            }
            self.routes(&p.routes);
        }
        fn t1c(&mut self, p: &Type1CRefs) {
            self.hood(&p.base);
            for h in &p.hoods {
                self.hood(h);
            }
            self.opt(&p.f_154);
            self.routes(&p.routes);
        }
        fn t1f(&mut self, p: &Type1FRefs) {
            self.t1c(&p.base);
            for pl in p.plans_a.iter().chain(&p.plans_b) {
                if let Some(h) = &pl.head {
                    self.opt(h);
                }
                self.opt(&pl.f_58);
                self.opt(&pl.f_6c);
            }
            for (a, b) in &p.slots {
                self.opt(a);
                self.opt(b);
            }
            for h in p.hoods_a.iter().chain(&p.hoods_b) {
                self.hood(h);
            }
            for h in &p.type1c {
                self.t1c(h);
            }
            for v in &p.vehicles {
                self.vehicle(v);
            }
        }
        fn any_hood(&mut self, h: &AnyHoodRefs) {
            match h {
                AnyHoodRefs::T1A(p) => self.t1a(p),
                AnyHoodRefs::T1B(p) => self.t1b(p),
                AnyHoodRefs::T1C(p) => self.t1c(p),
                AnyHoodRefs::T1D(p) => self.hood(p),
                AnyHoodRefs::T1F(p) => self.t1f(p),
            }
        }
        fn vehicle(&mut self, v: &VehicleRefs) {
            self.ids(&v.ids_28);
            self.opt(&v.f_134);
            self.opt(&v.f_138);
            self.opt(&v.f_148);
        }
        fn tree_node(&mut self, n: &TreeNodeRefs) {
            self.opt(&n.f_10);
            for ch in &n.children {
                self.tree_node(ch);
            }
            self.ids(&n.ids_20);
            if let Some(v) = &n.f_8 {
                self.opt(v);
            }
            if let Some(v) = &n.court_case {
                self.opt(v);
            }
        }
        fn gang(&mut self, g: &GangRefs) {
            self.hood_base(&g.base);
            self.tiles(&g.tiles_1dc);
            self.tiles(&g.tiles_1fc);
            self.tiles(&g.tiles_21c);
            if let Some(p) = &g.t1a {
                self.t1a(p);
            }
            if let Some(p) = &g.t1b {
                self.t1b(p);
            }
            for p in g.t1f_a.iter().chain(&g.t1f_b) {
                self.t1f(p);
            }
            for p in &g.t1c {
                self.t1c(p);
            }
            for p in g.hoods_a.iter().chain(&g.hoods_b) {
                self.hood(p);
            }
            for p in &g.any {
                self.any_hood(p);
            }
            for v in &g.vehicles {
                self.vehicle(v);
            }
            for p in &g.paths {
                self.opt(&p.f_4);
                self.ids(&p.ids_c);
            }
            self.opt(&g.tree.f_4);
            if let Some(n) = &g.tree.root {
                self.tree_node(n);
            }
            self.tiles(&g.tiles_23c);
            self.tiles(&g.tiles_25c);
        }
        fn stats(&mut self, s: &StatsRefs) {
            for v in &s.deliveries {
                self.vehicle(v);
            }
            self.opt(&s.f_88);
        }
        fn links(&mut self, l: &[EventLink]) {
            self.w.u8(l.len() as u8);
            for e in l {
                self.w.u8(e.b).u32(e.unused).u32(e.id);
            }
        }
        fn event(&mut self, e: &CrimeEventRefs) {
            self.opt(&e.f_2c);
            self.opt(&e.f_30);
            self.opt(&e.f_34);
            self.links(&e.links_3c);
            self.opt(&e.f_44);
            self.w.u8(e.ids_10.len() as u8);
            for &id in &e.ids_10 {
                self.w.u32(id);
            }
            self.links(&e.links_1c);
        }
        fn t21(&mut self, p: &Type21Refs) {
            self.civ(&p.civ);
            for e in &p.events {
                self.event(e);
            }
            for x in p.type12.iter().flatten() {
                self.t12(x);
            }
            for x in &p.type11 {
                self.t11(x);
            }
            self.ids(&p.ids_70);
            for v in &p.vehicles {
                self.vehicle(v);
            }
            for l in &p.grid {
                self.ids(l);
            }
            for l in p.items.iter().flatten() {
                self.ids(l);
            }
        }
        fn t22(&mut self, p: &Type22Refs) {
            self.civ(&p.civ);
            for e in &p.events {
                self.event(e);
            }
            for x in &p.type14 {
                self.t12(x);
            }
            for x in &p.type13 {
                self.t11(x);
            }
            self.ids(&p.ids_b0);
            for v in &p.vehicles {
                self.vehicle(v);
            }
        }
        fn object(&mut self, o: &ObjectRefs) {
            match o {
                ObjectRefs::Actor(a) => self.actor(a),
                ObjectRefs::Civ(p) => self.civ(p),
                ObjectRefs::T11(p) | ObjectRefs::T13(p) => self.t11(p),
                ObjectRefs::T12(p) | ObjectRefs::T14(p) => self.t12(p),
                ObjectRefs::T19(p) => self.t19(p),
                ObjectRefs::Hood(p) => self.any_hood(p),
                ObjectRefs::Gang(p) => self.gang(p),
                ObjectRefs::T21(p) => self.t21(p),
                ObjectRefs::T22(p) => self.t22(p),
                ObjectRefs::T23(p) => self.t23(p),
            }
        }
        pub(super) fn all(&mut self, r: &Refs, report: &crate::save::report::LastWeekReport, marker_people: &[u32]) {
            for t in &r.tiles {
                self.opt(&t.f_2c);
                self.opt(&t.f_30);
            }
            for c in r.residents.iter().chain(&r.t24) {
                self.civ(c);
            }
            for a in &r.actors {
                self.actor(a);
            }
            for c in r.t15.iter().chain(&r.t16) {
                self.civ(c);
            }
            for p in &r.t23 {
                self.t23(p);
            }
            for h in &r.hoods {
                self.hood(h);
            }
            for h in r.mixed_a.iter().chain(&r.mixed_b) {
                self.any_hood(h);
            }
            for (_, o) in &r.objects {
                self.object(o);
            }
            for (g, s) in &r.gangs {
                self.gang(g);
                self.stats(s);
            }
            if let Some(p) = &r.t22 {
                self.t22(p);
            }
            if let Some(p) = &r.t21 {
                self.t21(p);
            }
            if let Some(p) = &r.t20 {
                self.civ(p);
            }
            self.vehicle(&r.train);
            for v in r.trams.iter().chain(&r.trucks).chain(&r.cars) {
                self.vehicle(v);
            }
            // Each entry stores its kind again (taken from chunk 18), then its references.
            for (e, rr) in report.entries.iter().zip(&r.report) {
                self.w.u32(e.kind);
                match rr {
                    ReportRefs::Object(v) => self.opt(v),
                    ReportRefs::Id(v) | ReportRefs::Kind9(v) => {
                        self.w.u32(*v);
                    }
                    ReportRefs::Pair(a, b) => {
                        self.w.u32(*a).u32(*b);
                    }
                    ReportRefs::None => {}
                }
            }
            self.ids(&r.g_1e4);
            // the chunk-20 markers' people, uncounted (0x5215D0; `refs::parse_with_markers`)
            for &v in marker_people {
                self.w.u32(v);
            }
            for v in r.t7219.iter().chain(&r.g_2554) {
                self.opt(v);
            }
            for (_, a, b) in &r.slots {
                self.opt(a);
                self.opt(b);
            }
            for l in r.players.iter().flatten() {
                self.ids(l);
            }
        }
    }
}

/// Chunk 12 (references between objects). Needs `g` for the layout and the report entries of chunk 18, whose
/// kinds the chunk stores again.
pub fn refs(r: &super::refs::Refs, g: &GameState) -> Vec<u8> {
    let mut w = refs_w::R { w: W::default(), scenario: g.layout == Layout::Scenario };
    w.all(r, &g.report, &g.chunk20.people);
    w.w.0
}

/// All 25 chunks of `s` serialised from the parsed structs, as `(id, bytes)`.
pub fn all_chunks(s: &Save) -> Vec<(u8, Vec<u8>)> {
    let mut typed = game_chunks(&s.game);
    typed.push((4, names_used(&s.names_used)));
    typed.extend(object_chunks(&s.objects, s.game.layout));
    typed.push((12, refs(&s.refs, &s.game)));
    typed
}

/// Chunk list for writing `s`: every chunk serialised from the structs; only the order and the container flags
/// (0 in saves / scenarios, 1 in tutorials) are taken from `s.raw`.
///
/// A large city ([`super::is_large_city`]) is written in the Fan V2 layout (wide fields, chunk 2 under the id
/// [`super::CHUNK2_V2`], chunk 0 under [`super::CHUNK0_V2`]); its file also needs the Fan block's format record ([`crate::save::write::save_file`]).
pub fn chunks(s: &Save) -> Vec<crate::chunks::Chunk> {
    let wide = s.is_wide();
    let typed = super::with_gangs(s.gang_count(), || super::with_wide(wide, || all_chunks(s)));
    in_raw_order(&s.raw, typed, wide)
}

/// The typed chunks in the order (and with the container flags) of `raw`; the Fan gang chunks of gangs 4..
/// ([`objects::chunks::GANG_CHUNK_MORE`], in no original file's order) right after chunk 9 with its flags.
fn in_raw_order(raw: &[crate::chunks::Chunk], mut typed: Vec<(u8, Vec<u8>)>, wide: bool) -> Vec<crate::chunks::Chunk> {
    let mut out = Vec::with_capacity(typed.len());
    for c in raw {
        let Some(i) = typed.iter().position(|t| t.0 == c.id) else { continue };
        let id = if wide { super::v2_id_from_original(c.id) } else { c.id };
        out.push(crate::chunks::Chunk { id, flags: c.flags, data: typed.swap_remove(i).1 });
        if c.id == 9 {
            let mut more: Vec<(u8, Vec<u8>)> = Vec::new();
            while let Some(i) = typed.iter().position(|t| (objects::chunks::GANG_CHUNK_MORE..objects::chunks::GANG_CHUNK_MORE + 4).contains(&t.0)) {
                more.push(typed.swap_remove(i));
            }
            more.sort_by_key(|t| t.0);
            out.extend(more.into_iter().map(|(id, data)| crate::chunks::Chunk { id, flags: c.flags, data }));
        }
    }
    out
}

/// [`chunks`] that takes the save and frees its parts as soon as their chunks are written (the objects, then the
/// references, then the rest): the same chunks with a lower peak (run 82 k, gate P9: a Huge city's save structs are
/// about 30 MB).
pub fn chunks_owned(s: Save) -> Vec<crate::chunks::Chunk> {
    let wide = s.is_wide();
    let gangs = s.gang_count();
    let Save { raw, names_used: names, game, objects, refs: r } = s;
    let typed = super::with_gangs(gangs, || super::with_wide(wide, || {
        let mut typed = object_chunks(&objects, game.layout);
        drop(objects);
        typed.push((12, refs(&r, &game)));
        drop(r);
        typed.push((4, names_used(&names)));
        typed.extend(game_chunks(&game));
        typed
    }));
    drop(game);
    in_raw_order(&raw, typed, wide)
}

#[cfg(test)]
mod report_header_tests {
    use super::*;
    use crate::save::report::{Entry, LastWeekReport};

    /// Regression (run-10 soak): entries added during a week after loading a report with `x == count` (or with no
    /// entries) must not leave a stale header; the written chunk has to parse back to the same entries.
    #[test]
    fn report_entries_added_after_load_parse_back() {
        let entries = vec![
            Entry { kind: 6, v0: 6628, data: EntryData::Kind6 { b0: [1, 2], b1: [3; 5], v8: 7, bits_c: [0; 6], d: 4, e: 5, strings: None, id10: 0 } },
            Entry { kind: 1, v0: 99, data: EntryData::Plain { d: 1, e: 2 } },
            Entry { kind: 9, v0: 0, data: EntryData::Kind9 { v: 1234 } },
        ];
        for (x, y) in [(None, None), (Some(1), None), (Some(0), None), (Some(3), None), (Some(1), Some(9))] {
            let r = LastWeekReport {
                phrases: Some(vec![b"p".to_vec(); 13]),
                x,
                y,
                entries: entries.clone(),
                pairs: vec![],
                v_320: 0,
                v_324: 0,
                block_20: vec![0; 0x300],
            };
            let back = crate::save::report::parse(&last_week_report(&r, Layout::Saved), Layout::Saved).unwrap();
            assert_eq!(back.entries, entries, "x {x:?} y {y:?}");
            let want = if y.is_some() { (x, y) } else { (Some(3), None) };
            assert_eq!((back.x, back.y), want);
        }
    }
}
