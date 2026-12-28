# SPDX-License-Identifier: GPL-3.0-or-later
"""Exercise the Linux package and startup scripts with disposable files and mock programs.

No Linux graphics server, game assets, Rust cross-toolchain or network access is needed.
Run: python -m unittest discover -s tools -p test_linux_scripts.py
"""
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
SH = shutil.which("sh")
# Prefer bash beside sh: Windows may put WSL's bash.exe ahead of Git Bash on PATH.
_sibling = Path(SH).with_name("bash" + Path(SH).suffix) if SH else None
BASH = str(_sibling) if _sibling and _sibling.is_file() else shutil.which("bash")


def shell_path(path):
    """A filesystem path understood by POSIX shells, including Git Bash on Windows."""
    text = Path(path).resolve().as_posix()
    if os.name == "nt" and len(text) > 2 and text[1:3] == ":/":
        return "/" + text[0].lower() + text[2:]
    return text


@unittest.skipUnless(BASH and SH, "POSIX shells required")
class LinuxScripts(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="opengoc shell ")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.env = os.environ.copy()
        for key in ("CARGO_TARGET_DIR", "CARGO_BUILD_TARGET", "OPENGOC_GAME_DIR", "OPENGOC_GAME_EXE"):
            self.env.pop(key, None)
        self.env["XDG_CONFIG_HOME"] = shell_path(self.root / "config space")
        self.env["HOME"] = shell_path(self.root / "home")

    def script(self, path, text):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(text.encode("utf-8"))  # LF scripts, including on Python < 3.10.
        path.chmod(0o755)
        return path

    def package_fixture(self):
        repo = self.root / "repo space"
        (repo / "tools/linux").mkdir(parents=True)
        shutil.copyfile(ROOT / "tools/package_linux.sh", repo / "tools/package_linux.sh")
        shutil.copyfile(ROOT / "tools/linux/build_package.sh", repo / "tools/linux/build_package.sh")
        shutil.copyfile(ROOT / "tools/linux/opengoc.sh", repo / "tools/linux/opengoc.sh")
        shutil.copyfile(ROOT / "tools/linux/opengoc.desktop", repo / "tools/linux/opengoc.desktop")
        (repo / "assets").mkdir()
        for name in ("opengoc-256.png", "opengoc-512.png"):
            shutil.copyfile(ROOT / "assets" / name, repo / "assets" / name)
        (repo / "LICENSES").mkdir()
        for name in ("README.md", "THIRD_PARTY.md", "LICENSE", "NOTICE", "LICENSES/OFL-1.1-fonts.txt", "LICENSES/BSD-3-Clause-crypto.txt"):
            (repo / name).write_text("fixture\n", encoding="ascii")
        # build_package.sh reads the workspace version, touches the game's main.rs and checks --version.
        (repo / "Cargo.toml").write_text('[workspace.package]\nversion = "9.9.9"\n', encoding="ascii")
        (repo / "crates/game/src").mkdir(parents=True)
        (repo / "crates/game/src/main.rs").write_text("fn main() {}\n", encoding="ascii")
        self.script(repo / "mock-bin/strip", "#!/bin/sh\nexit 0\n")
        self.script(repo / "mock-bin/cargo", """#!/bin/bash
set -eu
manifest= target=${CARGO_TARGET_DIR:-}
while [ $# -gt 0 ]; do
    case $1 in
    --manifest-path) manifest=$2; shift ;;
    --target-dir) target=$2; shift ;;
    esac
    shift
done
[ -n "$target" ] || target=$(dirname "$manifest")/target
mkdir -p "$target/release"
cat > "$target/release/game" <<'GAME'
#!/bin/sh
if [ "${1:-}" = --version ]; then echo "opengoc 9.9.9"; else echo "fresh mocked game"; fi
GAME
chmod +x "$target/release/game"
""")
        self.env["PATH"] = str(repo / "mock-bin") + os.pathsep + self.env["PATH"]
        return repo

    def package(self, repo, extra_env=None):
        env = self.env.copy()
        env.update(extra_env or {})
        out = self.root / "output space/package.tar.gz"
        result = subprocess.run([BASH, shell_path(repo / "tools/package_linux.sh"), shell_path(out)],
                                cwd=self.root, env=env, text=True, capture_output=True)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        with tarfile.open(out) as archive:
            packaged = archive.extractfile("opengoc-linux/opengoc").read()
            self.assertIn(b"fresh mocked game", packaged)
            self.assertNotIn(b"stale game", packaged)
            if os.name != "nt":  # Git Bash on NTFS cannot preserve Unix mode bits in its tar output.
                self.assertEqual(archive.getmember("opengoc-linux/opengoc").mode & 0o111, 0o111)
            self.assertIn("opengoc-linux/opengoc.sh", archive.getnames())
            for name in ("opengoc.desktop", "opengoc-256.png", "opengoc-512.png"):
                self.assertIn("opengoc-linux/" + name, archive.getnames())

    def test_linux_entry_points_have_lf_line_endings(self):
        for name in ("tools/package_linux.sh", "tools/linux/opengoc.sh"):
            with self.subTest(script=name):
                self.assertNotIn(b"\r\n", (ROOT / name).read_bytes())

    def test_package_default_target_and_paths_with_spaces(self):
        self.package(self.package_fixture())

    def test_package_uses_cargo_target_dir_not_a_stale_default_binary(self):
        repo = self.package_fixture()
        stale = repo / "target/release/game"
        stale.parent.mkdir(parents=True)
        stale.write_text("stale game\n", encoding="ascii")
        self.package(repo, {"CARGO_TARGET_DIR": "custom build space"})

    def startup_fixture(self):
        package = self.root / "package space"
        package.mkdir()
        script = package / "opengoc.sh"
        shutil.copyfile(ROOT / "tools/linux/opengoc.sh", script)
        self.script(package / "opengoc", """#!/bin/sh
printf '%s\\n' "$@" > "$ARG_LOG"
exit "${GAME_STATUS:-0}"
""")
        self.env["ARG_LOG"] = shell_path(self.root / "args.txt")
        return script

    def start(self, script, *args, status=0):
        self.env["GAME_STATUS"] = str(status)
        return subprocess.run([SH, shell_path(script), *map(str, args)], cwd=self.root,
                              env=self.env, text=True, capture_output=True, stdin=subprocess.DEVNULL)

    def test_save_folder_is_remembered_only_after_success_and_reset_leaves_files(self):
        script = self.startup_fixture()
        saves = self.root / "test version"
        saves.mkdir()
        marker = saves / "existing.01"
        marker.write_bytes(b"unchanged")
        pref = self.root / "config space/opengoc/save-dir"
        args = ["--save-dir", "test version", "--game-dir", "install"]
        self.assertEqual(self.start(script, *args, status=2).returncode, 2)
        self.assertFalse(pref.exists())
        result = self.start(script, *args)
        self.assertEqual(result.returncode, 0, result.stderr)
        folder = pref.read_text().strip()
        self.assertTrue(folder.endswith("/test version"))
        self.assertEqual(self.start(script, "--game-dir", "install").returncode, 0)
        self.assertEqual((self.root / "args.txt").read_text().splitlines(),
                         ["--game-dir", "install", "--save-dir", folder])
        self.assertEqual(self.start(script, "--reset-save-dir", "--game-dir", "install").returncode, 0)
        self.assertFalse(pref.exists())
        self.assertEqual((self.root / "args.txt").read_text().splitlines(), ["--game-dir", "install"])
        self.assertEqual(marker.read_bytes(), b"unchanged")

    def test_startup_explicit_selector_passes_arguments_unchanged(self):
        script = self.startup_fixture()
        args = ["--game-exe", "/data/game space/game.exe", "--png", "a b.png"]
        result = self.start(script, *args)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((self.root / "args.txt").read_text().splitlines(), args)
        self.assertFalse((self.root / "config space/opengoc/game-dir").exists())
        self.assertEqual((self.root / "config space/opengoc/game-exe").read_text().splitlines(),
                         ["/data/game space/game.exe"])

    def test_startup_folder_selector_alone_is_passed_through_and_not_remembered(self):
        script = self.startup_fixture()
        args = ["--game-dir", "/data/game space", "--windowed"]
        result = self.start(script, *args)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((self.root / "args.txt").read_text().splitlines(), args)
        self.assertFalse((self.root / "config space/opengoc").exists())

    def test_startup_remembers_a_chosen_executable_and_reuses_it(self):
        script = self.startup_fixture()
        install = self.root / "game space"
        (install / "data").mkdir(parents=True)
        (install / "game.exe").write_bytes(b"fixture")
        remembered = self.root / "config space/opengoc/game-exe"
        args = ["--game-exe", "game space/game.exe", "--game-dir", "game space/data", "--windowed"]
        result = self.start(script, *args, status=3)
        self.assertEqual(result.returncode, 3, result.stderr)
        self.assertEqual((self.root / "args.txt").read_text().splitlines(), args)
        self.assertFalse(remembered.exists(), "a failed start is not remembered")
        result = self.start(script, *args)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("Remembered the game executable", result.stdout)
        exe, data = remembered.read_text().splitlines()
        self.assertTrue(exe.startswith("/") and exe.endswith("/game space/game.exe"), exe)
        self.assertTrue(data.startswith("/") and data.endswith("/game space/data"), data)
        result = self.start(script, "--windowed")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("Using the remembered game executable", result.stdout)
        self.assertEqual((self.root / "args.txt").read_text().splitlines(),
                         ["--game-exe", exe, "--game-dir", data, "--windowed"])
        # Without --game-dir only the executable is stored and passed.
        result = self.start(script, "--game-exe", "game space/game.exe")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(remembered.read_text().splitlines(), [exe])
        result = self.start(script)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((self.root / "args.txt").read_text().splitlines(), ["--game-exe", exe])

    def test_startup_folder_replaces_a_remembered_executable(self):
        script = self.startup_fixture()
        install = self.root / "game space"
        install.mkdir()
        (install / "game.exe").write_bytes(b"fixture")
        remembered = self.root / "config space/opengoc/game-exe"
        self.assertEqual(self.start(script, "--game-exe", "game space/game.exe").returncode, 0)
        self.assertTrue(remembered.exists())
        result = self.start(script, "game space")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse(remembered.exists())
        result = self.start(script)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("Using the remembered game folder", result.stdout)
        self.assertEqual((self.root / "args.txt").read_text().splitlines()[0], "--game-dir")

    def test_startup_ignores_a_remembered_executable_that_is_gone(self):
        script = self.startup_fixture()
        self.assertEqual(self.start(script, "--game-exe", "/nowhere/game.exe").returncode, 0)
        result = self.start(script, "--windowed")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("the remembered game executable is gone", result.stderr)
        self.assertIn("no game folder given and none remembered", result.stderr)

    def test_startup_requires_input_without_a_remembered_folder(self):
        result = self.start(self.startup_fixture(), "--windowed")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("no game folder given and none remembered", result.stderr)

    def test_startup_remembers_only_successful_game_and_reuses_it(self):
        script = self.startup_fixture()
        install = self.root / "game space"
        install.mkdir()
        (install / "game.exe").write_bytes(b"fixture")
        (install / "launcher.exe").write_bytes(b"another fixture")
        # Work from the temp cwd with relative names, including spaces, like an unpacked package.
        # The wrapper passes the directory for OpenGOC's PE-aware selector instead of guessing by file size.
        result = self.start(script, "game space", "--windowed", status=7)
        self.assertEqual(result.returncode, 7, result.stderr)
        passed_args = (self.root / "args.txt").read_text().splitlines()
        self.assertEqual(passed_args[0], "--game-dir")
        self.assertTrue(passed_args[1].endswith("/game space"), passed_args)
        self.assertNotIn("--game-exe", passed_args)
        config = self.root / "config space/opengoc/game-dir"
        self.assertFalse(config.exists())
        result = self.start(script, "game space", "--windowed")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue(config.exists())
        result = self.start(script, "--windowed")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("Using the remembered game folder", result.stdout)
        self.assertEqual((self.root / "args.txt").read_text().splitlines()[-1], "--windowed")


if __name__ == "__main__":
    unittest.main()
