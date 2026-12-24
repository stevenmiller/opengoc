// SPDX-License-Identifier: GPL-3.0-or-later
//! Fan "Gang merger" (run 82 ah, docs/fan_gang_merger.md, `sim::gang_merger`): the dialog that asks the player
//! whether his gang takes over a bankrupt computer gang and pays for it. Not in the original: a message box like
//! the quit box (quitbox.rs; button set 4 = Yes / No), centred and modal, shown while an offer waits
//! (`World::gang_merger.pending`, after the week end that made it, also over the organiser of a loaded game).
//! Yes (or Enter) accepts, No (or Esc) declines; either way the bankrupt gang then leaves the game
//! (`sim::gang_merger::resolve`). Without a window (`--png`, `--save-out`, the soaks) the offer is answered by
//! `--merger-answer yes|no` right after the week end, else declined when the week-end box closes.

use crate::gfx::{Art, Frame};
use crate::msgbox::MsgBox;
use crate::session::Session;

/// Sets the answer given without the dialog (`None`: the dialog asks; `sim::gang_merger::set_auto_answer`).
pub fn set_auto(v: Option<bool>) {
    sim::gang_merger::set_auto_answer(v);
}

/// The question (None without an offer).
pub fn text(w: &sim::world::World) -> Option<String> {
    let o = w.gang_merger.pending?;
    let from = w.gangs.get(usize::from(o.from))?.boss;
    let c = sim::news::Ctx::new(w, None);
    let name = sim::message_log::quoted_name(&c, from);
    let (hoods, buildings) = sim::gang_merger::preview(w, usize::from(o.from));
    Some(format!(
        "The gang of {name} is bankrupt and asks to join forces with you. You take over its {hoods} hoods, its {buildings} \
         buildings and its territory for a one-time payment of ${}. Do you accept?",
        o.price
    ))
}

/// What the box decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    None,
    Yes,
    No,
}

pub struct MergerBox {
    pub mb: MsgBox,
    held: Option<usize>,
}

impl MergerBox {
    /// The box for the waiting offer, centred on a screen of `sw` x `sh` (None without an offer).
    pub fn open(art: &Art, w: &sim::world::World, sw: i32, sh: i32) -> Option<MergerBox> {
        let t = text(w)?;
        let mut mb = MsgBox::new(art, 0, 0, 320, 2, &t, 4);
        let (x, y) = mb.centred(art, (sw, sh));
        mb.x = x.max(0);
        mb.y = y.max(0);
        Some(MergerBox { mb, held: None })
    }

    pub fn draw(&mut self, f: &mut Frame, art: &Art) {
        self.mb.pressed = self.held;
        self.mb.draw(f, art);
    }

    /// Left press (the box is modal: every press goes to it).
    pub fn press(&mut self, art: &Art, x: i32, y: i32) {
        self.held = self.mb.hit(art, x, y);
    }

    /// Left release on the pressed button: Yes / No.
    pub fn release(&mut self, art: &Art, x: i32, y: i32) -> Answer {
        match (self.held.take(), self.mb.hit(art, x, y)) {
            (Some(0), Some(0)) => Answer::Yes,
            (Some(1), Some(1)) => Answer::No,
            _ => Answer::None,
        }
    }

    /// Keys (virtual-key codes): Enter accepts, Esc declines.
    pub fn key(&self, vk: u32) -> Answer {
        match vk {
            0x0D => Answer::Yes,
            0x1B => Answer::No,
            _ => Answer::None,
        }
    }
}

/// Keeps the box in step with the offer: opened when one waits, gone when none does.
pub fn sync(b: &mut Option<MergerBox>, art: &Art, s: &Session, screen: (i32, i32)) {
    if s.world.gang_merger.pending.is_none() {
        *b = None;
    } else if b.is_none() {
        *b = MergerBox::open(art, &s.world, screen.0, screen.1);
    }
}

/// The answer: the merger (or not) and the bankrupt gang's end; the box closes.
pub fn answer(s: &mut Session, b: &mut Option<MergerBox>, a: Answer) {
    if a == Answer::None {
        return;
    }
    sim::gang_merger::resolve(&mut s.world, a == Answer::Yes);
    *b = None;
}
