// SPDX-License-Identifier: GPL-3.0-or-later
//! Compare the traffic in two banks through the same street scan (0x6A5E40 / 0x6A86A0).
//! Estimate the power of the selected engine loops before stereo pan and master volume.
//! This is not a listening test. No samples or save data are written out.

use crate::ambient::{self, Key};
use formats::sound::{self, LogTable, SoundBank, SAMPLE_RATE};
use std::collections::HashMap;

struct Bank {
    bank: SoundBank,
    log: LogTable,
    power: Vec<f64>,
}

/// Mean square relative to full scale after two one-pole 200 Hz high-pass filters.
/// Small speakers reproduce the deep rumble of the original engines poorly.
fn filtered_power(pcm: &[u8]) -> f64 {
    let a = 1.0 / (1.0 + std::f64::consts::TAU * 200.0 / f64::from(SAMPLE_RATE));
    let mut stages = [(0.0, 0.0); 2];
    let mut sum = 0.0;
    for pair in pcm.chunks_exact(2) {
        let mut x = f64::from(i16::from_le_bytes([pair[0], pair[1]])) / 32768.0;
        for (prev, out) in &mut stages {
            *out = a * (*out + x - *prev);
            *prev = x;
            x = *out;
        }
        sum += x * x;
    }
    sum / (pcm.len() / 2).max(1) as f64
}

fn bank_at(sound_dat: &[u8], log_dat: &[u8]) -> Bank {
    let bank = sound::parse_bank(sound_dat).unwrap();
    let log = LogTable::parse(log_dat).unwrap();
    let power = bank.samples.iter().map(|s| filtered_power(sound::sample_data(sound_dat, s))).collect();
    Bank { bank, log, power }
}

/// Return the time-averaged engine level (dBFS) and mean active voice count, starting at headquarters.
fn listen(g: &formats::GameDir, save: &str, b: &Bank) -> (f64, f64) {
    const TICKS: u64 = 2000;
    let mut s = crate::session::Session::load(g, save).unwrap();
    s.world.sound_on = true;
    let ear = crate::street_ui::Street::new(g, &s, 800, 575).unwrap().ear();
    let max = (b.bank.header.raw[9] as usize).clamp(1, 16);
    let mut scan = ambient::Scan::default();
    let mut playing: HashMap<Key, u64> = HashMap::new();
    let (mut power, mut count) = (0.0, 0);
    for t in 0..TICKS {
        let now = t * 30;
        if s.tick() {
            s.close_week_box();
            s.hit_the_streets();
        }
        for e in s.world.sound_events.drain(..) {
            scan.queue(&e, &b.bank, now);
        }
        s.world.speech_events.clear();
        let voices = ambient::scan(&s.world, &ear, &b.bank, max, &mut scan, now, |k| playing.get(&k).is_some_and(|&end| end > now));
        count += voices.len();
        let mut next = HashMap::new();
        for v in voices {
            let end = if v.looping {
                u64::MAX
            } else if v.start {
                now + u64::from(b.bank.samples[v.sample].len) * 1000 / (2 * u64::from(SAMPLE_RATE))
            } else {
                playing[&v.key]
            };
            next.insert(v.key, end);
            if matches!(v.sample, 0 | 2 | 3 | 5) {
                let cb = b.log.centibels(i32::from(v.loudness));
                power += b.power[v.sample] * 10f64.powf(f64::from(cb) / 1000.0);
            }
        }
        playing = next;
    }
    (10.0 * (power / TICKS as f64).log10(), count as f64 / TICKS as f64)
}

#[test]
#[ignore = "needs an install, a sound pack and copied street saves"]
fn pack_traffic_is_not_louder_than_the_original() {
    let (Ok(dir), Ok(pack), Ok(saves)) = (std::env::var("OPENGOC_GAME_DIR"), std::env::var("OPENGOC_SOUND_PACK"), std::env::var("OPENGOC_MIX_SAVES")) else {
        eprintln!("skipped: set OPENGOC_GAME_DIR, OPENGOC_SOUND_PACK and OPENGOC_MIX_SAVES (semicolon-separated)");
        return;
    };
    let g = formats::GameDir::locate(&["--game-dir".into(), dir]).unwrap();
    let orig = bank_at(&g.read("Sound/Sound.dat").unwrap(), &g.read("Data/Log.dat").unwrap());
    let root = std::path::Path::new(&pack);
    let ours = bank_at(&std::fs::read(root.join("Sound/Sound.dat")).unwrap(), &std::fs::read(root.join("Data/Log.dat")).unwrap());
    for save in saves.split(';').filter(|s| !s.is_empty()) {
        let seed = crate::crt::with_main(|rng| *rng);
        let (o, ov) = listen(&g, save, &orig);
        crate::crt::set_main(seed);
        let (p, pv) = listen(&g, save, &ours);
        let name = std::path::Path::new(save).file_name().unwrap().to_string_lossy();
        println!("{name}: original {o:.1} dBFS, {ov:.1} voices; pack {p:.1} dBFS, {pv:.1} voices");
        assert!(o.is_finite() && p.is_finite() && p <= o, "{name}: expected audible traffic, no louder with the pack");
    }
}
