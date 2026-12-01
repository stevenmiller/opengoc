// SPDX-License-Identifier: GPL-3.0-or-later
//! `Gangster_from_lieutenant` 0x4D9E10 (helper run11 "income"): the lieutenant week 0x48E140 turns a lieutenant
//! (0x1F) who runs a business (`+0x150` bit 0) into a gangster (0x1C): `operator new(0x160)`, `Hood1C_ctor`
//! 0x4C3760, then this function with the lieutenant; the new gangster goes to the gang's `+0x1BC` (0x45C970) and
//! the lieutenant is taken out (vt `+8`).
//!
//! Steps (decompiler; emulator golden `crates/sim/tests/run11_lt_to_gangster.rs`):
//! 1. `Hood_copy_from_lieutenant` 0x6F8C60: the hood part of the lieutenant (hood base, skills, weapon, `+0xB8`,
//!    `+0x28` bits 5-6); type byte `+0x0A` = 0x1C.
//! 2. Its own hood list `+0x114` (count `+0x120`) freed and emptied (fresh from the ctor: empty anyway).
//! 3. `+0x134`, `+0x138`, `+0x13C` copied; `+0x150` bits 2 / 3, then bit 0, from the lieutenant (other bits as
//!    the ctor left them: 0); the route queue copied (`OrderQueue_copy` 0x569660 of `+0x140`).
//! 4. Bit 0 set: the tile at his position `+4 / +6`; a building of kind 1..11 gets him as controller (tile vt
//!    `+0xAC`, see [`take_over_tile`]).
//! 5. The message list `+0x158` copied (0x514990), `+0xBC` (his lieutenant) = 0.
//! 6. With a current order `+0x54` whose head goal has kind 2 and `+0x11` 1 / 2: `+0x11` = 0, anim `+0x59` =
//!    `Sprite_anim_index(+0x58, 0)`.
//! 7. vt `+0x9C` (attitudes; the callers' `refresh_attitudes`).
//!
//! The garage (`+0xCC`) stays as the ctor made it (empty); `+0xC0` (his own lieutenant link, a World link here)
//! comes over with the hood part (emulator). Not modelled here: the World side (links, retire, the gang list).

use formats::save::objects::person::{Type1C, Type1F};

/// The new 0x1C record made from lieutenant `l` (steps 1-3, 5, 6). `anim0` = `Sprite_anim_index(+0x58, 0)`
/// (the caller passes `tick::people::anim_index(actions, +0x58, 0)`); `head_goal_kind` = kind of the head goal of
/// his current order (`None`: no order or no goal).
pub fn gangster_from_lieutenant(l: &Type1F, head_goal_kind: Option<u8>, anim0: u8) -> Type1C {
    let src = &l.base;
    let mut hood = src.base.clone();
    let p = &mut hood.base.base.base;
    p.base.base.kind = 0x1C;
    let has_order = p.route.is_some();
    if has_order && head_goal_kind == Some(2) && matches!(p.base.base.f_11, 1 | 2) {
        p.base.base.f_11 = 0;
        p.anim = anim0;
    }
    Type1C {
        garage: formats::save::objects::vehicle::Garage { f_4: 0, cars: vec![], trucks: vec![] },
        base: hood,
        f_134: src.f_134,
        f_138: src.f_138,
        f_13c: src.f_13c,
        hoods: vec![],
        routes: src.routes.clone(),
        b_0: src.b_0 & 0x0D,
    }
}

/// Step 4: whether the business tile at the new gangster's position is taken over (`+0x150` bit 0 and a tile of
/// kind 1..11 there; tile vt `+0xAC`(him) then makes him the controller `+0x2C`).
pub fn take_over_tile(b_0: u8, tile_kind: Option<u8>) -> bool {
    b_0 & 1 != 0 && tile_kind.is_some_and(|k| (1..12).contains(&k))
}
