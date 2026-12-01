// SPDX-License-Identifier: GPL-3.0-or-later
//! One-shot positional sounds made by the simulation: `Sound_play_kind` 0x6ABCA0 (`this` = `g_sound` 0x7C0040;
//! x, y in sub-tile units = tile·0x60 + sub-tile, kind). docs/systems/audio.md, docs/systems/tick_stubs.md.
//!
//! The original returns at once when the sound system is not initialised (`g_sound +0x27DC == 0`, e.g. no sound
//! card). Otherwise it picks the sample with the **CRT** `rand` (0x76B160) and queues it (`Sound_queue_at`
//! 0x6AB6B0, priority 7, loudness = the sample's loudness − 1000):
//!
//! | kind | CRT draws | sample |
//! |------|-----------|--------|
//! | 1 | 1 | `rand & 1` ? 0x30 : 0x40 |
//! | 2 | 1 | `rand & 1` ? 0x43 : 0x44 |
//! | 3 | 2 | first draw: odd → kind 1, even → kind 2; then that kind |
//! | 4 | 1 | 0x33 + (`rand & 7`, values > 5 → 0) |
//! | 5 | 1 | `rand & 1` ? 0x39 : 0x3A |
//! | 6 | 0 | 0x2D |
//! | other | 0 | nothing |
//!
//! The CRT generator is one per-thread state shared by every CRT draw of the game (speech, sounds, the paper's
//! default headline 0x59D4A0, the ending video 0x666F40, a scenario's informer levels 0x444940, portraits), so the
//! draws are kept in [`World::crt`]. No game-state roll of a running game uses it (run 35 D2 audit,
//! re/notes/run35_rand_audit.md; the gangsters' spotting roll draws the game's `rand`, `tick::messages`). [`World::sound_on`] stands for `+0x27DC`: false (the default, as in the emulator
//! goldens, where 0x6ABCA0 is stubbed) makes no draws; the front end sets it when its audio is up. The sounds of
//! the ticks are queued in [`World::sound_events`]; the front end drains them (`std::mem::take`).
//!
//! **Speech** (`Speech_say` 0x6ABEA0, docs/systems/audio.md §4): the callers (the human gang's order steps and a few
//! patrol / street-order places) pick up to three phrase ids, usually `base + rand() % n` with the **CRT** `rand`,
//! *in the caller* — so those draws happen whether or not sound is up (they are part of the simulation and stay
//! where they were). [`say`] then queues a [`SpeechEvent`] in [`World::speech_events`] under the checks of
//! 0x6ABEA0 that the simulation can see: sound initialised ([`World::sound_on`]), game speed `+0x16D8` < 2 and a
//! known first phrase. The check "no speech is playing" (`g_sound +0x2804 == -1`) and the three phrase slots are
//! the front end's (`game::audio::Speech`).

use crate::behaviour::Pos;
use crate::world::{ObjId, World};

/// One queued sound (`Sound_queue_at` 0x6AB6B0 request): where and which sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoundEvent {
    /// Sub-tile units (tile·0x60 + sub-tile).
    pub x: i32,
    pub y: i32,
    /// The kind passed to 0x6ABCA0 (3 = shot fired, 6 = person killed, 4 / 5 = burst; loudness = the sample's
    /// − 1000), or 0 for a sample queued directly at its own loudness ([`queue_sample`]: 0x6ABBE0 / 0x6ABC40).
    pub kind: u8,
    /// The sample index into the Sound.dat table (`g_sound +0x27C8`, 0x24 bytes each).
    pub sample: u8,
    /// The request's time argument (`Sound_queue_at` `+0x24` = now + ms; 0 = none): the longest the request's voice
    /// plays (the scan releases it once the time has passed; game::ambient::queue_sample, run 51 f).
    pub delay_ms: u32,
}

/// Sample 0x4A, `Sound_bomb` 0x6ABBE0 — played by `Building_attacked` for impact 3 (smash up), not for bombs.
pub const SAMPLE_SMASH: u8 = 0x4A;
/// Sample 0x2E, `Sound_fire` 0x6ABC40 (impacts 1 and 2, 10 000 ms).
pub const SAMPLE_FIRE: u8 = 0x2E;

/// `Sound_bomb` 0x6ABBE0 / `Sound_fire` 0x6ABC40: `Sound_queue_at` of a fixed sample at its own priority, loudness
/// and distances, no random draw; nothing when sound is off (`+0x27DC`).
pub fn queue_sample(w: &mut World, x: i32, y: i32, sample: u8, delay_ms: u32) {
    if w.sound_on {
        w.sound_events.push(SoundEvent { x, y, kind: 0, sample, delay_ms });
    }
}

/// Kind 3: shot fired in combat (`Order_assault_act` 0x4DFCB0, `SoundBurst_tick` lead-in).
pub const KIND_SHOT: u8 = 3;
/// Kind 6: person killed (`Order_kill_act` 0x4E0220).
pub const KIND_KILLED: u8 = 6;

/// The sample of a kind, drawing from `rand` (the CRT generator) as 0x6ABCA0 does. `None` for unknown kinds.
pub fn sample_of(kind: u8, mut rand: impl FnMut() -> i32) -> Option<u8> {
    let mut kind = kind;
    loop {
        return match kind {
            1 => Some(if rand() & 1 == 0 { 0x40 } else { 0x30 }),
            2 => Some(if rand() & 1 == 0 { 0x44 } else { 0x43 }),
            3 => {
                kind = if rand() & 1 == 0 { 2 } else { 1 };
                continue;
            }
            4 => {
                let u = (rand() & 7) as u8;
                Some(0x33 + if u > 5 { 0 } else { u })
            }
            5 => Some(if rand() & 1 == 0 { 0x3A } else { 0x39 }),
            6 => Some(0x2D),
            _ => None,
        };
    }
}

/// `Sound_play_kind` 0x6ABCA0(x, y, kind): nothing when the sound system is off; else the CRT draws and the event.
pub fn play_kind(w: &mut World, x: i32, y: i32, kind: u8) {
    if !w.sound_on {
        return;
    }
    let crt = &mut w.crt;
    if let Some(sample) = sample_of(kind, || crt.next()) {
        w.sound_events.push(SoundEvent { x, y, kind, sample, delay_ms: 0 });
    }
}

/// One phrase of a [`SpeechEvent`]: the id (2..=0x4B, [`phrase_name`]) and the voice (`person +0x28 & 1`: 0 male,
/// 1 female → `Samples\Male` or `Samples\Female`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Phrase {
    pub id: u8,
    pub female: u8,
}

/// One `Speech_say` 0x6ABEA0 request: up to three phrases said one after the other; the position (sub-tile units,
/// the first speaker's) decides whether the first is heard (`Speech_tick` 0x6AC400: < 535 px from the screen centre).
/// Unused phrases have id 0 (no name: skipped).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpeechEvent {
    pub x: i32,
    pub y: i32,
    pub phrases: [Phrase; 3],
}

/// `Speech_phrase_name` 0x6AC060: the WAV name (`Samples\Male|Female\<name>.wav`) of a phrase id, `None` outside
/// 2..=0x4B. Spelled as the exe has them (the files' case differs; Windows does not care).
pub fn phrase_name(id: u8) -> Option<&'static str> {
    const NAMES: [&str; 0x4A] = [
        "Enemyspotted1", "Enemyspotted2", "Targetdestroyed1", "TargetDestroyed2", "TargetNotFound1", "TargetNotFound2",
        "Uh-Huh!", "Ah-Ah!", "Freeze", "Raid1", "Raid2", "Offer", "Books", "BuyPremises", "HereForTheMoney1",
        "HereForTheMoney2", "HereForTheMoney3", "Donation", "GetLoaded", "Unload", "RunBusiness", "SetUpBusiness",
        "GuardBusiness", "Extort1", "Extort2", "Extort3", "Extort4", "WordWanted1", "WordWanted2", "WordWanted3",
        "PubBomb1", "PubBomb2", "PubBomb3", "PubBomb4", "PrivBomb1", "PrivBomb2", "PrivBomb3", "PubFail", "PrivFail",
        "Kill1", "Kill2", "Kill3", "Kill4", "NoPlease1", "NoPlease2", "NoPlease3", "GotMe", "OkNormal1", "OkNormal2",
        "OkNormal3", "OkWeak1", "OkWeak2", "OkWeak3", "OkWeak4", "NotPaying1", "NotPaying2", "NotPaying3",
        "NotPaying4", "What1", "What2", "OkKidnap", "ThankYou", "NoArrest", "NoBribe", "NoPayola", "NoRecruit1",
        "NoRecruit2", "NoKidnap", "HuhNoWay1", "HuhNoWay2", "HuhNoWay3", "HuhNoWay4", "Targetdead1", "Targetdead2",
    ];
    NAMES.get(usize::from(id).checked_sub(2)?).copied()
}

/// The voice of a person (`+0x28 & 1`, the sex bit of the actor data); 0 when it has none.
pub fn gender(w: &World, id: ObjId) -> u8 {
    w.objects.get(id.index()).and_then(|o| o.data.actor()).and_then(|a| crate::new_game::sex_and_group(w.layout, a)).map_or(0, |(s, _)| s)
}

/// `base + rand() % n` with the CRT `rand` (the phrase argument most callers build). `n` = 2 is the decompile's
/// `rand() & 1` (the CRT value is never negative).
pub fn roll(w: &mut World, base: u8, n: i32) -> u8 {
    base.wrapping_add((w.crt.next() % n) as u8)
}

/// `Speech_say` 0x6ABEA0(x, y, phrase 1, voice 1, phrase 2, voice 2, phrase 3, voice 3) at a position (sub-tile
/// units): queued in [`World::speech_events`] when sound is up, the game speed is below 2 and phrase 1 has a name.
/// The phrases are `(id, voice)`; id 0 = none. No random draws here (the callers make them).
pub fn say_xy(w: &mut World, x: i32, y: i32, phrases: [(u8, u8); 3]) {
    if !w.sound_on || w.game.city.g_16d8 >= 2 || phrase_name(phrases[0].0).is_none() {
        return;
    }
    let phrases = phrases.map(|(id, female)| Phrase { id, female: female & 1 });
    w.speech_events.push(SpeechEvent { x, y, phrases });
}

/// [`say_xy`] at a person's position.
pub fn say(w: &mut World, pos: Pos, phrases: [(u8, u8); 3]) {
    let (x, y) = at(pos);
    say_xy(w, x, y, phrases);
}

/// The common one-phrase case: `speaker` at `pos` says `id`.
pub fn say1(w: &mut World, speaker: ObjId, pos: Pos, id: u8) {
    let g = gender(w, speaker);
    say(w, pos, [(id, g), (0, 0), (0, 0)]);
}

/// A phrase argument as the callers build it: a fixed id or `base + rand() % n` (CRT).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ph {
    Fixed(u8),
    Rand(u8, i32),
}

impl Ph {
    /// The id (one CRT draw for [`Ph::Rand`]).
    pub fn pick(self, w: &mut World) -> u8 {
        match self {
            Ph::Fixed(id) => id,
            Ph::Rand(base, n) => roll(w, base, n),
        }
    }
}

/// The one-phrase form of [`human_say`].
pub fn human_say1(w: &mut World, human: bool, speaker: ObjId, pos: Pos, ph: Ph) {
    human_say(w, human, speaker, pos, |w, g| [(ph.pick(w), g), NO, NO]);
}

/// `g_game +0x210 == person +0x74` (his gang is the local player's): the gate of most speeches. After bug GX9 the
/// pointer is shifted below the gang object (`crate::player_pointer`): no gang matches until a load (run 51 d).
pub fn is_local(w: &World, id: ObjId) -> bool {
    let gang = w.obj(id).link("+0x74").and_then(crate::world::Ref::obj);
    gang.is_some() && gang == crate::player_pointer::local_gang(w)
}

/// An unused phrase slot.
pub const NO: (u8, u8) = (0, 0);

/// The usual caller shape: only for the human gang (`g_game +0x210` = the speaker's gang), `f` makes the CRT draws
/// (in the decompile's order) and returns the phrases given the speaker's voice; then [`say`] at `pos`.
pub fn human_say(w: &mut World, human: bool, speaker: ObjId, pos: Pos, f: impl FnOnce(&mut World, u8) -> [(u8, u8); 3]) {
    if human {
        let g = gender(w, speaker);
        let ph = f(w, g);
        say(w, pos, ph);
    }
}

/// The position argument the callers pass: tile·0x60 + sub-tile (signed char) per axis.
pub fn at(pos: crate::behaviour::Pos) -> (i32, i32) {
    (i32::from(pos.x) * 0x60 + i32::from(pos.sx), i32::from(pos.y) * 0x60 + i32::from(pos.sy))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::CrtRng;

    #[test]
    fn samples_and_draws() {
        // draws and samples per kind from a fixed CRT state (values worked out from the decompiled switch)
        let mut seq = [1, 0].into_iter();
        assert_eq!(sample_of(3, || seq.next().unwrap()), Some(0x40)); // 1 odd -> kind 1; 0 even -> 0x40
        let mut seq = [2, 3].into_iter();
        assert_eq!(sample_of(3, || seq.next().unwrap()), Some(0x43)); // 2 even -> kind 2; 3 odd -> 0x43
        let mut n = 0;
        let mut c = CrtRng::default();
        let s = sample_of(3, || {
            n += 1;
            c.next()
        });
        assert_eq!(n, 2);
        // CRT after srand(1): 41 (odd -> kind 1), 18467 (odd -> 0x30)
        assert_eq!(s, Some(0x30));
        let mut n = 0;
        assert_eq!(sample_of(6, || { n += 1; 0 }), Some(0x2D));
        assert_eq!(n, 0);
        assert_eq!(sample_of(4, || 7), Some(0x33));
        assert_eq!(sample_of(4, || 5), Some(0x38));
        assert_eq!(sample_of(5, || 2), Some(0x3A));
        assert_eq!(sample_of(2, || 3), Some(0x43));
        assert_eq!(sample_of(0, || panic!("no draw")), None);
        assert_eq!(sample_of(7, || panic!("no draw")), None);
    }

    #[test]
    fn direct_samples_only_with_sound() {
        let Some((mut w, _, _)) = world() else { return };
        queue_sample(&mut w, 0x60, 0xC0, SAMPLE_FIRE, 10_000);
        assert!(w.sound_events.is_empty());
        w.sound_on = true;
        let crt = w.crt;
        queue_sample(&mut w, 0x60, 0xC0, SAMPLE_FIRE, 10_000);
        queue_sample(&mut w, 0x60, 0xC0, SAMPLE_SMASH, 0);
        assert_eq!(w.crt, crt, "no random draw");
        assert_eq!(w.sound_events[0], SoundEvent { x: 0x60, y: 0xC0, kind: 0, sample: 0x2E, delay_ms: 10_000 });
        assert_eq!((w.sound_events[1].sample, w.sound_events[1].delay_ms), (0x4A, 0));
    }

    #[test]
    fn phrase_names_as_the_exe() {
        assert_eq!(phrase_name(2), Some("Enemyspotted1"));
        assert_eq!(phrase_name(8), Some("Uh-Huh!"));
        assert_eq!(phrase_name(0xD), Some("Offer"));
        assert_eq!(phrase_name(0x31), Some("OkNormal1"));
        assert_eq!(phrase_name(0x46), Some("HuhNoWay1"));
        assert_eq!(phrase_name(0x4B), Some("Targetdead2"));
        for id in [0, 1, 0x4C, 0xFF] {
            assert_eq!(phrase_name(id), None);
        }
        assert_eq!((2..=0x4B).filter_map(phrase_name).count(), 0x4A);
    }

    /// Week 25.011 (skipped without the install): the world and a man and a woman of it.
    fn world() -> Option<(World, ObjId, ObjId)> {
        use formats::GameDir;
        let g = GameDir::locate(&[]).unwrap_or_else(|_| GameDir::new(std::path::PathBuf::new()));
        let tables = formats::tables::Tables::load(&g).ok()?;
        let bytes = std::fs::read(g.path("Saved Games").join("Week 25.011")).ok()?;
        let w = World::from_save(formats::save::parse(&bytes).ok()?, tables);
        let with_sex = |s: u8| {
            (0..w.objects.len() as u32).map(ObjId).find(|&id| {
                w.obj(id).data.actor().and_then(|a| crate::new_game::sex_and_group(w.layout, a)).is_some_and(|(x, _)| x == s)
            })
        };
        let (man, woman) = (with_sex(0)?, with_sex(1)?);
        Some((w, man, woman))
    }

    #[test]
    fn say_gates_like_speech_say() {
        let Some((mut w, man, woman)) = world() else { return };
        assert_eq!((gender(&w, man), gender(&w, woman)), (0, 1));
        let pos = Pos { x: 10, y: 20, sx: 0x30, sy: -8 };
        w.game.city.g_16d8 = 1;
        // sound off (+0x27DC = 0): nothing queued
        say(&mut w, pos, [(0xD, 0), NO, NO]);
        assert!(w.speech_events.is_empty());
        w.sound_on = true;
        // speed 2 and 3: nothing; no name for phrase 1: nothing
        w.game.city.g_16d8 = 2;
        say(&mut w, pos, [(0xD, 0), NO, NO]);
        w.game.city.g_16d8 = 1;
        say(&mut w, pos, [(1, 0), (0x31, 0), NO]);
        assert!(w.speech_events.is_empty());
        say(&mut w, pos, [(0xD, 0), (0x31, 1), NO]);
        say1(&mut w, woman, pos, 0x13);
        let e = std::mem::take(&mut w.speech_events);
        assert_eq!(e.len(), 2);
        assert_eq!((e[0].x, e[0].y), (10 * 0x60 + 0x30, 20 * 0x60 - 8));
        assert_eq!(e[0].phrases, [Phrase { id: 0xD, female: 0 }, Phrase { id: 0x31, female: 1 }, Phrase::default()]);
        assert_eq!(e[1].phrases[0], Phrase { id: 0x13, female: 1 });
    }

    /// The CRT draws of the phrase choice happen for the human gang whether sound is up or not (they are part of
    /// the simulation); the events only with sound. Non-human gangs neither draw nor speak.
    #[test]
    fn speech_draws_do_not_depend_on_sound() {
        let Some((mut w, man, _)) = world() else { return };
        w.game.city.g_16d8 = 1;
        let pos = Pos { x: 1, y: 1, sx: 0, sy: 0 };
        let mut after = Vec::new();
        for on in [false, true] {
            w.sound_on = on;
            w.crt = CrtRng::default();
            human_say1(&mut w, true, man, pos, Ph::Rand(0x29, 4));
            after.push(w.crt);
        }
        assert_eq!(after[0], after[1]);
        let mut c = CrtRng::default();
        assert_ne!(after[0], CrtRng::default());
        let first = c.next();
        assert_eq!(w.speech_events.len(), 1);
        assert_eq!(w.speech_events[0].phrases[0], Phrase { id: 0x29 + (first % 4) as u8, female: 0 });
        w.crt = CrtRng::default();
        human_say1(&mut w, false, man, pos, Ph::Rand(0x29, 4));
        assert_eq!((w.crt, w.speech_events.len()), (CrtRng::default(), 1));
    }

    /// Two-phrase sites draw the answer first (0x4D1200 / 0x4D0B10 / 0x4CD730 / 0x4D3290): intimidation with a
    /// known CRT state.
    #[test]
    fn answer_is_drawn_first() {
        let Some((mut w, man, woman)) = world() else { return };
        w.game.city.g_16d8 = 1;
        w.sound_on = true;
        let p = crate::tick::people::Person::load(&w, man).expect("person");
        let mut c = CrtRng::default();
        let (d1, d2) = (c.next(), c.next());
        for ok in [true, false] {
            w.crt = CrtRng::default();
            super::super::order_business::intimidate_speech(&mut w, &p, true, Some(woman), ok);
            assert_eq!(w.crt, c);
            let e = w.speech_events.pop().unwrap();
            let reply = if ok { 0x34 } else { 0x46 } + (d1 % 4) as u8;
            assert_eq!(e.phrases, [Phrase { id: 0x1D + (d2 % 3) as u8, female: 0 }, Phrase { id: reply, female: 1 }, Phrase::default()]);
        }
        // bribe refused: "Offer", "NoBribe" without a draw
        w.crt = CrtRng::default();
        super::super::order_business::bribe_speech(&mut w, &p, true, Some(woman), false);
        assert_eq!(w.crt, CrtRng::default());
        assert_eq!(w.speech_events.pop().unwrap().phrases[1], Phrase { id: 0x41, female: 1 });
    }

    /// Bug GX9 (run 51 h): with game `+0x210` shifted below the gang object (`World::player_ptr_low`, set by a slot-4
    /// breakaway) no person is the local gang's: `is_local` and `order_business::is_human` both fail, so the gated
    /// speeches make no CRT draw; the intact pointer (normal play) keeps the human gang.
    #[test]
    fn gx9_shifted_pointer_has_no_human_gang() {
        let Some((mut w, _, _)) = world() else { return };
        let me = w.gangs[usize::from(w.values.g_505)].boss;
        let mine = (0..w.objects.len() as u32)
            .map(ObjId)
            .find(|&id| w.obj(id).link("+0x74").and_then(crate::world::Ref::obj) == Some(me))
            .expect("a member of the player's gang");
        let rival = w.gangs.iter().map(|g| g.boss).find(|&b| b != me).unwrap();
        let human = |w: &World, g| super::super::order_business::is_human(w, Some(g));
        assert!(is_local(&w, mine) && human(&w, me) && !human(&w, rival));
        assert_eq!(crate::player_pointer::local_gang(&w), Some(me));
        w.player_ptr_low = Some(1);
        assert!(!is_local(&w, mine) && !human(&w, me) && !human(&w, rival));
        assert_eq!(crate::player_pointer::local_gang(&w), None);
        // the gated speech: no draw, nothing queued
        w.sound_on = true;
        w.game.city.g_16d8 = 1;
        let crt = w.crt;
        let h = human(&w, me);
        human_say1(&mut w, h, mine, Pos { x: 1, y: 1, sx: 0, sy: 0 }, Ph::Rand(4, 2));
        assert_eq!((w.crt, w.speech_events.len()), (crt, 0));
    }
}
