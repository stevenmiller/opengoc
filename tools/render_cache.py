# SPDX-License-Identifier: GPL-3.0-or-later
"""Reuse Blender renders between review builds, keyed by what each render step reads.

A step's key covers the Blender version, the step's arguments, the Python files its
scripts can import and every data file under tools/ui_art and tools/blender. Entries
live in <folder>/<step>/<key>/ and are never edited; delete the folder to start again.
"""
import ast
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

TOOLS = Path(__file__).resolve().parent
TREES = ('ui_art', 'blender')
# Raise this if the cache itself changes what it stores.
FORMAT = 1


def _imports(tree):
    """Every module name a source file asks for, wherever the statement sits."""
    for node in ast.walk(tree):
        if isinstance(node, ast.Import):
            for alias in node.names:
                yield alias.name
        elif isinstance(node, ast.ImportFrom):
            if node.module:
                yield node.module
            for alias in node.names:
                yield f'{node.module}.{alias.name}' if node.module else alias.name


def _needs_pillow(tree):
    """Blender has no Pillow, so a file that imports it at the top is never loaded there."""
    top = [node for node in tree.body if isinstance(node, (ast.Import, ast.ImportFrom))]
    return any(name.split('.')[0] == 'PIL' for name in _imports(ast.Module(body=top, type_ignores=[])))


def sources(scripts, tools=TOOLS):
    """The scripts and every local file they may import.

    The studios edit sys.path, so a name is matched against every folder, not only the
    one Python would pick. That can only add files, never leave one out.
    """
    files = [*tools.glob('*.py'), *(p for tree in TREES for p in (tools/tree).rglob('*.py'))]
    modules = {}
    for path in files:
        parts = path.relative_to(tools).with_suffix('').parts
        if parts[-1] == '__init__':
            parts = parts[:-1]
        for start in range(len(parts)):
            modules.setdefault('.'.join(parts[start:]), set()).add(path)
    found, waiting, trees = set(), [Path(s).resolve() for s in scripts], {}
    while waiting:
        path = waiting.pop()
        if path in found:
            continue
        found.add(path)
        tree = trees.get(path) or ast.parse(path.read_bytes())
        for name in _imports(tree):
            parts = name.split('.')
            for end in range(1, len(parts)+1):
                for other in modules.get('.'.join(parts[:end]), ()):
                    trees[other] = trees.get(other) or ast.parse(other.read_bytes())
                    if not _needs_pillow(trees[other]):
                        waiting.append(other)
    return found


def data_files(tools=TOOLS):
    """Models, textures and tables the studios may open by path."""
    return {p for tree in TREES for p in (tools/tree).rglob('*')
            if p.is_file() and p.suffix not in ('.py', '.pyc') and '__pycache__' not in p.parts}


def blender_version(blender):
    text = subprocess.check_output([blender, '--version'], text=True, errors='replace')
    lines = [line.strip() for line in text.splitlines()]
    return '\n'.join(line for line in lines if line.startswith(('Blender ', 'build ')))


def private_files(found):
    """Models kept outside the repository, by the script that reads them: a render must not outlive a change of model."""
    named = os.environ.get('OPENGOC_M1911_FBX')
    if not named or not any(path.name == 'pistol.py' for path in found):
        return []
    model = Path(named)
    return [model, *sorted((model.parent/'textures').glob('*.png'))]


class Cache:
    def __init__(self, folder, blender, tools=TOOLS):
        self.folder, self.tools = Path(folder).resolve(), Path(tools).resolve()
        self.version = blender_version(blender)

    def key(self, scripts, args=(), blobs=()):
        digest = hashlib.sha256()

        def add(data):
            digest.update(f'{len(data)}:'.encode())
            digest.update(data)

        add(f'{FORMAT}\n{self.version}'.encode())
        for value in args:
            add(str(value).encode())
        add(b'--')
        for blob in blobs:
            add(blob)
        add(b'--')
        found = sources(scripts, self.tools)
        for path in sorted(found | data_files(self.tools)):
            add(path.relative_to(self.tools).as_posix().encode())
            add(path.read_bytes())
        for path in private_files(found):
            add(path.name.encode())
            add(path.read_bytes())
        return digest.hexdigest()[:32]

    def render(self, step, out, render, scripts, args=(), blobs=()):
        """Fill `out` from the cache, or call render(folder) and keep what it made.

        `scripts` are the files handed to Blender (their imports are followed), `args`
        whatever else changes the picture and `blobs` input generated at run time.
        Returns True on a hit.
        """
        key = self.key(scripts, args, blobs)
        entry = self.folder/step/key
        hit = entry.is_dir()
        if hit:
            shutil.copytree(entry, out, dirs_exist_ok=True)
        else:
            entry.parent.mkdir(parents=True, exist_ok=True)
            # A failed or interrupted render never gets the name a later run looks for.
            stage = Path(tempfile.mkdtemp(prefix='.tmp-', dir=entry.parent))
            try:
                render(stage)
                shutil.copytree(stage, out, dirs_exist_ok=True)
                # Not stored if a source changed while Blender was reading it.
                if any(stage.iterdir()) and key == self.key(scripts, args, blobs):
                    try:
                        stage.rename(entry)
                    except OSError:
                        if not entry.is_dir():  # otherwise another run stored it first
                            raise
            finally:
                if stage.exists():
                    shutil.rmtree(stage)
        print(f'{step}: {"cached" if hit else "rendered"} {key}', flush=True)
        return hit
