// SPDX-License-Identifier: GPL-3.0-or-later
//! OpenGOC save provenance. This record follows the counted chunks, inside
//! the same optional block as the rules. It never changes the save layout.
use canonical::{Encode, Encoder, Hash};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SaveMode {
    pub independent: bool,
    pub data: Hash,
}

pub const NEED_INDEPENDENT: &str =
    "This save needs Independent mode. Restart with the independent pack.";
pub const NEED_NORMAL: &str = "This save needs normal mode. Restart with the original game data.";
pub const DATA_WARNING: &str =
    "This save used different game data. Continuing with the current data may change results.";

impl SaveMode {
    const TAG: u8 = 0x35;
    const VERSION: u8 = 1;
    const LEN: u32 = 34;

    /// Hash the loaded tables and simulation assets once, before city setup
    /// can modify them. Pack paths and presentation files are irrelevant.
    pub fn new(independent: bool, tables: &impl Encode, assets: &impl Encode) -> Self {
        let mut out = Encoder::new();
        tables.encode(&mut out);
        assets.encode(&mut out);
        let data = canonical::hash(out.finish().as_flattened());
        Self { independent, data }
    }

    pub fn append(self, records: &mut Vec<u8>) {
        records.push(Self::TAG);
        records.extend(Self::LEN.to_le_bytes());
        records.extend([Self::VERSION, self.independent as u8]);
        records.extend(self.data);
    }

    pub fn find(mut records: &[u8]) -> Option<Self> {
        while records.len() >= 5 {
            let tag = records[0];
            let len = u32::from_le_bytes(records[1..5].try_into().ok()?) as usize;
            let (body, rest) = records[5..].split_at_checked(len)?;
            if tag == Self::TAG {
                let [Self::VERSION, mode @ 0..=1, data @ ..] = body else {
                    return None;
                };
                return Some(Self {
                    independent: *mode == 1,
                    data: data.try_into().ok()?,
                });
            }
            records = rest;
        }
        None
    }

    pub fn check(self, independent: bool) -> Result<(), &'static str> {
        if self.independent == independent {
            Ok(())
        } else if self.independent {
            Err(NEED_INDEPENDENT)
        } else {
            Err(NEED_NORMAL)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{chunks, save::write};

    #[test]
    fn both_modes_round_trip_after_other_records_without_changing_counted_bytes() {
        let chunks = [chunks::Chunk {
            id: 1,
            flags: 0,
            data: (0..=255).collect(),
        }];
        let original = write::container(&chunks);
        for independent in [false, true] {
            let marker = SaveMode::new(independent, &1u32, &2u32);
            let mut records = vec![99, 1, 0, 0, 0, 42];
            marker.append(&mut records);
            let bytes = write::write_packed_fan(&chunks, Some(&records)).unwrap();
            assert!(crate::pack::unpack(&bytes).unwrap().starts_with(&original));
            assert_eq!(chunks::load_packed(&bytes).unwrap(), chunks);
            let (_, fan) = chunks::load_packed_fan(&bytes).unwrap();
            let read = SaveMode::find(&fan.unwrap()).unwrap();
            assert_eq!(read, marker);
            assert_eq!(read.check(independent), Ok(()));
            assert_eq!(
                read.check(!independent),
                Err(if independent {
                    NEED_INDEPENDENT
                } else {
                    NEED_NORMAL
                })
            );
        }
    }

    #[test]
    fn older_saves_and_incomplete_records_have_no_marker() {
        for records in [
            &[][..],
            &[99, 0, 0, 0, 0],
            &[SaveMode::TAG, 255, 255, 255, 255],
        ] {
            assert_eq!(SaveMode::find(records), None);
        }
    }
}
