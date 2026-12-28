# SPDX-License-Identifier: GPL-3.0-or-later
"""Reuse Blender renders between review builds, keyed by what each render step reads.

A step's key covers the Blender version, the step's arguments, the Python files its
scripts can import and every data file under tools/ui_art and tools/blender. Entries
live in <folder>/<step>/<key>/ and are never edited; delete the folder to start again.
"""
import ast
import hashlib
import os
import re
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
                yield 0, alias.name
        elif isinstance(node, ast.ImportFrom):
            if node.module:
                yield node.level, node.module
            for alias in node.names:
                yield node.level, f'{node.module}.{alias.name}' if node.module else alias.name


def _needs_pillow(tree):
    """Blender has no Pillow, so a file that imports it at the top is never loaded there."""
    top = [node for node in tree.body if isinstance(node, (ast.Import, ast.ImportFrom))]
    return any(name.split('.')[0] == 'PIL' for _, name in _imports(ast.Module(body=top, type_ignores=[])))


def _directory(expr, path, names):
    """Recognise the studios' file-relative paths without executing their code."""
    if isinstance(expr, ast.BinOp) and isinstance(expr.op, ast.Div):
        base = _directory(expr.left, path, names)
        if base and isinstance(expr.right, ast.Constant) and isinstance(expr.right.value, str):
            return (base / expr.right.value).resolve()
        return None
    text = ast.unparse(expr)
    if isinstance(expr, ast.Call) and text.startswith('str(') and len(expr.args) == 1:
        return _directory(expr.args[0], path, names)
    if text == 'os.path.dirname(__file__)':
        return path.parent
    match = re.fullmatch(r'(?:pathlib\.)?Path\(__file__\)(?:\.resolve\(\))?\.parents?(?:\[(\d+)\])?', text)
    if match:
        index = int(match[1] or 0)
        if index < len(path.parents):
            return path.parents[index]
    return names.get(text)


def _events(tree, path, packaged):
    """Imports and search path edits in source order, including late imports."""
    # Portrait modules have separate package and standalone import blocks.
    body = []
    for stmt in tree.body:
        if isinstance(stmt, ast.If) and isinstance(stmt.test, ast.Name) and stmt.test.id == '__package__':
            body.extend(stmt.body if packaged else stmt.orelse)
        else:
            body.append(stmt)
    nodes = [node for stmt in body for node in ast.walk(stmt)]
    functions = [(stmt.lineno, stmt.end_lineno) for stmt in body if isinstance(stmt, ast.FunctionDef)]
    refs = {n for n in nodes if isinstance(n, ast.Attribute) and n.attr == 'path'
            and isinstance(n.value, ast.Name) and n.value.id == 'sys'}
    names, events = {}, []
    for node in nodes:
        if isinstance(node, (ast.Import, ast.ImportFrom)):
            events.append((node.lineno, node))
        elif isinstance(node, ast.Assign):
            for target in node.targets:
                if isinstance(target, ast.Name) and target.id in ('HERE', '_HERE'):
                    names[target.id] = _directory(node.value, path, names)
                if (isinstance(target, ast.Subscript) and target.value in refs
                        and ast.unparse(target.slice) == ':0' and isinstance(node.value, ast.List)):
                    refs.remove(target.value)
                    for index, item in enumerate(node.value.elts):
                        events.append((node.lineno, (index, _directory(item, path, names))))
        elif isinstance(node, ast.Call) and isinstance(node.func, ast.Attribute) and node.func.value in refs:
            if node.func.attr == 'append' and len(node.args) == 1:
                index = None
            elif (node.func.attr == 'insert' and len(node.args) == 2
                  and isinstance(node.args[0], ast.Constant) and isinstance(node.args[0].value, int)):
                index = node.args[0].value
            else:
                continue
            refs.remove(node.func.value)
            events.append((node.lineno, (index, _directory(node.args[-1], path, names))))
        elif isinstance(node, ast.Compare) and isinstance(node.ops[0], ast.NotIn):
            refs.discard(node.comparators[0])
    # Computed paths (the coachwork glob) and temporary replacements (the
    # stock sitting) keep the old broad search for this file alone.
    broad = bool(refs) or any(isinstance(e, tuple) and e[1] is None for _, e in events)
    early, late = [], []
    for line, event in sorted(events, key=lambda item: item[0]):
        target = late if any(start <= line <= end for start, end in functions) else early
        target.append(event)
    return early, late, broad


def sources(scripts, tools=TOOLS):
    """Follow package-relative imports and the local search paths of each studio."""
    files = [*tools.glob('*.py'), *(p for tree in TREES for p in (tools/tree).rglob('*.py'))]
    modules = {}
    for path in files:
        parts = path.relative_to(tools).with_suffix('').parts
        if parts[-1] == '__init__':
            parts = parts[:-1]
        for start in range(len(parts)):
            root = tools.joinpath(*parts[:start])
            modules.setdefault('.'.join(parts[start:]), []).append((root, path))

    found, parsed, seen = set(), {}, set()
    dirs, deferred = [], []

    def visit(path, packaged=False):
        if (path, packaged) in seen:
            return
        seen.add((path, packaged))
        found.add(path)
        if path not in parsed:
            parsed[path] = ast.parse(path.read_bytes())
        early, late, broad = _events(parsed[path], path, packaged)
        if late:
            deferred.append((path, late, broad))
        follow(path, early, broad)

    def follow(path, events, broad):
        for event in events:
            if isinstance(event, tuple):
                index, folder = event
                if folder is not None:
                    dirs.insert(len(dirs) if index is None else index, folder)
                continue
            for level, name in _imports(event):
                roots = [path.parents[level-1]] if level else [*dirs, path.parent]
                parts = name.split('.')
                for end in range(1, len(parts)+1):
                    candidates = modules.get('.'.join(parts[:end]), ())
                    if not broad or level:
                        candidates = [(root, other) for root, other in candidates if root in roots]
                        candidates.sort(key=lambda pair: roots.index(pair[0]))
                    for root, other in candidates:
                        if other not in parsed:
                            parsed[other] = ast.parse(other.read_bytes())
                        if not _needs_pillow(parsed[other]):
                            visit(other, bool(level) or end > 1 or other.name == '__init__.py')
                            if not broad or level:
                                break

    # A module's edits also affect subsequent imports in its caller.
    for script in scripts:
        path = Path(script).resolve()
        dirs.append(path.parent)
        visit(path)
    # A function can use directories added after its definition. Following
    # these imports can itself enqueue more functions.
    for path, events, broad in deferred:
        follow(path, events, broad)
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
