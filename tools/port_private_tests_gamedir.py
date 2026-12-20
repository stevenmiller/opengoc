# SPDX-License-Identifier: GPL-3.0-or-later
"""Port gitignored private sim tests from the removed `formats::DEFAULT_GAME_DIR` / tuple `GameDir(..)` API
(removed by df73c208) to `GameDir::new`, choosing the folder from GANGSTERS_DIR, then OPENGOC_GAME_DIR, then re/original.

Usage: python -I tools/port_private_tests_gamedir.py crates/sim/tests/world_save.rs [more files]
Idempotent. Only edits the files named on the command line."""
import re
import sys

CHAIN_OLD = re.compile(
    r'std::env::var_os\("GANGSTERS_DIR"\)\s*\.map\(PathBuf::from\)\s*\.into_iter\(\)\s*'
    r'\.chain\(\[PathBuf::from\(DEFAULT_GAME_DIR\), (Path::new\(env!\("CARGO_MANIFEST_DIR"\)\)\.join\("\.\./\.\./re/original"\))\]\)')
CHAIN_NEW = ('["GANGSTERS_DIR", "OPENGOC_GAME_DIR"].iter().filter_map(|k| std::env::var_os(k)).map(PathBuf::from)\n'
             r'        .chain([\1])')
DIRECT = re.compile(r'GameDir\((?:std::path::)?PathBuf::from\(DEFAULT_GAME_DIR\)\)')
DIRECT_NEW = ('GameDir::new(["GANGSTERS_DIR", "OPENGOC_GAME_DIR"].iter().find_map(|k| std::env::var_os(k))'
              '.map(std::path::PathBuf::from).unwrap_or_else(|| std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../re/original"))))')

for path in sys.argv[1:]:
    s = open(path, encoding="utf-8", newline="").read()
    t = s.replace("use formats::{GameDir, DEFAULT_GAME_DIR};", "use formats::GameDir;")
    t = CHAIN_OLD.sub(CHAIN_NEW, t)
    t = DIRECT.sub(DIRECT_NEW, t)
    t = t.replace(".map(GameDir)", ".map(GameDir::new)")
    if t != s:
        open(path, "w", encoding="utf-8", newline="").write(t)
        print("ported", path)
