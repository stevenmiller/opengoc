// SPDX-License-Identifier: GPL-3.0-or-later
//! The doors of a car (vehicle parts, helper detdrive): 0x615410 pick a door part for a person, 0x615140 the door's
//! position, 0x615360 "door open", 0x615240 ask for the door, 0x6152B0 close all. The parts are the vehicle's animated
//! parts (`+0x1C` frame, `+0x20` step, `+0x18` count; stepped by the vehicle tick); the sprite table (game `+0x940`)
//! says for each part and facing the door offset (bytes 0 / 1 of the 8-byte entry) and the frame count (byte 2).
//! docs/systems/police_cars.md "Car doors".

use crate::behaviour::Pos;
use crate::tick::run::VehicleAnims;
use crate::world::{ObjData, ObjId, World};
use formats::save::objects::vehicle::Vehicle;

fn veh(d: &ObjData) -> Option<&Vehicle> {
    match d {
        ObjData::Car(c) => Some(&c.base),
        ObjData::Truck(c) => Some(&c.base),
        _ => None,
    }
}

fn veh_mut(d: &mut ObjData) -> Option<&mut Vehicle> {
    match d {
        ObjData::Car(c) => Some(&mut c.base),
        ObjData::Truck(c) => Some(&mut c.base),
        _ => None,
    }
}

/// The (dx, dy, frame count) entry of `part` for the car's facing. The original does not check the facing against
/// the table; it never needs to (run 50 b3, probe of the shipped data): every sprite type with parts (8, 9, 13, 14,
/// 16, 17, 18) has 16 directions per part, the car / truck templates (chunk 14 byte 0) give 16 facings and the
/// placements take the facing `% n` of the sprite's own count. The (0, 0, 0) fallback only guards foreign data.
fn entry(va: &VehicleAnims, v: &Vehicle, part: usize) -> (i8, i8, u8) {
    va.parts
        .get(usize::from(v.base.f_0c))
        .and_then(|p| p.get(part))
        .and_then(|p| p.get(usize::from(v.base.f_0e)))
        .copied()
        .unwrap_or((0, 0, 0))
}

/// `Vehicle_pick_door` 0x615410(person's position): the door part on the person's side of the car, searched from
/// the car's round-robin cursor `+0x24` over the `+0x18` parts. A car heading `+0x4A` of 0 or half the template's
/// first byte decides by x (door offset byte 0 > 0 when the person is right of the car, < 0 when left), else by y
/// (byte 1, person below / above). No part on that side: the cursor's next value. The cursor moves on by one
/// (mod count) after the part it returns. The base position of the distance is the car's `+4`: decided (run 48 b,
/// disassembly 0x61543B `LEA ECX,[ESI+0x4]` before `Pos_dx_sub` 0x60AC90, ESI = the car).
pub fn pick_door(w: &mut World, va: &VehicleAnims, car: ObjId, from: Pos) -> u8 {
    let tpl0 = match &w.obj(car).data {
        ObjData::Car(c) => w.values.vehicle_templates.get(usize::from(c.kind) * 11).copied().unwrap_or(16),
        _ => 16,
    };
    let Some(v) = veh(&w.obj(car).data) else { return 0 };
    let n = v.list_a.len();
    if n == 0 {
        return 0;
    }
    let cp = Pos { x: v.base.pos.x, y: v.base.pos.y, sx: v.base.pos.f_4 as i8, sy: v.base.pos.f_5 as i8 };
    let heading = v.f_48[2];
    let by_x = heading == 0 || tpl0 >> 1 == heading;
    let d = if by_x { super::point::dx_sub(cp, from) } else { super::point::dy_sub(cp, from) };
    let mut cur = usize::from(v.f_24);
    let mut found = None;
    for _ in 0..n {
        let (dx, dy, _) = entry(va, v, cur);
        let c = if by_x { dx } else { dy };
        let ok = if d >= 0 { c > 0 } else { c < 0 };
        let k = cur;
        cur = (cur + 1) % n;
        if ok {
            found = Some(k);
            break;
        }
    }
    let ret = match found {
        Some(k) => k,
        None => {
            cur = (cur + 1) % n;
            cur
        }
    };
    if let Some(v) = veh_mut(&mut w.obj_mut(car).data) {
        v.f_24 = cur as u8;
    }
    ret as u8
}

/// `Vehicle_door_pos` 0x615140(part): the car's position plus the part's offset (normalised, 0x609170); the car's
/// own position when the part does not exist.
pub fn door_pos(w: &World, va: &VehicleAnims, car: ObjId, part: u8) -> Option<Pos> {
    let v = veh(&w.obj(car).data)?;
    let mut p = Pos { x: v.base.pos.x, y: v.base.pos.y, sx: v.base.pos.f_4 as i8, sy: v.base.pos.f_5 as i8 };
    if usize::from(part) < v.list_a.len() {
        let (dx, dy, _) = entry(va, v, usize::from(part));
        p.sx = p.sx.wrapping_add(dx);
        p.sy = p.sy.wrapping_add(dy);
        crate::spot::normalise(&mut p);
    }
    Some(p)
}

/// `Vehicle_door_open` 0x615360(part): true when the part does not exist, else the part's frame is the last one
/// (frame count minus the frame as a signed byte is 1; the rest value 0xFF = -1 is never "open").
pub fn door_open(w: &World, va: &VehicleAnims, car: ObjId, part: u8) -> bool {
    let Some(v) = veh(&w.obj(car).data) else { return true };
    let i = usize::from(part);
    if i >= v.list_a.len() {
        return true;
    }
    let (_, _, count) = entry(va, v, i);
    i32::from(count) - i32::from(v.list_a[i] as i8) == 1
}

/// 0x615240(part): the door's step becomes 1 (opens).
pub fn request(w: &mut World, car: ObjId, part: u8) {
    if let Some(v) = veh_mut(&mut w.obj_mut(car).data) {
        if let Some(s) = v.list_b.get_mut(usize::from(part)) {
            *s = 1;
        }
    }
}

/// 0x615260(part): that part's step becomes -1 (the door closes), when the part exists (`part < +0x18`).
pub fn close(w: &mut World, car: ObjId, part: u8) {
    if let Some(v) = veh_mut(&mut w.obj_mut(car).data) {
        if let Some(s) = v.list_b.get_mut(usize::from(part)) {
            *s = 0xFF;
        }
    }
}

/// 0x6152B0: every part's step becomes -1 (the doors close).
pub fn close_all(w: &mut World, car: ObjId) {
    if let Some(v) = veh_mut(&mut w.obj_mut(car).data) {
        v.list_b.iter_mut().for_each(|s| *s = 0xFF);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_means_last_frame() {
        // count 4: frame 3 is open, frame 0xFF (rest, -1) and frame 0 are not
        for (frame, open) in [(3u8, true), (0xFF, false), (0, false), (2, false)] {
            let c = i32::from(4u8) - i32::from(frame as i8);
            assert_eq!(c == 1, open);
        }
    }
}
