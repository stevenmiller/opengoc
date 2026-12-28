// SPDX-License-Identifier: GPL-3.0-or-later
//! Multiplayer checkpoints on disk: the host's week-start checkpoints and each joining PC's seat ticket, in their
//! own user-data folder, apart from the player's saves. Files are written whole under a temporary name and then
//! linked to a new unique name, so a crash leaves either nothing or a complete file and nothing is ever
//! overwritten. Only this folder's own checkpoint files of the same game are pruned.
use super::checkpoint::{Checkpoint, Header, MAX_BYTES};
use super::*;
use std::io::Write;
use std::path::{Path, PathBuf};

const EXT: &str = "ogmp";
const TICKET: &str = "ogseat";
/// Week-start checkpoints kept per game (older ones of that game are removed).
pub const KEEP: usize = 6;

/// `<user data>/Multiplayer Checkpoints`: never the install, never `Saved Games`.
pub fn folder() -> PathBuf {
    crate::session::user_data_path("Multiplayer Checkpoints")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Writes `bytes` to a new file `name` in `dir`: never replaces an existing file.
fn write_new(dir: &Path, name: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("Cannot make the checkpoint folder: {e}"))?;
    let path = dir.join(name);
    let part = dir.join(format!(".{name}.part"));
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&part)
        .map_err(|e| format!("Cannot write a checkpoint: {e}"))?;
    let written = f.write_all(bytes).and_then(|()| f.sync_all());
    drop(f);
    if let Err(e) = written {
        let _ = std::fs::remove_file(&part);
        return Err(format!("Cannot write a checkpoint: {e}"));
    }
    // A hard link fails if the name exists; on file systems without links, check and rename.
    let linked = std::fs::hard_link(&part, &path).is_ok() || (!path.exists() && std::fs::rename(&part, &path).is_ok());
    let _ = std::fs::remove_file(&part);
    if !linked {
        return Err("Cannot name the checkpoint file".into());
    }
    Ok(path)
}

fn unique() -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_micros()).unwrap_or(0);
    format!("{t:x}-{}", N.fetch_add(1, Ordering::Relaxed))
}

/// Saves a checkpoint under a new name; keeps the newest [`KEEP`] of the same game.
pub fn save(dir: &Path, c: &Checkpoint) -> Result<PathBuf, String> {
    let game = hex(&c.header.manifest[..6]);
    let name = format!("game-{game}-week-{:03}-{}.{EXT}", c.header.week, unique());
    let path = write_new(dir, &name, &c.to_bytes())?;
    let mut same: Vec<_> = list(dir).into_iter().filter(|s| s.header.manifest == c.header.manifest).collect();
    // newest first: later week, then later boundary in the week, then later name
    for old in same.drain(..).skip(KEEP) {
        if old.path != path {
            let _ = std::fs::remove_file(&old.path);
        }
    }
    Ok(path)
}

pub struct Saved {
    pub path: PathBuf,
    pub header: Header,
}

/// The readable checkpoints in `dir`, newest first. Only the headers are read.
pub fn list(dir: &Path) -> Vec<Saved> {
    let Ok(entries) = std::fs::read_dir(dir) else { return vec![] };
    let mut out: Vec<Saved> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == EXT) && p.is_file())
        .filter_map(|path| {
            use std::io::Read;
            let mut head = vec![0u8; 4096 + 12];
            let mut f = std::fs::File::open(&path).ok()?;
            let n = f.read(&mut head).ok()?;
            let header = Checkpoint::peek(&head[..n]).ok()?;
            Some(Saved { path, header })
        })
        .collect();
    out.sort_by(|a, b| {
        (b.header.week, b.header.phase as u8, &b.path).cmp(&(a.header.week, a.header.phase as u8, &a.path))
    });
    out
}

/// Reads and checks a checkpoint file (size first, then header and body hash).
pub fn load(path: &Path) -> Result<Checkpoint, String> {
    let len = std::fs::metadata(path).map_err(|e| format!("Cannot read the checkpoint: {e}"))?.len();
    if len > (MAX_BYTES + 8192) as u64 {
        return Err("Checkpoint larger than the limit".into());
    }
    let bytes = std::fs::read(path).map_err(|e| format!("Cannot read the checkpoint: {e}"))?;
    Checkpoint::parse(&bytes)
}

/// What a joining PC keeps about a game it played: the identity the host checks when the game resumes. A LAN
/// identity check like the original's resume tag (docs/systems/multiplayer.md, `0x46C300`), not authentication.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Encode)]
pub struct Ticket {
    pub manifest: Hash,
    pub seat: u8,
    pub gang: u8,
    pub colour: u8,
}

pub fn save_ticket(dir: &Path, t: &Ticket) -> Result<(), String> {
    if find_ticket(dir, &t.manifest).is_some_and(|old| old == *t) {
        return Ok(());
    }
    let mut out = canonical::Encoder::capturing(false);
    t.encode(&mut out);
    let name = format!("seat-{}-{}.{TICKET}", hex(&t.manifest[..6]), unique());
    write_new(dir, &name, &out.finish_with_bytes().1).map(|_| ())
}

pub fn find_ticket(dir: &Path, manifest: &Hash) -> Option<Ticket> {
    let prefix = format!("seat-{}-", hex(&manifest[..6]));
    let mut names: Vec<_> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension().is_some_and(|x| x == TICKET)
                && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(&prefix))
        })
        .collect();
    names.sort();
    names.into_iter().rev().find_map(|p| {
        let bytes = std::fs::read(&p).ok().filter(|b| b.len() < 256)?;
        canonical::decode_all::<Ticket>(&bytes).ok().filter(|t| t.manifest == *manifest)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::multiplayer::checkpoint::tests::{compat, fixture};

    #[test]
    fn checkpoints_are_new_files_and_pruned_per_game() {
        let Some(f) = fixture("mp-store") else { return };
        let dir = std::env::temp_dir().join(format!("mp-store-{}-{}", std::process::id(), unique()));
        let d = Driver::new(Session::shared_city(&f.dir).unwrap(), 0, Roster::default(), [5; 32]).unwrap();
        let c = Checkpoint::take(&d, &compat()).unwrap();
        // A player's save of the same name pattern elsewhere and an unrelated file stay untouched.
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("notes.txt"), "keep").unwrap();
        let mut paths = vec![];
        for _ in 0..KEEP + 2 {
            paths.push(save(&dir, &c).unwrap());
        }
        let left = list(&dir);
        assert_eq!(left.len(), KEEP);
        assert!(dir.join("notes.txt").is_file());
        assert!(left.iter().all(|s| s.header == c.header));
        assert_eq!(load(&left[0].path).unwrap(), c);
        assert!(!std::fs::read_dir(&dir).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(".part")));
        // A damaged file is listed only if its header reads, and never loads.
        let bad = &left[0].path;
        let mut bytes = std::fs::read(bad).unwrap();
        let n = bytes.len();
        bytes[n - 5] ^= 1;
        std::fs::write(bad, bytes).unwrap();
        assert!(load(bad).is_err());
        // Tickets.
        let t = Ticket { manifest: [5; 32], seat: 1, gang: 2, colour: 3 };
        assert!(find_ticket(&dir, &t.manifest).is_none());
        save_ticket(&dir, &t).unwrap();
        save_ticket(&dir, &t).unwrap();
        assert_eq!(find_ticket(&dir, &t.manifest), Some(t));
        assert!(find_ticket(&dir, &[6; 32]).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
