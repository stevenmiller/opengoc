// SPDX-License-Identifier: GPL-3.0-or-later
use super::order_business::set_bribed_flag;

#[test]
fn bribed_flag_uses_saved_actor_bitfield_byte_seven() {
    let mut bits = [0u8; 13];
    set_bribed_flag(&mut bits, 2);
    assert_eq!(bits[7], 0b0000_0100);
    assert!(bits[..7].iter().all(|&b| b == 0));

    set_bribed_flag(&mut bits, 2);
    set_bribed_flag(&mut bits, 0);
    set_bribed_flag(&mut bits, 3);
    assert_eq!(bits[7], 0b0000_1101);
}

#[test]
fn bribed_flag_ignores_invalid_gangs_and_short_buffers() {
    let mut bits = [0xA5; 13];
    set_bribed_flag(&mut bits, 4);
    assert_eq!(bits[7], 0xA5);

    let mut short = [0u8; 7];
    set_bribed_flag(&mut short, 0);
    assert_eq!(short, [0; 7]);
}
