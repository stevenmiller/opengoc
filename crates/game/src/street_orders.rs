// SPDX-License-Identifier: GPL-3.0-or-later
//! The street view's direct orders (docs/systems/ui.md "Street view (type 2)", order buttons): the hood selection, the column
//! of order buttons Kill / Assault / Tail / Go to / Flee / Cancel (zones 0x19D..0x1A2) and the orders they give.
//!
//! Original (run 24 piece Q, Ghidra copy 16):
//! - Window fields: `+0x19C` / `+0x1A0` column top-left on the screen (x = −1: hidden), `+0x1A4` / `+0x1A8` its
//!   size = frame 4 of `WindowIcons.spr` (bank 0x80CA24; `StreetView_ctor` 0x706E30), `+0x1AC..+0x1B1` one state
//!   byte per button (0 up, 1 down, 2 disabled), `+0x1E0` the order mode (−1 none, 0 Kill … 4 Flee).
//! - `StreetView_draw` 0x7074E0: frame 4 at (x, y); for button i (i < 5, 22 px apart) state 1 draws frame
//!   0x26 + i, state 2 frame 0x2C at (x + 4, y + 4 + 22 i).
//! - `StreetView_hit_test` 0x70BC00 (screen coordinates): x in [x + 4, x + 0x1A], y ≥ y + 4, then the first band
//!   with y < y + 0x1A + 22 i is button i → zone 0x19D + i, or 0xB when its state is 2 (tooltips 50..55 at
//!   (x + 0x22, y + 4 + 22 i): [`Column::tooltip`], main.rs `tips_at`).
//! - `StreetView_update` 0x709380: each frame the states that are not 2 become 0 and the mode's button 1; zones
//!   0x19D..0x1A1 set the mode 0..4; 0x1A2 (Cancel) hides the column (0x70DA90(0)), frees the name balloons and
//!   empties the selection (gang `+0x2DC`, every member's `+0x84` bits 12–16 cleared, `+0x31C` = 0, `+0x320` /
//!   `+0x322` = −1, `+0x328` = 0). Mode 4 (Flee) acts at once: 0x70D680, then 0x70DA90(0).
//! - `0x70DA90(1)` opens the column at the cursor, kept inside the view (`+0xA8..+0xB4`) and moved beside the clock
//!   panel (0x7C0020) when it would cover it (the front end has no clock panel); `0x70DA90(0)` hides it and sets
//!   the mode to −1.
//! - The map click 0x708470: a click on a person of class 0x1A..0x1F (0x712D30), alive, of the player's gang
//!   (`+0x84 & 0x1F` = gang `+0xF8`) empties the selection unless Ctrl is held, toggles him (0x70C0D0: 0x1C
//!   without `+0x150` bit 0, 0x1D, 0x1F; not arrested; added with `+0x84` bits 12–16 = 1, count `+0x328` + 1;
//!   removed again when already selected) and opens the column at the cursor. In modes 0..2 a click on another
//!   person (his name balloon, or a double click on him) gives the order (0x70C6D0: classes 0x10..0x24, target
//!   gang `+0x31C`); in mode 3 a click on the ground inside the map sets gang `+0x320..+0x325` and gives Go to
//!   (0x70D2F0).
//! - The order makers (single player branch): 0x70C780 Kill = type 0x1A, 0x70CB40 Assault = 0x18, 0x70CF00 Tail =
//!   0x1D (flags | 2, place = the target's `+4..+9`, target `+0x18`), 0x70D2F0 Go to = type 0, flags | 2, the
//!   clicked place, 0x70D680 Flee = type 0, flags | 0x112. Each first drops dead / arrested hoods from the
//!   selection, builds a template (`ReportObject_ctor` 0x566900(0, 1)) and hands it to 0x6DA370 with the
//!   selection, then empties the selection.
//! - 0x6DA370: the selection's leaders in order (a 0x1D: his gangster `+0xBC`, skipped without one; 0x1C / 0x1F:
//!   himself); a Kill is refused for a leader whose weapon `+0xC4` is not a gun (1, 2, 3, 9, 10; speech 9 when it
//!   is the player's gang); otherwise the group = the selected hoods of his `+0x114` (list order) then himself
//!   when selected, and 0x6DA6D0(group, template).
//! - 0x6DA6D0 (single player): dead / arrested members dropped; one leader (0x1C / 0x1F) in the group who is in a
//!   car (slot `+0xA4`) takes a copy of the order with flag 0x80 (`Gangster_take_order` 0x4C8A70); otherwise the
//!   group becomes one squad (first lieutenant, else the first member, made a new 0x1C gangster; the others join
//!   his `+0x114` with `+0xBC` = him; the old squads of the members' leaders are taken apart first) and its leader
//!   takes the order copy (flag 0x80; type 0: `Pos_nearest_free_tile`), `+0x150` = (& ~8) | 4, speech 8 or
//!   '1' + rand() % 3.
//!
//! Front end: [`give`] drops dead / arrested hoods, builds the template and hands the selection to
//! `sim::street_order::give` (0x6DA370 + 0x6DA6D0, emulator golden run 24 piece S); its speeches are played from
//! `World::speech_events`. The map click (name balloons `+0x1D4`, 0x70E340 / 0x710900; building label; single /
//! double click; the order on a target only from a click on his balloon or a double click on him) is
//! `street_balloons::map_click`, run on the press and again every frame the press is held still (run 74 a).

use crate::gfx::{Art, Frame};
use formats::save::objects::Pos;
use sim::world::{ObjId, World};

/// Zones of the buttons (`StreetView_hit_test` 0x70BC00).
pub const ZONE_KILL: i32 = 0x19D;
/// Flee, the last of the five modes.
pub const ZONE_FLEE: i32 = 0x1A1;
pub const ZONE_CANCEL: i32 = 0x1A2;
/// The zone of a disabled button.
pub const ZONE_DISABLED: i32 = 0xB;
/// `WindowIcons.spr` frames: the column, the pressed buttons 0x26 + i, a disabled button.
const FRAME_COLUMN: usize = 4;
const FRAME_DOWN: usize = 0x26;
const FRAME_DISABLED: usize = 0x2C;
/// Button pitch and the button area inside the column.
const STEP: i32 = 0x16;
const INSET: i32 = 4;
const RIGHT: i32 = 0x1A;

/// The order modes (`+0x1E0`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Kill = 0,
    Assault = 1,
    Tail = 2,
    GoTo = 3,
    Flee = 4,
}

impl Mode {
    fn from(i: i32) -> Option<Mode> {
        Some(match i {
            0 => Mode::Kill,
            1 => Mode::Assault,
            2 => Mode::Tail,
            3 => Mode::GoTo,
            4 => Mode::Flee,
            _ => return None,
        })
    }

    /// The mode of a network command (0 Kill .. 4 Flee).
    pub(crate) fn from_index(i: u8) -> Option<Mode> {
        Mode::from(i32::from(i))
    }

    /// The order type the mode's maker gives (0x70C780, 0x70CB40, 0x70CF00, 0x70D2F0, 0x70D680).
    pub fn order_type(self) -> u8 {
        match self {
            Mode::Kill => 0x1A,
            Mode::Assault => 0x18,
            Mode::Tail => 0x1D,
            Mode::GoTo | Mode::Flee => 0,
        }
    }

    /// The mode picks a person (0x70C6D0 runs only for modes 0..2).
    pub fn wants_person(self) -> bool {
        matches!(self, Mode::Kill | Mode::Assault | Mode::Tail)
    }
}

/// The column of order buttons and the mode (window `+0x19C..+0x1B1`, `+0x1E0`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Column {
    /// Top-left in UI-layer pixels; `x == -1` = hidden.
    pub x: i32,
    pub y: i32,
    /// `+0x1A4` / `+0x1A8`: size of `WindowIcons.spr` frame 4.
    pub w: i32,
    pub h: i32,
    /// `+0x1AC..+0x1B1`.
    pub state: [u8; 6],
    pub mode: Option<Mode>,
}

impl Column {
    /// As `StreetView_ctor` leaves it: hidden at (−1, 0), the size of frame 4, every button up, no mode.
    pub fn new(art: &Art) -> Column {
        let (w, h) = art.icons.get(FRAME_COLUMN).map_or((30, 140), |s| (i32::from(s.w), i32::from(s.h)));
        Column { x: -1, y: 0, w, h, state: [0; 6], mode: None }
    }

    pub fn visible(&self) -> bool {
        self.x != -1
    }

    /// `0x70DA90(1)`: the column at the cursor (mx, my), kept inside the view rectangle (left, top, right, bottom).
    pub fn open_at(&mut self, mx: i32, my: i32, view: (i32, i32, i32, i32)) {
        let (l, t, r, b) = view;
        self.x = mx.max(l);
        self.y = my.max(t);
        if r < self.x + self.w {
            self.x = r - self.w;
        }
        if b < self.y + self.h {
            self.y = b - self.h;
        }
        self.x = self.x.max(l);
        self.y = self.y.max(t);
    }

    /// Open from the physical street view. The map keeps frame pixels at 2x, but the buttons, clock and
    /// column bounds all belong to the UI layer. Return the logical client for the clock-avoidance clamp.
    pub fn open_on_street(&mut self, mx: i32, my: i32, view: (i32, i32, i32, i32), scale: crate::uiscale::Scale) -> (i32, i32, i32, i32) {
        // the client's edges back on the UI layer (rounded inwards: the client was rounded outwards from them)
        let view = scale.edges_inner(view);
        let (x, y) = scale.to_logical((mx, my));
        self.open_at(x, y, view);
        view
    }

    /// Hit the UI-layer column from a physical map point (the street's input path).
    pub fn hit_frame(&self, x: i32, y: i32, scale: crate::uiscale::Scale) -> Option<i32> {
        let (x, y) = scale.to_logical((x, y));
        self.hit(x, y)
    }

    /// The clock avoidance in 0x70DA90: touching rectangles count as overlap. Put the column beside the
    /// clock, on the side facing the screen centre, then clamp it to the street client again.
    pub fn avoid_clock(&mut self, clock: (i32, i32, i32, i32), screen_width: i32, view: (i32, i32, i32, i32)) {
        if !self.visible() {
            return;
        }
        let (x, y, w, h) = clock;
        if self.x + self.w < x || x + w < self.x || y + h < self.y || self.y + self.h < y {
            return;
        }
        self.x = if x < screen_width / 2 { x + w + 1 } else { x - self.w - 1 };
        let (l, t, r, b) = view;
        self.x = self.x.max(l).min(r - self.w);
        self.y = self.y.max(t).min(b - self.h);
    }

    /// `0x70DA90(0)`: hidden, no mode.
    pub fn close(&mut self) {
        self.x = -1;
        self.mode = None;
    }

    /// The per-frame state refresh of `StreetView_update` 0x709380 (only while the column is shown).
    pub fn refresh(&mut self) {
        if !self.visible() {
            return;
        }
        for s in self.state.iter_mut().take(5) {
            if *s != 2 {
                *s = 0;
            }
        }
        if let Some(m) = self.mode {
            self.state[m as usize] = 1;
        }
    }

    /// `StreetView_hit_test` 0x70BC00, the column part: the zone under the screen point, or None.
    pub fn hit(&self, mx: i32, my: i32) -> Option<i32> {
        #[cfg(feature = "mods")]
        if crate::mods_glue::hud_active() { return None; } // the hidden old column cannot take map clicks
        if self.x < 0 || mx < self.x + INSET || mx > self.x + RIGHT || my < self.y + INSET {
            return None;
        }
        (0..6).find(|&i| my < self.y + RIGHT + STEP * i).map(|i| if self.state[i as usize] == 2 { ZONE_DISABLED } else { ZONE_KILL + i })
    }

    /// The tooltip of the button under (mx, my) (0x70BC00 requests it with 0x42B4C0 even for a disabled button):
    /// Kill..Cancel = ids 0x32..0x37 at (x + 0x22, y + 4 + 22 i) (the button's top, right of the column).
    pub fn tooltip(&self, mx: i32, my: i32) -> Option<(u16, (i32, i32))> {
        if self.x < 0 || mx < self.x + INSET || mx > self.x + RIGHT || my < self.y + INSET {
            return None;
        }
        (0..6).find(|&i| my < self.y + RIGHT + STEP * i).map(|i| (0x32 + i as u16, (self.x + 0x22, self.y + INSET + STEP * i)))
    }

    /// The column's part of `StreetView_draw` 0x7074E0.
    pub fn draw(&self, f: &mut Frame, art: &Art) {
        if !self.visible() {
            return;
        }
        #[cfg(feature = "mods")]
        if crate::mods_glue::hud_active() { return; }
        if let Some(s) = art.icons.get(FRAME_COLUMN) {
            f.sprite(&art.rgb, s, self.x, self.y);
        }
        for i in 0..5 {
            let fr = match self.state[i] {
                1 => FRAME_DOWN + i,
                2 => FRAME_DISABLED,
                _ => continue,
            };
            if let Some(s) = art.icons.get(fr) {
                f.sprite(&art.rgb, s, self.x + INSET, self.y + INSET + STEP * i as i32);
            }
        }
    }

    #[cfg(feature = "mods")]
    pub fn docked_tooltip(&self, mx: i32, my: i32, w: i32, h: i32) -> Option<(u16, (i32, i32))> {
        if !self.visible() { return None; }
        let (x, y) = mods::hud_order_origin(w, h);
        (mx >= x && mx < x + 6 * STEP && my >= y && my < y + STEP)
            .then(|| (0x32 + ((mx - x) / STEP) as u16, (x + ((mx - x) / STEP) * STEP, y)))
    }

    /// Same six original sprites, laid in one row inside the HUD. The original column's mode,
    /// disabled state and `press_column` command path remain the sole authority.
    #[cfg(feature = "mods")]
    pub fn draw_docked(&self, f: &mut Frame, art: &Art) {
        if !self.visible() { return; }
        let Some(base) = art.icons.get(FRAME_COLUMN) else { return };
        let (x, y) = mods::hud_order_origin(f.w, f.h);
        let sw = usize::try_from(base.w).unwrap_or(0);
        for i in 0..6usize {
            if sw < 26 || usize::try_from(base.h).unwrap_or(0) < INSET as usize + STEP as usize * (i + 1) { break; }
            let mut pixels = Vec::with_capacity((STEP * STEP) as usize);
            for sy in (INSET + STEP * i as i32)..(INSET + STEP * (i as i32 + 1)) {
                let start = sy as usize * sw + INSET as usize;
                pixels.extend_from_slice(&base.pixels[start..start + STEP as usize]);
            }
            let tile = formats::spr::Sprite { w: STEP as i16, h: STEP as i16, x: 0, y: 0, frame_w: STEP as i16, frame_h: STEP as i16, pixels };
            f.sprite(&art.rgb, &tile, x + STEP * i as i32, y);
            if i < 5 {
                let fr = match self.state[i] { 1 => FRAME_DOWN + i, 2 => FRAME_DISABLED, _ => continue };
                if let Some(sp) = art.icons.get(fr) {
                    f.sprite(&art.rgb, sp, x + STEP * i as i32, y);
                }
            }
        }
    }
}

/// The street view's order state: the column and the selection (gang `+0x2DC`, in selection order).
#[derive(Clone, Debug)]
pub struct Orders {
    pub col: Column,
    pub sel: Vec<ObjId>,
    /// The name balloons and the building label (street_balloons.rs, window `+0x1D4`, `+0x14C..+0x174`).
    pub balloons: crate::street_balloons::Balloons,
    /// The double-click latch (0x765550).
    pub dbl: crate::street_balloons::DoubleClick,
    /// The lieutenant keys 1..8 (`StreetView_update`): the next member per key (window `+0x1F4 + 4 k`).
    pub lt_keys: [u32; 8],
    /// `Sound_not_valid` is due (0x70C6D0 refused a target; the front end plays it after the click).
    pub not_valid: bool,
    /// Window `+0x178`: the press is fresh (set every frame the left button is up, cleared by 0x708470 once it
    /// gets past the label and the balloons); only a fresh press tests the building label and the name balloons.
    pub fresh: bool,
    /// 0x7659E0 (input `+0xA58`): 0x708470 took the press (selection, popup, building window); `Input_poll_mouse`
    /// 0x765760 reports the button up until it is released, so the held press repeats nothing.
    pub swallow: bool,
}

/// What a click or a press did (for the strip message).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    /// A button was pressed (zone).
    Button(i32),
    /// A hood was selected (true) or deselected (false).
    Select(ObjId, bool),
    /// An order was given: the report.
    Order(Given),
}

/// The result of [`give`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Given {
    /// Go to and Flee share order type zero but need distinct confirmations.
    pub mode: Mode,
    /// The leaders who took the order.
    pub leaders: Vec<ObjId>,
    /// Leaders refused (Kill without a gun).
    pub refused: Vec<ObjId>,
}

/// Selection marker bits of `+0x84`.
const MARK_BITS: u32 = 0x1F000;

/// A street order made on a multiplayer view (selection, mode, target, place): the hook sends it to the host and
/// returns whether it took the order (single player and the editor set none).
pub(crate) type NetOrder = fn(Mode, &[ObjId], Option<ObjId>, Option<&Pos>) -> bool;

thread_local! {
    static NET_ORDER: std::cell::Cell<Option<NetOrder>> = const { std::cell::Cell::new(None) };
}

/// Sets or clears the multiplayer order hook of [`give`].
#[allow(dead_code)]
pub(crate) fn set_net_order(hook: Option<NetOrder>) {
    NET_ORDER.with(|h| h.set(hook));
}

pub(crate) fn kind(w: &World, id: ObjId) -> u8 {
    w.obj(id).class.type_id().unwrap_or(0)
}

pub(crate) fn f84(w: &World, id: ObjId) -> u32 {
    match &w.obj(id).data {
        sim::world::ObjData::Hood(h) => h.base.flags,
        sim::world::ObjData::T1C(c) => c.base.base.flags,
        sim::world::ObjData::T1F(f) => f.base.base.base.flags,
        _ => 0,
    }
}

fn set_f84(w: &mut World, id: ObjId, v: u32) {
    if let Some(hb) = sim::tick::people::hood_base_mut(&mut w.obj_mut(id).data) {
        hb.flags = v;
    }
}

/// Alive (life bits `+0x24 & 0x38000000` clear).
pub(crate) fn alive(w: &World, id: ObjId) -> bool {
    !w.is_removed(id) && w.obj(id).data.life_state().unwrap_or(0) == 0
}

/// Dead or arrested (`+0x24 & 0x38000000`, `+0x84 & 0x80`).
fn out(w: &World, id: ObjId) -> bool {
    !alive(w, id) || f84(w, id) & 0x80 != 0
}

/// 0x712D30 and the gang test of 0x708470: a hood class (0x1A..0x1F), alive, of gang `gang`.
pub fn is_own_hood(w: &World, id: ObjId, gang: u8) -> bool {
    (0x1A..=0x1F).contains(&kind(w, id)) && alive(w, id) && (f84(w, id) & 0x1F) as u8 == gang
}

impl Orders {
    pub fn new(art: &Art) -> Orders {
        Orders { col: Column::new(art), sel: Vec::new(), balloons: Default::default(), dbl: crate::street_balloons::DoubleClick::system(), lt_keys: [0; 8], not_valid: false, fresh: true, swallow: false }
    }

    /// Empties the selection, clearing the members' marker bits (the loops of 0x708470 / Cancel / 0x70C780).
    pub fn clear(&mut self, w: &mut World) {
        for id in std::mem::take(&mut self.sel) {
            if !w.is_removed(id) {
                let v = f84(w, id) & !MARK_BITS;
                set_f84(w, id, v);
            }
        }
    }

    /// 0x70C0D0(hood, 0): adds a selectable hood (0x1C, 0x1D, 0x1F; alive, not arrested) with marker bits 1, or
    /// removes him when already selected. Returns whether he is selected now.
    pub fn toggle(&mut self, w: &mut World, id: ObjId) -> Option<bool> {
        if !matches!(kind(w, id), 0x1C | 0x1D | 0x1F) || out(w, id) {
            return None;
        }
        let v = f84(w, id);
        if v & MARK_BITS == 0 || !self.sel.contains(&id) {
            set_f84(w, id, v & !MARK_BITS | 0x1000);
            if !self.sel.contains(&id) {
                self.sel.push(id);
            }
            Some(true)
        } else {
            self.sel.retain(|&x| x != id);
            set_f84(w, id, v & !MARK_BITS);
            Some(false)
        }
    }

    /// A button zone pressed (`StreetView_update` 0x709380): Kill..Flee set the mode, Cancel hides the column and
    /// empties the selection.
    pub fn press(&mut self, w: &mut World, zone: i32) {
        match zone {
            0x19D..=0x1A1 => self.col.mode = Mode::from(zone - ZONE_KILL),
            ZONE_CANCEL => {
                self.col.close();
                self.clear(w);
            }
            _ => {}
        }
    }
}

/// A network street order: the selection marks of `people`, as [`Orders::toggle`] adds each one (0x70C0D0).
/// Clears every person's selection marks and returns them (a multiplayer view compares its world without them).
#[allow(dead_code)]
pub(crate) fn take_marks(w: &mut World) -> Vec<(ObjId, u32)> {
    let mut out = Vec::new();
    for i in 0..w.objects.len() {
        let id = ObjId(i as u32);
        if w.is_removed(id) || !matches!(kind(w, id), 0x1C | 0x1D | 0x1F) {
            continue;
        }
        let v = f84(w, id);
        if v & MARK_BITS != 0 {
            out.push((id, v));
            set_f84(w, id, v & !MARK_BITS);
        }
    }
    out
}

/// Puts back what [`take_marks`] took.
#[allow(dead_code)]
pub(crate) fn put_marks(w: &mut World, marks: &[(ObjId, u32)]) {
    for &(id, v) in marks {
        set_f84(w, id, v);
    }
}

pub(crate) fn mark(w: &mut World, people: &[ObjId]) {
    for &id in people {
        let v = f84(w, id);
        set_f84(w, id, v & !MARK_BITS | 0x1000);
    }
}

/// The order template of the mode's maker: type, flags and place (`ReportObject_ctor` 0x566900(0, 1) and the
/// fields 0x70C780 .. 0x70D680 set). Draws one order id.
pub fn template(next_id: &mut i16, mode: Mode, place: Option<Pos>) -> formats::save::objects::person::RouteHead {
    use sim::tick::people::{new_order, order_flags, set_order_flags};
    let mut h = new_order(next_id);
    h.f_10 = mode.order_type();
    let f = order_flags(&h) | if mode == Mode::Flee { 0x112 } else { 2 };
    set_order_flags(&mut h, f);
    if let Some(p) = place {
        h.pos_14 = p;
    }
    h
}

/// 0x70C780 .. 0x70D680 (single player) with 0x6DA370 / 0x6DA6D0: gives the mode's order to the selection and
/// empties it. `target` = the picked person (modes 0..2), `place` = the clicked map point (Go to). Takes one order
/// serial for the template whenever the maker runs (Kill / Assault / Tail only with a target, gang `+0x31C`), also
/// with an empty selection; the selection's orders take theirs in 0x6DA370 (`sim::street_order`).
pub fn give(w: &mut World, st: &mut sim::tick::TickState, sel: &mut Vec<ObjId>, mode: Mode, target: Option<ObjId>, place: Option<Pos>) -> Given {
    use sim::tick::people::{PeopleRun, TickData};
    let mut out_g = Given { mode, leaders: Vec::new(), refused: Vec::new() };
    // dead / arrested hoods leave the selection (their marker bits cleared)
    for &id in sel.iter() {
        if !w.is_removed(id) && out(w, id) {
            let v = f84(w, id) & !MARK_BITS;
            set_f84(w, id, v);
        }
    }
    sel.retain(|&id| !w.is_removed(id) && !out(w, id));
    let place = match (mode.wants_person(), target) {
        (true, Some(t)) => w.obj(t).data.entity().map(|e| e.pos.clone()),
        (true, None) => return out_g,
        _ => place,
    };
    // A multiplayer view: the order goes to the host as a live command and is given on every machine at the start
    // of a tick window (the game's multiplayer::commands::apply_live); the view itself only drops the selection.
    if !sel.is_empty() && NET_ORDER.with(|h| h.get()).is_some_and(|f| f(mode, sel, target, place.as_ref())) {
        for &id in sel.iter() {
            let v = f84(w, id) & !MARK_BITS;
            set_f84(w, id, v);
        }
        out_g.leaders = std::mem::take(sel);
        return out_g;
    }
    let sim::tick::TickState { map, anims, actions, sin, stubs, next_order_id, opts, unsaved, markers, vehicle_anims, .. } = st;
    let d = TickData { map, anims, actions, sin, vehicle_anims };
    *next_order_id = w.order_serial;
    let mut r = PeopleRun { d: &d, stubs, opts: opts.people, next_order_id, g_16f0: false, unsaved, markers };
    // the template (`operator_new` + 0x566900(0, 1)) is made after the selection is pruned and before its count
    // `+0x2E8` is tested: an empty selection takes the serial too (run 77 c, emulator: Flee / Go to / Assault with
    // nothing selected move 0x79D59C by one)
    let tpl = template(r.next_order_id, mode, place);
    if !sel.is_empty() {
        // 0x6DA370 / 0x6DA6D0 (run 24 piece S): sim::street_order
        let g = sim::street_order::give(w, &mut r, true, sel, &tpl, target);
        out_g.leaders = g.leaders;
        out_g.refused = g.refused;
    }
    w.order_serial = *r.next_order_id;
    sel.clear();
    out_g
}

/// A press on order button zone `z` (`StreetView_update` 0x709380): the mode, Cancel, or Flee at once.
pub fn press_column(o: &mut Orders, s: &mut crate::session::Session, z: i32) -> Act {
    o.press(&mut s.world, z);
    if o.col.mode == Some(Mode::Flee) {
        // StreetView_update: mode 4 runs 0x70D680 at once, then 0x70DA90(0)
        let g = give(&mut s.world, &mut s.tick, &mut o.sel, Mode::Flee, None, None);
        o.col.close();
        return Act::Order(g);
    }
    o.col.refresh();
    Act::Button(z)
}

/// The strip message for an act.
pub fn describe(a: &Act) -> Option<String> {
    let name = |mode| match mode {
        Mode::Kill => "Kill",
        Mode::Assault => "Assault",
        Mode::Tail => "Tail",
        Mode::GoTo => "Go to",
        Mode::Flee => "Flee",
    };
    Some(match a {
        Act::Button(z) => ["Kill: pick a target", "Assault: pick a target", "Tail: pick a target", "Go to: pick a place", "Flee", "Cancelled"]
            .get((z - ZONE_KILL) as usize)
            .copied()
            .unwrap_or("")
            .to_string(),
        Act::Select(_, true) => "Hood selected (Ctrl adds more)".to_string(),
        Act::Select(_, false) => "Hood deselected".to_string(),
        Act::Order(g) if g.leaders.is_empty() && !g.refused.is_empty() => format!("{}: no gun", name(g.mode)),
        Act::Order(g) if g.leaders.is_empty() => "No hood selected".to_string(),
        Act::Order(g) => {
            let n = g.leaders.len();
            let unit = if n == 1 { "squad" } else { "squads" };
            format!("{} order given to {n} {unit}", name(g.mode))
        }
    })
}

/// Test aid: clears `+0x150` bit 0 (runs a business) on the gangsters (0x1C) of `gang`. Every gangster of
/// Week 25.011 has it, and `Hood1C_tick` 0x4C3DD0 then only delivers his message and ticks his squad (run 30 J,
/// 2df6782): nobody of the player leaves his building. Without the bit a gangster away from his `+0x3E/+0x3F`
/// walks there (order 0x10) with his squad, so hoods of the player are out on the street after a few hundred ticks.
#[cfg(test)]
pub(crate) fn leave_businesses(w: &mut World, gang: u8) {
    for i in 0..w.objects.len() {
        let id = ObjId(i as u32);
        if !w.is_removed(id) && kind(w, id) == 0x1C && is_own_hood(w, id, gang) {
            if let sim::world::ObjData::T1C(t) = &mut w.obj_mut(id).data {
                t.b_0 &= !1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::Selection;

    fn game() -> Option<formats::GameDir> {
        formats::test_game_dir()
    }

    #[test]
    fn confirmations_identify_the_button_even_when_order_types_match() {
        for (i, name) in ["Kill", "Assault", "Tail", "Go to", "Flee"].iter().enumerate() {
            let mode = Mode::from(i as i32).unwrap();
            let title = |leaders| describe(&Act::Order(Given { mode, leaders, refused: vec![] })).unwrap();
            assert_eq!(title(vec![]), "No hood selected");
            assert_eq!(title(vec![ObjId(1)]), format!("{name} order given to 1 squad"));
            assert_eq!(title(vec![ObjId(1), ObjId(2)]), format!("{name} order given to 2 squads"));
        }
    }

    /// Column without art: 0x70DA90(1) keeps it inside the view, the hit test bands of 0x70BC00 (x 4..=0x1A,
    /// 22 px per button from y + 4), disabled buttons give zone 0xB, Cancel hides it and the mode.
    #[test]
    fn column_hit_test() {
        let mut c = Column { x: -1, y: 0, w: 30, h: 140, state: [0; 6], mode: None };
        assert_eq!(c.hit(10, 10), None);
        c.open_at(790, 590, (0, 0, 800, 575));
        assert_eq!((c.x, c.y), (770, 435));
        c.open_at(100, 50, (0, 0, 800, 575));
        assert_eq!((c.x, c.y), (100, 50));
        assert_eq!(c.hit(103, 60), None);
        assert_eq!(c.hit(104, 53), None);
        assert_eq!(c.hit(104, 54), Some(0x19D));
        assert_eq!(c.hit(126, 50 + 0x19), Some(0x19D));
        assert_eq!(c.hit(127, 60), None);
        assert_eq!(c.hit(110, 50 + 0x1A), Some(0x19E));
        assert_eq!(c.hit(110, 50 + 0x5C), Some(0x1A1));
        assert_eq!(c.hit(110, 50 + 0x87), Some(0x1A2));
        assert_eq!(c.hit(110, 50 + 0x88), None);
        c.state[2] = 2;
        assert_eq!(c.hit(110, 50 + 0x30), Some(ZONE_DISABLED));
        c.mode = Some(Mode::GoTo);
        c.refresh();
        assert_eq!(c.state, [0, 0, 2, 1, 0, 0]);
        c.close();
        assert!(!c.visible() && c.mode.is_none());
    }

    /// 0x70DA90's clock rectangle test and second client clamp. The clock can be dragged to either half of
    /// the screen; even touching its edge must move the column so its buttons remain accessible.
    #[test]
    fn column_avoids_the_clock() {
        let view = (4, 45, 796, 596);
        let mut c = Column { x: -1, y: 0, w: 30, h: 140, state: [0; 6], mode: None };
        c.avoid_clock((700, 500, 67, 88), 800, view);
        assert_eq!(c.x, -1);
        for (pointer, clock, expected) in [
            ((710, 510), (700, 500, 67, 88), (669, 456)),
            ((110, 110), (100, 100, 67, 88), (168, 110)),
            ((670, 360), (700, 500, 67, 88), (669, 360)), // both edges just touch
            ((669, 360), (700, 500, 67, 88), (669, 360)), // one pixel clear
            ((710, 359), (700, 500, 67, 88), (710, 359)),
            ((780, 510), (700, 500, 67, 88), (669, 456)), // overlap after the initial clamp
            ((20, 100), (0, 100, 790, 88), (766, 100)), // moved right, then clamped
            ((420, 100), (400, 100, 67, 88), (369, 100)), // midpoint belongs to right half
        ] {
            c.open_at(pointer.0, pointer.1, view);
            c.avoid_clock(clock, 800, view);
            assert_eq!((c.x, c.y), expected, "pointer {pointer:?}, clock {clock:?}");
        }
    }

    /// The 2x column must be beside the logical clock, inside the logical street client, and every pixel of
    /// each doubled button must hit that button. Previously it was drawn at 1x in the physical map pass.
    #[test]
    fn scaled_column_placement_and_all_button_hits() {
        for k in [1, 2] {
            let mut c = Column { x: -1, y: 0, w: 30, h: 140, state: [0; 6], mode: None };
            let sc = crate::uiscale::Scale::whole((800 * k, 600 * k), k);
            let view = c.open_on_street(710 * k, 510 * k, (4 * k, 45 * k, 796 * k, 596 * k), sc);
            c.avoid_clock((700, 500, 67, 88), 800, view);
            assert_eq!((c.x, c.y), (669, 456));
            for i in 0..6 {
                let p = (c.x + 10, c.y + 5 + STEP * i);
                for dx in 0..k {
                    for dy in 0..k {
                        assert_eq!(c.hit_frame(p.0 * k + dx, p.1 * k + dy, sc), Some(ZONE_KILL + i));
                    }
                }
            }
            assert!(c.hit_frame(710 * k, 510 * k, sc).is_none(), "the clock cannot hit the moved column");
        }
    }

    #[test]
    fn column_pixels_double_with_the_ui_layer() {
        let Some(g) = game() else { return };
        let art = Art::load(&g).unwrap();
        let mut c = Column::new(&art);
        c.open_at(669, 456, (4, 45, 796, 596));
        let mut one = Frame::ui(800, 600);
        c.draw(&mut one, &art);
        let mut two = Frame::new(1600, 1200);
        two.blit_scaled(&one, 2, false);
        let mut lit = 0;
        for y in c.y..c.y + c.h {
            for x in c.x..c.x + c.w {
                let pixel = one.px[(y * one.w + x) as usize];
                lit += usize::from(pixel != 0);
                for dy in 0..2 {
                    for dx in 0..2 {
                        assert_eq!(two.px[((y * 2 + dy) * two.w + x * 2 + dx) as usize], pixel);
                    }
                }
            }
        }
        assert!(lit > 1000, "the column must actually draw");
    }

    /// Run 73 l: the column's tooltips (0x70BC00 -> 0x42B4C0): ids 50..55 (Kill .. Cancel) at (x + 0x22, y + 4 +
    /// 22 i), also over a disabled button; none outside the column or while it is hidden. With the game's tooltip
    /// texts each id has its text (the order names).
    #[test]
    fn column_tooltips() {
        let mut c = Column { x: -1, y: 0, w: 30, h: 140, state: [0; 6], mode: None };
        assert_eq!(c.tooltip(110, 60), None);
        c.open_at(100, 50, (0, 0, 800, 575));
        assert_eq!(c.tooltip(110, 60), Some((50, (100 + 0x22, 54))));
        assert_eq!(c.tooltip(110, 50 + 0x1A), Some((51, (100 + 0x22, 54 + 22))));
        assert_eq!(c.tooltip(110, 50 + 0x5C), Some((54, (100 + 0x22, 54 + 88))));
        assert_eq!(c.tooltip(110, 50 + 0x87), Some((55, (100 + 0x22, 54 + 110))));
        assert_eq!(c.tooltip(110, 50 + 0x88), None);
        assert_eq!(c.tooltip(103, 60), None);
        assert_eq!(c.tooltip(127, 60), None);
        c.state[1] = 2;
        assert_eq!(c.tooltip(110, 50 + 0x1A).map(|t| t.0), Some(51));
        let Some(g) = game() else { return };
        let tips = crate::tooltip::Tooltips::load(&g);
        for id in 50..=55u16 {
            assert!(tips.text(id).is_some_and(|t| !t.is_empty()), "tooltip {id}");
        }
    }

    /// Headless render of the column (`WindowIcons.spr` frame 4 at the column's top-left; the mode's button as
    /// frame 0x26 + i at (x + 4, y + 4 + 22 i)). Writes `street_order_column.png` to the temp dir.
    #[test]
    fn column_render() {
        let Some(g) = game() else { return };
        let art = Art::load(&g).unwrap();
        if art.icons.len() <= FRAME_DISABLED {
            return;
        }
        let col = &art.icons[FRAME_COLUMN];
        let mut c = Column::new(&art);
        assert_eq!((c.w, c.h), (i32::from(col.w), i32::from(col.h)));
        // the hit bands run to y + 0x88: the column art is at least that tall
        assert!(c.h >= 0x88 && c.w > RIGHT, "column {}x{}", c.w, c.h);
        c.open_at(200, 100, (0, 0, 800, 575));
        let mut up = Frame::new(800, 600);
        c.draw(&mut up, &art);
        c.mode = Some(Mode::Assault);
        c.refresh();
        let mut down = Frame::new(800, 600);
        c.draw(&mut down, &art);
        let _ = std::fs::write(std::env::temp_dir().join("street_order_column.png"), platform::png::encode(&down.px, 800, 600));
        let drawn = |f: &Frame, x0: i32, y0: i32, x1: i32, y1: i32| (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| f.px[(y * f.w + x) as usize] != 0).count();
        assert!(drawn(&up, 200, 100, 200 + c.w, 100 + c.h) > (c.w * c.h) as usize / 2);
        assert_eq!(drawn(&up, 200 + c.w + 2, 100, 260 + c.w, 100 + c.h), 0);
        // only the Assault button's square differs between the two frames
        let diff = |x0: i32, y0: i32, x1: i32, y1: i32| (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| up.px[(y * 800 + x) as usize] != down.px[(y * 800 + x) as usize]).count();
        let b = &art.icons[FRAME_DOWN + 1];
        assert!(diff(200, 100 + 4 + STEP, 200 + c.w, 100 + 4 + STEP + i32::from(b.h)) > 0);
        assert_eq!(diff(200, 100, 200 + c.w, 100 + 4 + STEP), 0);
        assert_eq!(diff(200, 100 + 4 + 2 * STEP, 200 + c.w, 100 + c.h), 0);
    }

    /// An installed save in the street view (`UI_STREET_SAVE`, default Week 25.011): a click on a hood of the
    /// player's gang selects him (marker bits 12–16 = 1)
    /// and opens the column at the cursor; Go to then a click on the ground gives his squad leader an order of
    /// type 0 with flags 2 | 0x80 to a street tile (`Pos_nearest_free_tile`), empties the selection and hides the
    /// column. A Kill by a leader without a gun is refused. Writes `street_orders_selected.png` to the temp dir.
    #[test]
    fn select_and_go_to() {
        let Some(g) = game() else { return };
        let art = Art::load(&g).unwrap();
        let fixture = std::env::var("UI_STREET_SAVE").unwrap_or_else(|_| "Week 25.011".into());
        let Some(mut s) = crate::testdata::session(&g, &fixture) else { return };
        let gang = sim::week::gang_data(&s.world, s.player()).gang_index;
        // the player's gangsters do not run their businesses: they walk home with their squads
        leave_businesses(&mut s.world, gang);
        for _ in 0..600 {
            s.tick();
        }
        // a hood of the player on a street tile, drawn in the view centred on him
        let cands: Vec<_> = (0..s.world.objects.len())
            .map(|i| sim::world::ObjId(i as u32))
            .filter(|&id| !s.world.is_removed(id) && is_own_hood(&s.world, id, gang) && matches!(kind(&s.world, id), 0x1C | 0x1D | 0x1F))
            .filter(|&id| {
                let p = &s.world.obj(id).data.entity().unwrap().pos;
                p.x >= 0 && s.tick.map.on_pavement(sim::behaviour::Pos { x: p.x, y: p.y, sx: p.f_4 as i8, sy: p.f_5 as i8 })
            })
            .collect();
        let mut st = crate::street_ui::Street::new(&g, &s, 800, 575).unwrap();
        let mut f = Frame::new(800, 600);
        let mut found = None;
        for &h in &cands {
            let p = s.world.obj(h).data.entity().unwrap().pos.clone();
            st.centre_on_tile(&s, i32::from(p.x), i32::from(p.y));
            st.render(&mut f, &art, &s, 0, 0);
            if let Some(at) = (0..575).flat_map(|y| (0..800).map(move |x| (x, y))).find(|&(x, y)| st.pick(x, y) == Some(Selection::Object(h))) {
                found = Some((h, at));
                break;
            }
        }
        let Some((hood, (hx, hy))) = found else { panic!("no hood of the player drawn ({} on the street)", cands.len()) };
        let mut o = Orders::new(&art);
        // 0x708470 (street_balloons::map_click), single clicks
        let click = |o: &mut Orders, s: &mut crate::session::Session, st: &crate::street_ui::Street, x: i32, y: i32| match { let r = crate::street_balloons::map_click(o, s, st, &art, x, y, false, false, 0); crate::street_balloons::button_up(o); r } {
            crate::street_balloons::Click::Act(a) => a,
            c => panic!("not an act: {c:?}"),
        };
        assert_eq!(click(&mut o, &mut s, &st, hx, hy), Act::Select(hood, true));
        // the single click also shows his name balloon
        assert_eq!(o.balloons.list.iter().map(|b| b.id).collect::<Vec<_>>(), vec![hood]);
        assert_eq!(o.sel, vec![hood]);
        assert_eq!(f84(&s.world, hood) & MARK_BITS, 0x1000);
        assert!(o.col.visible());
        st.render(&mut f, &art, &s, 0, 0);
        o.balloons.draw(&mut f, &art, &s, &st, 0);
        o.col.draw(&mut f, &art);
        let _ = std::fs::write(std::env::temp_dir().join("street_orders_selected.png"), platform::png::encode(&f.px, 800, 600));
        // Go to (zone 0x1A0)
        let (bx, by) = (o.col.x + 10, o.col.y + 4 + 3 * STEP + 5);
        assert_eq!(click(&mut o, &mut s, &st, bx, by), Act::Button(0x1A0));
        assert_eq!(o.col.mode, Some(Mode::GoTo));
        assert_eq!(o.col.state[3], 1);
        // the ground: a pixel that picks a street tile (a building gets its label), away from the column
        let ground = (0..575).step_by(7).flat_map(|y| (0..800).step_by(7).map(move |x| (x, y))).find(|&(x, y)| {
            (x < o.col.x - 40 || x > o.col.x + o.col.w + 40)
                && o.balloons.hit(x, y).is_none()
                && matches!(st.pick(x, y), Some(Selection::Place { tx, ty, .. }) if crate::street_balloons::tile_kind(&s.world, tx, ty) == 0)
        });
        let (gx, gy) = ground.unwrap();
        let act = click(&mut o, &mut s, &st, gx, gy);
        let Act::Order(given) = act else { panic!("no order: {act:?}") };
        assert_eq!(given.mode, Mode::GoTo);
        assert_eq!(given.leaders.len(), 1);
        let leader = given.leaders[0];
        let lp = sim::tick::people::Person::load(&s.world, leader).unwrap();
        let head = lp.order.as_ref().expect("leader has an order");
        assert_eq!(head.f_10, 0);
        assert_eq!(sim::tick::people::order_flags(head) & 0x82, 0x82);
        assert!(head.pos_14.x >= 0);
        assert!(o.sel.is_empty() && !o.col.visible());
        assert_eq!(f84(&s.world, hood) & MARK_BITS, 0);
        // Kill with a gunless leader is refused; with no target nothing happens
        let mut sel = vec![leader];
        let none = give(&mut s.world, &mut s.tick, &mut sel, Mode::Kill, None, None);
        assert!(none.leaders.is_empty() && none.refused.is_empty());
    }

    /// Run 77 c, emulator (EmuSquad.java on Week 25.011, Ghidra copy 12, stub 0x4091E7 = 0x710830): the street
    /// order makers called as the single-player buttons call them, the selection (gang `+0x2DC`) filled with
    /// 0x435ED0. Order serial 0x79D59C (0x5966 after the load) and the game seed after the call:
    /// - Flee 0x70D680 / Go to 0x70D2F0 (place 150, 40) / Assault 0x70CB40 on 0x1A8C, nothing selected: 0x5967,
    ///   no draws (the template's serial);
    /// - Assault without a target (`+0x31C` = 0): nothing (0x5966);
    /// - Go to with hood 0x13B8 alone (no `+0xBC`: 0x6DA370 forms no group): 0x5967, no draws, he keeps his order;
    /// - Assault on 0x1A8C by lieutenant 0x1864 and hood 0x13B8, seed 0x777: 0x5969, 13 draws, seed 0x13B6448A,
    ///   CRT 0x5B3F58B2 (2 draws), marker serial 0x79D000 = 1, the lieutenant's new order id 0x5966.
    #[test]
    fn street_makers_take_the_template_serial() {
        let Some(g) = game() else { return };
        let load = || crate::testdata::session(&g, "Week 25.011");
        let id = |s: &crate::session::Session, gid: u32| s.world.lookup_live(gid).expect("object");
        let place = Some(Pos { x: 150, y: 40, f_4: 0x30, f_5: 0x30 });
        for (mode, target) in [(Mode::Flee, None), (Mode::GoTo, None), (Mode::Assault, Some(0x1A8C)), (Mode::Assault, None)] {
            let Some(mut s) = load() else { return };
            assert_eq!(s.world.order_serial, 0x5966);
            s.world.rng.seed = 0x1A2B3C;
            let t = target.map(|t| id(&s, t));
            let mut sel = Vec::new();
            give(&mut s.world, &mut s.tick, &mut sel, mode, t, if mode == Mode::GoTo { place.clone() } else { None });
            let want = if mode == Mode::Assault && target.is_none() { 0x5966 } else { 0x5967 };
            assert_eq!((s.world.order_serial, s.world.rng.seed), (want, 0x1A2B3C), "{mode:?} {target:?}");
        }
        let Some(mut s) = load() else { return };
        s.world.rng.seed = 0x1A2B3C;
        let hood = id(&s, 0x13B8);
        let before = sim::tick::people::Person::load(&s.world, hood).unwrap().order.map(|o| o.f_04);
        let mut sel = vec![hood];
        give(&mut s.world, &mut s.tick, &mut sel, Mode::GoTo, None, place.clone());
        assert_eq!((s.world.order_serial, s.world.rng.seed), (0x5967, 0x1A2B3C));
        assert_eq!(sim::tick::people::Person::load(&s.world, hood).unwrap().order.map(|o| o.f_04), before);
        let Some(mut s) = load() else { return };
        s.world.rng.seed = 0x777;
        s.world.crt.holdrand = 0x1234_5678;
        let (lt, hood, t) = (id(&s, 0x1864), id(&s, 0x13B8), id(&s, 0x1A8C));
        let mut sel = vec![lt, hood];
        give(&mut s.world, &mut s.tick, &mut sel, Mode::Assault, Some(t), None);
        assert_eq!((s.world.order_serial, s.world.rng.seed), (0x5969, 0x13B6_448A));
        assert_eq!(s.world.crt.holdrand, 0x5B3F_58B2);
        assert_eq!(s.tick.markers.next_serial, 1);
        let head = sim::tick::people::Person::load(&s.world, lt).unwrap().order.expect("an order");
        assert_eq!((head.f_04, head.f_10), (0x5966, 0x18));
    }
}
