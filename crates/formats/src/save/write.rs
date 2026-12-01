// SPDX-License-Identifier: GPL-3.0-or-later
//! Save writer (docs/formats/save_write.md): chunk container + packer. The game's writer is `0x65D320`
//! (chunks via `write 0x5F1220`), the file is packed by `0x42CA70`.

use crate::chunks::Chunk;
use crate::Result;

/// Chunk container bytes: `u32 count`, then per chunk `u8 id; u32 flags; u32 size; data` in the given order.
pub fn container(chunks: &[Chunk]) -> Vec<u8> {
    let mut o = Vec::with_capacity(4 + chunks.iter().map(|c| 9 + c.data.len()).sum::<usize>());
    o.extend_from_slice(&(chunks.len() as u32).to_le_bytes());
    for c in chunks {
        o.push(c.id);
        o.extend_from_slice(&c.flags.to_le_bytes());
        o.extend_from_slice(&(c.data.len() as u32).to_le_bytes());
        o.extend_from_slice(&c.data);
    }
    o
}

/// File bytes as stored on disk (same as the original's output for the same chunks).
pub fn write_packed(chunks: &[Chunk]) -> Result<Vec<u8>> {
    crate::pack_write::pack(&container(chunks))
}

/// [`write_packed`] with a Fan edition block after the last chunk (`chunks::FAN_MAGIC`, read back by
/// `chunks::fan_block`); `None` (no Fan data) writes exactly what [`write_packed`] writes.
pub fn write_packed_fan(chunks: &[Chunk], fan: Option<&[u8]>) -> Result<Vec<u8>> {
    crate::pack_write::pack_owned(container_fan(chunks, fan))
}

/// The unpacked container of `chunks` with the Fan block `fan` after the last chunk ([`write_packed_fan`]).
fn container_fan(chunks: &[Chunk], fan: Option<&[u8]>) -> Vec<u8> {
    let mut d = container(chunks);
    if let Some(b) = fan {
        d.extend_from_slice(&crate::chunks::FAN_MAGIC);
        d.extend_from_slice(&(b.len() as u32).to_le_bytes());
        d.extend_from_slice(b);
    }
    d
}

/// The file of a whole save with the Fan block's other records `fan` (`None`: none): [`write_packed_fan`] of
/// [`super::write_chunks::chunks`]. A large city ([`super::Save::is_wide`], the Fan V2 layout) gets the format record
/// ([`super::FanFormat`]) first in its Fan block; every other save is written exactly as before (no block without
/// `fan`).
pub fn save_file(s: &super::Save, fan: Option<&[u8]>) -> Result<Vec<u8>> {
    let chunks = super::write_chunks::chunks(s);
    if s.is_wide() {
        let mut b = super::FanFormat::record_gangs(s.game.city.blocks_w, s.game.city.blocks_h, s.gang_count());
        b.extend_from_slice(fan.unwrap_or_default());
        write_packed_fan(&chunks, Some(&b))
    } else {
        write_packed_fan(&chunks, fan)
    }
}

/// [`save_file`] that takes the save and lets go of each stage as soon as the next one is built (the save, its
/// chunks, the container, the stage-1 data): the same bytes with a lower peak (run 82 k, gate P9 of
/// docs/fan_large_city.md: a Huge city's save is about 13 MB unpacked, and holding every stage at once took about
/// 75 MB on top of the game).
pub fn save_file_owned(s: super::Save, fan: Option<&[u8]>) -> Result<Vec<u8>> {
    let record = s.is_wide().then(|| {
        let mut b = super::FanFormat::record_gangs(s.game.city.blocks_w, s.game.city.blocks_h, s.gang_count());
        b.extend_from_slice(fan.unwrap_or_default());
        b
    });
    let chunks = super::write_chunks::chunks_owned(s);
    let d = container_fan(&chunks, record.as_deref().or(fan));
    drop(chunks);
    crate::pack_write::pack_owned(d)
}
