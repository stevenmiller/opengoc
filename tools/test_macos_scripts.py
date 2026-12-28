# SPDX-License-Identifier: GPL-3.0-or-later
"""Exercise the macOS package layout without Xcode or game files."""
import os
from pathlib import Path
import plistlib
import re
import subprocess
import tempfile
import unittest

if __package__:
    from .test_linux_scripts import BASH, ROOT, shell_path
else:
    from test_linux_scripts import BASH, ROOT, shell_path

SCRIPT = ROOT / "tools/macos/build_app.sh"


class MacPackage(unittest.TestCase):
    def test_legal_files_cover_both_player_packages(self):
        def notices(path):
            return set(re.findall(r"LICENSES/[\w.-]+\.txt", path.read_text(encoding="utf-8")))

        linux = notices(ROOT / "tools/linux/build_package.sh")
        windows = notices(ROOT / "tools/make_player_package.ps1")
        self.assertTrue(linux and windows)
        self.assertEqual(notices(SCRIPT), windows | linux)
        self.assertNotIn(b"\r\n", SCRIPT.read_bytes())

    @unittest.skipUnless(BASH, "Bash required")
    def test_universal_bundle_and_payload(self):
        with tempfile.TemporaryDirectory(prefix="mac package ") as temp:
            work = Path(temp)
            mock = work / "tools"
            mock.mkdir()
            # Keep a copy of what ditto would zip. The mock lipo needs both fresh inputs.
            commands = {
                "cargo": '''
while [ "$#" -gt 0 ]; do
    case "$1" in
    --target-dir) dest=$2; shift ;;
    --target) triple=$2; shift ;;
    esac
    shift
done
mkdir -p "$dest/$triple/release"
printf '#!/bin/sh\\necho %s\\n' "$VERSION" > "$dest/$triple/release/game"
''',
                "lipo": '''
if [ "$1" = -create ]; then
    test -f "$2" && test -f "$3" || exit 1
    [[ "$2" == */aarch64-apple-darwin/release/game && "$3" == */x86_64-apple-darwin/release/game ]]
    cp "$2" "$5"
else
    test "$2 $3 $4" = '-verify_arch arm64 x86_64'
fi
''',
                "sips": 'test -f "$4"; touch "$6"',
                "iconutil": 'test -f "$3/icon_512x512@2x.png"; touch "$5"',
                "plutil": 'test -f "${!#}"',
                "codesign": 'test -f "${!#}/Contents/Resources/OpenGOC.icns"; echo "$1" >> "$WORK/signing"',
                "ditto": 'cp -R "$4" "$WORK/"; touch "$5"',
            }
            for name, body in commands.items():
                path = mock / name
                path.write_bytes(("#!/usr/bin/env bash\nset -eu\n" + body + "\n").encode())
                path.chmod(0o755)
            version = re.search(r'^version = "([^"]+)"', (ROOT / "Cargo.toml").read_text(), re.M)[1]
            env = dict(os.environ, WORK=shell_path(work), CARGO_TARGET_DIR="build space", VERSION=version)
            result = subprocess.run([BASH, "-c", 'export PATH="$WORK/tools:$PATH"; bash "$1" "output space/app.zip"',
                                     "test", shell_path(SCRIPT)], cwd=work, env=env, text=True, capture_output=True)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertTrue((work / "output space/app.zip").is_file())
            self.assertEqual((work / "signing").read_text().splitlines(), ["--force", "--verify"])
            bundle = work / "OpenGOC.app/Contents"
            info = plistlib.loads((bundle / "Info.plist").read_bytes())
            self.assertEqual(info["CFBundlePackageType"], "APPL")
            self.assertTrue(info["NSHighResolutionCapable"])
            self.assertTrue((bundle / "MacOS" / info["CFBundleExecutable"]).is_file())
            resources = bundle / "Resources"
            expected = {"README.md", "THIRD_PARTY.md", "LICENSE", "NOTICE", "AUTHORS.md", "macos.md", info["CFBundleIconFile"]}
            expected.update(re.findall(r"LICENSES/[\w.-]+\.txt", SCRIPT.read_text()))
            self.assertEqual({p.relative_to(resources).as_posix() for p in resources.rglob("*") if p.is_file()}, expected)


if __name__ == "__main__":
    unittest.main()
