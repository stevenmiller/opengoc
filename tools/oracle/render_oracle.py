# SPDX-License-Identifier: GPL-3.0-or-later
r"""Render oracle: the original's own street-view drawing in Unicorn, with software DirectDraw stand-ins.

    python tools/oracle/render_oracle.py --game-exe SELECTED_FILE --save UNPACKED_SAVE.bin --views VIEWS.txt --out OUT_PREFIX

Runs routines of the player's selected executable (read-only) on fabricated memory:
  * the C start-up initialisers and the game object constructor,
  * the original's art loaders (locations / map tiles / sprites) with *DirectDraw stand-ins*: `DirectDrawCreate`
    returns a fake IDirectDraw whose vtable slots point at addresses this script hooks; surfaces are plain memory
    (8 bits per pixel, palette-indexed, as the game requests), with a software Lock / Unlock / Blt / BltFast /
    SetColorKey,
  * the saved-game loader (chunks taken from an unpacked save), and then `StreetDraw_region` for each view.
The finished 8-bit frame buffer of every view is written to OUT_PREFIX.<n>.surf (never committed; see docs/ui-parity.md).
Only addresses and counts appear in the logs. Files are read through a read-only Win32 file layer rooted at the executable's folder.
"""
import argparse
import os
import pathlib
import struct
import sys
import time

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import pe_emu  # noqa: E402  (our Unicorn runner: image loader, fresh machine, stdcall import table)
from unicorn import (Uc, UcError, UC_HOOK_CODE, UC_HOOK_MEM_READ, UC_HOOK_MEM_READ_UNMAPPED,  # noqa: E402
                     UC_HOOK_MEM_WRITE_UNMAPPED,
                     UC_PROT_ALL, UC_ERR_EXCEPTION)
from unicorn.x86_const import (UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_EDX, UC_X86_REG_ESP,  # noqa: E402
                               UC_X86_REG_EIP, UC_X86_REG_EBP, UC_X86_REG_EBX, UC_X86_REG_ESI, UC_X86_REG_EDI)

SENTINEL = 0x7E500010  # return address of the called routine (not page 0: pe_emu's address would hide null calls)
STACK_TOP = pe_emu.STACK + pe_emu.STACK_SIZE - 0x1000
BIG_HEAP, BIG_HEAP_SIZE = 0x30000000, 0x30000000  # untouched pages cost nothing
COM_BASE = 0x7E300000  # vtable slot stubs: COM_BASE + kind * 0x400 + slot * 8
GAME_RAND, CRT_RAND = pe_emu.GAME_RAND, pe_emu.CRT_RAND
CRT_SRAND = 0x76B150  # _srand (docs/systems/rng.md: the portrait builders reseed the CRT here)
NEW_FNS, FREE_FNS, REALLOC_FN = pe_emu.NEW_FNS, pe_emu.FREE_FNS, pe_emu.REALLOC_FN
TEXTFILE_OPEN = 0x701470  # TextFile_open: reads (and for .xtx decrypts) a whole text file into a buffer


# GDI region calls the window classes make (a region handle is never looked at again here): name -> (argument bytes, result)
EXTRA_IMPORTS = {'CreateRectRgn': (16, 0x7000), 'CreateRectRgnIndirect': (4, 0x7000), 'CombineRgn': (12, 2),
                 'SetRectRgn': (20, 1), 'DeleteObject': (4, 1),
                 # the sound mixer / CD calls of the organiser's Volume page: no device (error results)
                 'mixerGetNumDevs': (0, 0), 'mixerOpen': (20, 2), 'mixerClose': (4, 0), 'mixerGetLineInfoA': (12, 1),
                 'mixerGetLineControlsA': (12, 1), 'mixerGetControlDetailsA': (12, 1), 'mixerSetControlDetails': (12, 1),
                 'mciSendCommandA': (16, 0x122), 'mciGetErrorStringA': (12, 0), 'timeGetDevCaps': (8, 0),
                 'timeBeginPeriod': (4, 0), 'timeEndPeriod': (4, 0),
                 # GDI objects (handles are never looked at again unless a call below reads them)
                 'CreatePalette': (4, 0x7100), 'SelectPalette': (12, 0x7101), 'RealizePalette': (4, 0),
                 'CreateCompatibleDC': (4, 0x7200), 'DeleteDC': (4, 1)}


class Stop(Exception):
    pass


# --------------------------------------------------------------------------------------------------------------------
# COM interface tables: slot name, argument count (this excluded).  Same order as the DirectX 5 headers (v1 interfaces).
IFACES = {
    'dd': ('IDirectDraw', [
        ('QueryInterface', 2), ('AddRef', 0), ('Release', 0), ('Compact', 0), ('CreateClipper', 3), ('CreatePalette', 4),
        ('CreateSurface', 3), ('DuplicateSurface', 2), ('EnumDisplayModes', 4), ('EnumSurfaces', 4),
        ('FlipToGDISurface', 0), ('GetCaps', 2), ('GetDisplayMode', 1), ('GetFourCCCodes', 2), ('GetGDISurface', 1),
        ('GetMonitorFrequency', 1), ('GetScanLine', 1), ('GetVerticalBlankStatus', 1), ('Initialize', 1),
        ('RestoreDisplayMode', 0), ('SetCooperativeLevel', 2), ('SetDisplayMode', 3), ('WaitForVerticalBlank', 2)]),
    'surf': ('IDirectDrawSurface', [
        ('QueryInterface', 2), ('AddRef', 0), ('Release', 0), ('AddAttachedSurface', 1), ('AddOverlayDirtyRect', 1),
        ('Blt', 5), ('BltBatch', 3), ('BltFast', 5), ('DeleteAttachedSurface', 2), ('EnumAttachedSurfaces', 2),
        ('EnumOverlayZOrders', 3), ('Flip', 2), ('GetAttachedSurface', 2), ('GetBltStatus', 1), ('GetCaps', 1),
        ('GetClipper', 1), ('GetColorKey', 2), ('GetDC', 1), ('GetFlipStatus', 1), ('GetOverlayPosition', 2),
        ('GetPalette', 1), ('GetPixelFormat', 1), ('GetSurfaceDesc', 1), ('Initialize', 2), ('IsLost', 0), ('Lock', 4),
        ('ReleaseDC', 1), ('Restore', 0), ('SetClipper', 1), ('SetColorKey', 2), ('SetOverlayPosition', 2),
        ('SetPalette', 1), ('Unlock', 1), ('UpdateOverlay', 5), ('UpdateOverlayDisplay', 1),
        ('UpdateOverlayZOrder', 2)]),
    'pal': ('IDirectDrawPalette', [
        ('QueryInterface', 2), ('AddRef', 0), ('Release', 0), ('GetCaps', 1), ('GetEntries', 4), ('Initialize', 3),
        ('SetEntries', 4)]),
    'clip': ('IDirectDrawClipper', [
        ('QueryInterface', 2), ('AddRef', 0), ('Release', 0), ('GetClipList', 3), ('GetHWnd', 1), ('Initialize', 2),
        ('IsClipListChanged', 1), ('SetClipList', 2), ('SetHWnd', 2)]),
}
KINDS = list(IFACES)


class Surface:
    def __init__(self, addr, w, h, bpp, buf, pitch, primary=False):
        self.addr, self.w, self.h, self.bpp, self.buf, self.pitch = addr, w, h, bpp, buf, pitch
        self.primary = primary
        self.key = None  # (low, high) source colour key, or None
        self.palette = 0
        self.attached = 0  # the back buffer of a primary surface
        self.locked = False


class Machine:
    """One long-lived Unicorn machine: the exe's image, a bump heap, the Win32 stand-ins and the DirectDraw fakes."""

    def __init__(self, game_exe, log=print):
        self.game_exe = pathlib.Path(game_exe).resolve()
        self.game_dir = self.game_exe.parent
        self.log = log
        _, segs, self.imports = pe_emu.load_pe(self.game_exe)
        self.mu = pe_emu.fresh(segs, self.imports)
        self.mu.mem_map(BIG_HEAP, BIG_HEAP_SIZE, UC_PROT_ALL)
        self.mu.mem_map(COM_BASE, 0x10000, UC_PROT_ALL)
        self.heap_next = BIG_HEAP
        self.blocks = {}
        self.hooks = {}
        self.error = None
        self.rand_state = 1
        self.tls = {}
        self.tls_next = 1
        self.files = {}  # handle -> [bytes, position]
        self.cwd = self.game_dir  # the current directory (SetCurrentDirectoryA); never outside the install
        self.opened = []  # names of the files the CRT opened (for the report)
        self.next_handle = 0x100
        self.surfaces = {}
        self.palettes = {}
        self.dd_obj = 0
        self.log_dd = bool(os.environ.get('RO_LOG_DD'))
        self.dd_calls = {}
        self.unhandled = {}
        self.divzero = 0
        self.clock = time.time()
        self.text_files = 0
        self.text_missing = []
        self.book_watch = 0  # a surface address: any blit from it is logged (the organiser's book picture, see Scene.organiser)
        self.read_watch = None  # (lo, hi) memory range: the first reads of it are logged with the reader's address
        self.read_hits = []
        self.mu.hook_add(UC_HOOK_MEM_READ_UNMAPPED | UC_HOOK_MEM_WRITE_UNMAPPED, self._lazy_map)
        if os.environ.get('RO_READ_WATCH'):  # opt-in: a hook on every read is slow (the book-picture experiment)
            self.mu.hook_add(UC_HOOK_MEM_READ, self._read_watch_hook)
        self.mu.hook_add(UC_HOOK_CODE, self._import_hook, begin=pe_emu.IMPORT_BASE,
                         end=pe_emu.IMPORT_BASE + 16 * len(self.imports))
        self.mu.hook_add(UC_HOOK_CODE, self._com_hook, begin=COM_BASE, end=COM_BASE + 0x10000)
        self.mu.mem_map(SENTINEL & ~0xFFF, 0x1000, UC_PROT_ALL)
        self.mu.hook_add(UC_HOOK_CODE, self._null_exec, begin=0, end=0xFFF)
        for a in NEW_FNS + FREE_FNS + (REALLOC_FN,):
            self.mu.hook_add(UC_HOOK_CODE, self._heap_hook, begin=a, end=a)
        self.mu.hook_add(UC_HOOK_CODE, self._rand_hook, begin=CRT_RAND, end=CRT_RAND)
        self.mu.hook_add(UC_HOOK_CODE, self._srand_hook, begin=CRT_SRAND, end=CRT_SRAND)
        self.mu.hook_add(UC_HOOK_CODE, self._textfile_hook, begin=TEXTFILE_OPEN, end=TEXTFILE_OPEN)
        self._build_vtables()
        self.trail = []
        if os.environ.get('RO_TRACE'):  # debugging aid: the last instruction addresses are printed on an error
            def tr(uc, a, s, u):
                self.trail.append(a)
                if len(self.trail) > 40:
                    self.trail.pop(0)
            self.mu.hook_add(UC_HOOK_CODE, tr, begin=0x401000, end=0x780000)

    def _read_watch_hook(self, uc, access, addr, size, value, user):
        if self.read_watch is None:
            return
        lo, hi = self.read_watch
        if lo <= addr < hi:
            pc = uc.reg_read(UC_X86_REG_EIP)
            sp = uc.reg_read(UC_X86_REG_ESP)
            caller = struct.unpack('<I', uc.mem_read(sp, 4))[0]
            rec = (pc, caller)
            if rec not in self.read_hits and len(self.read_hits) < 6:
                self.read_hits.append(rec)
                self.log('  [read] %x bytes from the watched range at %x read by %x (caller %x)' % (size, addr, pc, caller))

    def _null_exec(self, uc, addr, size, user):
        """Page 0 is mapped (zeros read lazily), so a call through a null pointer would run on silently: stop instead."""
        self.error = 'execution reached address %x (a call through a null pointer); from%s' % (addr, self.code_words(16))
        uc.emu_stop()

    # ----- memory / registers -------------------------------------------------------------------------------------
    def _lazy_map(self, uc, access, address, size, value, user):
        uc.mem_map(address & ~0xFFF, 0x1000, UC_PROT_ALL)
        return True

    def peek(self, a, n):
        for page in range(a & ~0xFFF, a + n, 0x1000):
            try:
                self.mu.mem_map(page, 0x1000, UC_PROT_ALL)
            except UcError:
                pass
        return bytes(self.mu.mem_read(a, n))

    def poke(self, a, data):
        for page in range(a & ~0xFFF, a + len(data), 0x1000):
            try:
                self.mu.mem_map(page, 0x1000, UC_PROT_ALL)
            except UcError:
                pass
        self.mu.mem_write(a, bytes(data))

    def u32(self, a):
        return struct.unpack('<I', self.peek(a, 4))[0]

    def w32(self, a, v):
        self.poke(a, struct.pack('<I', v & 0xFFFFFFFF))

    def reg(self, r):
        return self.mu.reg_read(r)

    def code_words(self, n=64):
        """Words on the stack that point into the exe's code (a rough call trace for an error report)."""
        esp = self.reg(UC_X86_REG_ESP)
        words = struct.unpack('<%dI' % n, self.peek(esp, 4 * n))
        return ''.join(' %x' % w for w in words if 0x401000 <= w < 0x780000)

    def cstr(self, a):
        out = bytearray()
        while True:
            b = self.peek(a + len(out), 1)[0]
            if not b:
                return out.decode('latin-1')
            out.append(b)

    def alloc(self, n, zero=True):
        a = self.heap_next
        self.heap_next += ((n + 15) & ~15) + 16
        self.blocks[a] = n
        return a

    def alloc_str(self, s):
        a = self.alloc(len(s) + 1)
        self.poke(a, s.encode('latin-1') + b'\0')
        return a

    # ----- calling conventions ------------------------------------------------------------------------------------
    def arg(self, i):
        return self.u32(self.reg(UC_X86_REG_ESP) + 4 + 4 * i)

    def ret(self, nbytes, value=None):  # stdcall / thiscall: callee pops its arguments
        esp = self.reg(UC_X86_REG_ESP)
        back = self.u32(esp)
        if value is not None:
            self.mu.reg_write(UC_X86_REG_EAX, value & 0xFFFFFFFF)
        self.mu.reg_write(UC_X86_REG_ESP, esp + 4 + nbytes)
        self.mu.reg_write(UC_X86_REG_EIP, back)

    def hook(self, addr, fn):
        """fn(machine) runs when execution reaches addr, instead of the instruction there (fn must set EIP/ESP)."""
        self.hooks[addr] = fn
        self.mu.hook_add(UC_HOOK_CODE, lambda uc, a, s, u: self._run_hook(a), begin=addr, end=addr)

    STATE = ('heap_next', 'blocks', 'rand_state', 'tls', 'tls_next', 'next_handle', 'surfaces', 'palettes', 'dd_obj',
             'vtables', 'text_files', 'divzero')

    def snapshot(self, path, extra):
        """Write the machine (memory pages that are not all zero, plus the Python-side state) for a later restore()."""
        import pickle
        import zlib
        pages = []
        for lo, hi, _ in self.mu.mem_regions():
            if lo == BIG_HEAP:
                hi = self.heap_next + 0x1000
            for a in range(lo, hi, 0x1000):
                d = bytes(self.mu.mem_read(a, 0x1000))
                if any(d) or a < 0x1000000:  # the exe's image pages are kept even when zero now
                    pages.append((a, d))
        state = {k: getattr(self, k) for k in self.STATE}
        state['surfaces'] = {a: dict(vars(s)) for a, s in self.surfaces.items()}  # plain data (no class in the pickle)
        pathlib.Path(path).write_bytes(zlib.compress(pickle.dumps((pages, state, extra)), 1))

    def restore(self, path):
        import pickle
        import zlib
        pages, state, extra = pickle.loads(zlib.decompress(pathlib.Path(path).read_bytes()))
        for a, d in pages:
            self.poke(a, d)
        surfaces = state.pop('surfaces')
        for k, v in state.items():
            setattr(self, k, v)
        self.surfaces = {}
        for a, d in surfaces.items():
            s = Surface(a, d['w'], d['h'], d['bpp'], d['buf'], d['pitch'], d['primary'])
            s.__dict__.update(d)
            self.surfaces[a] = s
        return extra

    def watch(self, addr, fn):
        """fn(machine) runs when execution reaches addr; the instruction there still executes (for call logs)."""
        self.mu.hook_add(UC_HOOK_CODE, lambda uc, a, s, u: fn(self), begin=addr, end=addr)

    def _run_hook(self, addr):
        try:
            self.hooks[addr](self)
        except Stop as e:
            self.error = str(e)
            self.mu.emu_stop()

    def call(self, func, this=0, *args, limit=4_000_000_000, edx=None):
        """Call a routine (thiscall: this in ECX, arguments on the stack). True if it returned."""
        sp = STACK_TOP
        for a in reversed(args):
            sp -= 4
            self.mu.mem_write(sp, struct.pack('<I', a & 0xFFFFFFFF))
        sp -= 4
        self.mu.mem_write(sp, struct.pack('<I', SENTINEL))
        self.mu.reg_write(UC_X86_REG_ESP, sp)
        self.mu.reg_write(UC_X86_REG_ECX, this)
        if edx is not None:  # fastcall: the second argument in EDX
            self.mu.reg_write(UC_X86_REG_EDX, edx)
        self.error = None
        start = func
        while True:
            try:
                self.mu.emu_start(start, SENTINEL, count=limit)
            except UcError as e:
                eip = self.reg(UC_X86_REG_EIP)
                if e.errno == UC_ERR_EXCEPTION:
                    ins = pe_emu._insn_at(self.mu.mem_read(eip, 16), eip)
                    if ins is not None and ins.mnemonic in ('div', 'idiv'):
                        self.mu.reg_write(UC_X86_REG_EAX, 0)
                        self.mu.reg_write(UC_X86_REG_EDX, 0)
                        self.divzero += 1
                        start = eip + ins.size
                        continue
                if self.error is None:
                    self.error = 'cpu error %s at %x' % (e, eip)
                self.log('  stack (code addresses):' + self.code_words())
                if self.trail:
                    self.log('  last instructions:' + ''.join(' %x' % x for x in self.trail))
                return False
            break
        if self.error is not None:
            return False
        if self.reg(UC_X86_REG_EIP) != SENTINEL:
            self.error = 'stopped at %x' % self.reg(UC_X86_REG_EIP)
            return False
        return True

    # ----- runtime stand-ins --------------------------------------------------------------------------------------
    def _heap_hook(self, uc, addr, size, user):
        esp = self.reg(UC_X86_REG_ESP)
        back = self.u32(esp)
        val = 0
        if addr in NEW_FNS:
            val = self.alloc(self.u32(esp + 4))
        elif addr == REALLOC_FN:
            old, n = self.u32(esp + 4), self.u32(esp + 8)
            val = self.alloc(n)
            if old in self.blocks:
                self.poke(val, self.peek(old, min(self.blocks[old], n)))
        self.mu.reg_write(UC_X86_REG_EAX, val)
        self.mu.reg_write(UC_X86_REG_ESP, esp + 4)
        self.mu.reg_write(UC_X86_REG_EIP, back)

    def _srand_hook(self, uc, addr, size, user):
        """The C runtime's `_srand` 0x76B150 (`{ ptd = __getptd(); ptd->_holdrand = seed; }`): the state the
        `_rand` hook above uses is this script's, so the real `_srand` would write to the CRT's thread data and leave
        the hooked sequence unseeded - which is what made every portrait's hat / clothes picks differ from the port's.
        The argument is cdecl: seed at [esp + 4]. Replaced here with `rand_state = seed` (MSVC: `_holdrand = seed`),
        which is also what the port's `sim::rng::CrtRng` does."""
        esp = self.reg(UC_X86_REG_ESP)
        seed = self.u32(esp + 4)
        if os.environ.get('RO_LOG_RAND'):
            self.log('  [srand] seed %d at %x' % (seed, self.u32(esp)))
        self.rand_state = seed
        self.mu.reg_write(UC_X86_REG_EAX, 0)
        self.mu.reg_write(UC_X86_REG_EIP, self.u32(esp))
        self.mu.reg_write(UC_X86_REG_ESP, esp + 8)

    def _rand_hook(self, uc, addr, size, user):  # the C runtime's rand(): a fixed generator (visual output only)
        self.rand_state = (self.rand_state * 214013 + 2531011) & 0xFFFFFFFF
        if os.environ.get('RO_LOG_RAND'):
            self.log('  [rand] %d (state %d) at %x' % ((self.rand_state >> 16) & 0x7FFF, self.rand_state, self.u32(self.reg(UC_X86_REG_ESP))))
        esp = self.reg(UC_X86_REG_ESP)
        self.mu.reg_write(UC_X86_REG_EAX, (self.rand_state >> 16) & 0x7FFF)
        self.mu.reg_write(UC_X86_REG_EIP, self.u32(esp))
        self.mu.reg_write(UC_X86_REG_ESP, esp + 4)

    def read_game_file(self, name):
        p = self.cwd / name.replace('\\', '/')
        try:
            return p.read_bytes()
        except OSError:
            return None

    def _textfile_hook(self, uc, addr, size, user):
        this = self.reg(UC_X86_REG_ECX)
        name = self.cstr(self.arg(0))
        d = self.text_bytes(name)
        if d is None:
            self.text_missing.append('%s (from %x; stack%s)' % (name, self.u32(self.reg(UC_X86_REG_ESP)), self.code_words(48)))
            self.ret(4, 0)
            return
        buf = self.alloc(len(d))
        self.poke(buf, d)
        for off, v in ((4, buf), (8, 0), (0xC, len(d)), (0x10, len(d))):
            self.w32(this + off, v)
        self.text_files += 1
        self.ret(4, 1)

    def text_bytes(self, name):
        d = self.read_game_file(name)
        low = name.lower()
        if d is not None:
            return xtx_decrypt(d) if low.endswith('.xtx') else d
        stem = name[:-4]
        alt = stem + ('.xtx' if low.endswith('.txt') else '.txt')
        d = self.read_game_file(alt)
        if d is None:
            return None
        return xtx_decrypt(d) if low.endswith('.txt') else d

    def known_palettes(self):
        """The install's palettes as {name: [(r, g, b), ...]}: `Graphics/game.pal` and the three organiser book pictures'
        (8-bit BMPs carry their own 256-entry palette; the file stores b, g, r, 0)."""
        if getattr(self, '_pal_cache', None) is not None:
            return self._pal_cache
        out = {}
        pal = self.game_dir / 'Graphics' / 'game.pal'
        try:
            t = pal.read_text(errors='replace').split()
            n = int(t[2])
            v = [int(x) for x in t[3:3 + 3 * n]]
            out['game.pal'] = [tuple(v[3 * i:3 * i + 3]) for i in range(n)]
        except OSError:
            pass
        for nm, rel in (('640 newspaper', 'Graphics/Interface/640/NEWSPAPER.bmp'),
                        ('800 newspaper', 'Graphics/Interface/800/newspaper.bmp'),
                        ('1024 newspaper', 'Graphics/Interface/800/newspaper1024.bmp')):
            try:
                d = (self.game_dir / rel).read_bytes()
                n = struct.unpack_from('<I', d, 46)[0]
                out[nm] = [tuple(d[54 + 4 * i + 2 - k] for k in range(3)) for i in range(min(n, 256))]
            except (OSError, struct.error):
                pass
        self._pal_cache = out
        return out

    # ----- Win32 imports ------------------------------------------------------------------------------------------
    def _import_hook(self, uc, addr, size, user):
        name = self.imports[(addr - pe_emu.IMPORT_BASE) // 16][1]
        fn = getattr(self, 'w_' + name, None)
        try:
            if fn is not None:
                fn()
                return
            if name in EXTRA_IMPORTS or name in pe_emu.IMPORTS:
                nbytes, val = EXTRA_IMPORTS.get(name) or pe_emu.IMPORTS[name]
                self.ret(nbytes, val)
                return
        except Stop as e:
            self.error = str(e)
            self.mu.emu_stop()
            return
        self.unhandled[name] = self.unhandled.get(name, 0) + 1
        self.error = 'import without stub: %s' % name
        self.mu.emu_stop()

    def w_HeapAlloc(self):
        self.ret(12, self.alloc(self.arg(2)))

    def w_GlobalAlloc(self):
        self.ret(8, self.alloc(self.arg(1)))

    def w_GlobalLock(self):
        self.ret(4, self.arg(0))

    def w_HeapSize(self):
        self.ret(12, self.blocks.get(self.arg(2), 0))

    def w_HeapFree(self):
        self.ret(12, 1)

    def w_HeapCreate(self):
        self.ret(12, 0x5000)

    def w_VirtualAlloc(self):
        self.ret(16, self.alloc(max(self.arg(1), 1)))

    def w_VirtualFree(self):
        self.ret(12, 1)

    def w_GlobalMemoryStatus(self):
        p = self.arg(0)
        self.w32(p + 4, 0)
        self.w32(p + 8, 0x4000000)  # 64 MB physical: the loaders' "enough memory" branch (>= 24 MB)
        self.ret(4, 0)

    def w_wsprintfA(self):
        """USER32 wsprintfA(buf, fmt, ...) (cdecl): %s %d %i %u %x %X %c %% with flags, width and precision."""
        buf, fmt, ap = self.arg(0), self.arg(1), self.reg(UC_X86_REG_ESP) + 12
        out, i, f = [], 0, self.cstr(fmt)
        while i < len(f):
            c = f[i]
            i += 1
            if c != '%':
                out.append(c)
                continue
            flags = ''
            while i < len(f) and f[i] in '-0+ #':
                flags += f[i]
                i += 1
            width = 0
            while i < len(f) and f[i].isdigit():
                width = width * 10 + int(f[i])
                i += 1
            prec = -1
            if i < len(f) and f[i] == '.':
                i += 1
                prec = 0
                while i < len(f) and f[i].isdigit():
                    prec = prec * 10 + int(f[i])
                    i += 1
            while i < len(f) and f[i] in 'lh':
                i += 1
            t = f[i] if i < len(f) else ''
            i += 1
            if t == 's':
                sp = self.u32(ap)
                ap += 4
                piece = self.cstr(sp) if sp else '(null)'
                if prec >= 0:
                    piece = piece[:prec]
            elif t in 'di':
                v = self.u32(ap)
                ap += 4
                piece = str(v - (1 << 32) if v & 0x80000000 else v)
            elif t == 'u':
                piece = str(self.u32(ap))
                ap += 4
            elif t in 'xX':
                piece = '%x' % self.u32(ap)
                ap += 4
                piece = piece.upper() if t == 'X' else piece
            elif t == 'c':
                piece = chr(self.u32(ap) & 0xFF)
                ap += 4
            elif t == '%':
                piece = '%'
            else:
                piece = ''
            if len(piece) < width:
                pad = width - len(piece)
                piece = piece + ' ' * pad if '-' in flags else ('0' if '0' in flags and t != 's' else ' ') * pad + piece
            out.append(piece)
        s = ''.join(out).encode('latin-1') + b'\0'
        self.poke(buf, s)
        esp = self.reg(UC_X86_REG_ESP)
        self.mu.reg_write(UC_X86_REG_EAX, len(s) - 1)
        self.mu.reg_write(UC_X86_REG_EIP, self.u32(esp))
        self.mu.reg_write(UC_X86_REG_ESP, esp + 4)  # cdecl: the caller pops the arguments

    def w_DrawTextA(self):
        """DrawTextA(hdc, text, n, rect, flags): with DT_CALCRECT only the rectangle is set (8 x 16 pixels per character: a
        stand-in, not Arial's metrics); without it nothing is drawn. Returns the text height."""
        text, n, rect, flags = self.arg(1), self.arg(2), self.arg(3), self.arg(4)
        n = (n if n < 0x7FFFFFFF and n != 0xFFFFFFFF else len(self.cstr(text)))
        if flags & 0x400 and rect:
            l, t, r, b = struct.unpack('<4i', self.peek(rect, 16))
            self.poke(rect, struct.pack('<4i', l, t, l + 8 * n, t + 16))
        self.ret(20, 16)

    def w_GetTextMetricsA(self):
        p = self.arg(1)
        self.poke(p, struct.pack('<5i', 16, 13, 3, 0, 0) + struct.pack('<3i', 8, 12, 0) + bytes(p and 0))  # tmHeight, ascent...
        self.ret(8, 1)

    def w_TlsAlloc(self):
        self.tls_next += 1
        self.ret(0, self.tls_next - 1)

    def w_TlsGetValue(self):
        self.ret(4, self.tls.get(self.arg(0), 0))

    def w_TlsSetValue(self):
        self.tls[self.arg(0)] = self.arg(1)
        self.ret(8, 1)

    def w_TlsFree(self):
        self.ret(4, 1)

    def w_GetCurrentThreadId(self):
        self.ret(0, 1)

    def w_GetCurrentDirectoryA(self):
        s = str(self.cwd).encode('latin-1') + b'\0'
        n, buf = self.arg(0), self.arg(1)
        if len(s) <= n:
            self.poke(buf, s)
        self.ret(8, len(s) - 1)

    def w_GetModuleFileNameA(self):
        s = str(self.game_exe).encode('latin-1') + b'\0'
        self.poke(self.arg(1), s[:self.arg(2)])
        self.ret(12, len(s) - 1)

    def w_GetFileAttributesA(self):
        p = self.game_dir / self.cstr(self.arg(0)).replace('\\', '/')
        self.ret(4, 0x10 if p.is_dir() else 0x20 if p.exists() else 0xFFFFFFFF)

    def w_SetCurrentDirectoryA(self):
        name = self.cstr(self.arg(0)).replace('\\', '/')
        p = (pathlib.Path(name) if os.path.isabs(name) else self.cwd / name).resolve()
        root = self.game_dir.resolve()
        ok = p.is_dir() and (p == root or root in p.parents)
        if ok:
            self.cwd = p
        self.ret(4, 1 if ok else 0)

    def w_GetStdHandle(self):
        self.ret(4, 0x10 + self.arg(0) % 8)

    def w_GetFileType(self):
        self.ret(4, 1 if self.arg(0) in self.files else 2)

    def w_CreateFileA(self):
        name = self.cstr(self.arg(0))
        access = self.arg(1)
        p = self.cwd / name.replace('\\', '/') if not os.path.isabs(name) else pathlib.Path(name)
        d = None
        if not (access & 0x40000000):  # GENERIC_WRITE: never (the install is read-only)
            try:
                d = p.read_bytes()
            except OSError:
                d = None
        if d is None:
            self.log('  [file] not opened: %s' % name)
            self.ret(28, 0xFFFFFFFF)
            return
        h = self.next_handle
        self.next_handle += 4
        self.files[h] = [d, 0]
        self.opened.append(name)
        self.ret(28, h)

    def w_ReadFile(self):
        h, buf, n, got = self.arg(0), self.arg(1), self.arg(2), self.arg(3)
        f = self.files.get(h)
        if f is None:
            self.ret(20, 0)
            return
        chunk = f[0][f[1]:f[1] + n]
        f[1] += len(chunk)
        if chunk:
            self.poke(buf, chunk)
        if got:
            self.w32(got, len(chunk))
        self.ret(20, 1)

    def w_WriteFile(self):  # nothing is written anywhere; report success
        if self.arg(3):
            self.w32(self.arg(3), self.arg(2))
        self.ret(20, 1)

    def w_SetFilePointer(self):
        h, lo, method = self.arg(0), self.arg(1), self.arg(3)
        f = self.files.get(h)
        if f is None:
            self.ret(16, 0xFFFFFFFF)
            return
        lo = lo - (1 << 32) if lo & 0x80000000 else lo
        f[1] = max(0, (0, f[1], len(f[0]))[method] + lo)
        self.ret(16, f[1])

    def w_GetFileSize(self):
        f = self.files.get(self.arg(0))
        self.ret(8, len(f[0]) if f else 0xFFFFFFFF)

    def w_CloseHandle(self):
        self.files.pop(self.arg(0), None)
        self.ret(4, 1)

    def w_FlushFileBuffers(self):
        self.ret(4, 1)

    def w_SetHandleCount(self):
        self.ret(4, self.arg(0))

    def w_GetProcAddress(self):
        self.ret(8, 0)

    def w_GetModuleHandleA(self):
        self.ret(4, 0x400000)

    def w_GetSystemMetrics(self):
        self.ret(4, {0: 800, 1: 600}.get(self.arg(0), 0))

    def w_GetClientRect(self):
        p = self.arg(1)
        self.poke(p, struct.pack('<4i', 0, 0, 800, 600))
        self.ret(8, 1)

    region = (0, 0, 0, 0)

    def w_GetRegionData(self):  # the clip region of the window: one rectangle (x, y, w, h), as the draw expects
        buf = self.arg(2)
        if buf:
            x, y, w, h = self.region
            hdr = (32, 1, 1, 16, x, y, x + w, y + h, x, y, x + w, y + h)
            self.poke(buf, struct.pack('<12I', *hdr))
        self.ret(12, 48)

    def w_FindFirstFileA(self):
        self.ret(8, 0xFFFFFFFF)

    def w_FindClose(self):
        self.ret(4, 1)

    # ----- DirectDraw stand-ins -----------------------------------------------------------------------------------
    def w_DirectDrawCreate(self):
        out = self.arg(1)
        if not self.dd_obj:
            self.dd_obj = self.new_object('dd')
        self.w32(out, self.dd_obj)
        self.ret(12, 0)

    def _build_vtables(self):
        self.vtables = {}
        for k, kind in enumerate(KINDS):
            slots = IFACES[kind][1]
            vt = self.alloc(4 * len(slots))
            for i in range(len(slots)):
                self.w32(vt + 4 * i, COM_BASE + k * 0x400 + i * 8)
            self.vtables[kind] = vt

    def new_object(self, kind):
        a = self.alloc(16)
        self.w32(a, self.vtables[kind])
        return a

    def new_surface(self, w, h, bpp=8, primary=False):
        a = self.new_object('surf')
        pitch = (w * bpp // 8 + 3) & ~3
        buf = self.alloc(pitch * h)
        s = Surface(a, w, h, bpp, buf, pitch, primary)
        self.surfaces[a] = s
        return s

    def _com_hook(self, uc, addr, size, user):
        off = addr - COM_BASE
        kind, slot = KINDS[off // 0x400], (off % 0x400) // 8
        name, nargs = IFACES[kind][1][slot]
        this = self.arg(0)
        a = [self.arg(1 + i) for i in range(nargs)]
        key = '%s.%s' % (IFACES[kind][0], name)
        self.dd_calls[key] = self.dd_calls.get(key, 0) + 1
        if self.log_dd:
            self.log('  [dd] %s(%x%s)' % (key, this, ''.join(', %x' % x for x in a)))
        fn = getattr(self, 'dd_%s_%s' % (kind, name), None)
        try:
            if fn is not None:
                r = fn(this, *a)
            elif name in ('AddRef', 'Release', 'Compact', 'RestoreDisplayMode', 'SetCooperativeLevel', 'SetDisplayMode',
                          'Restore', 'WaitForVerticalBlank', 'SetClipper', 'SetHWnd', 'GetBltStatus', 'GetFlipStatus',
                          'Flip', 'FlipToGDISurface'):
                r = 1 if name in ('AddRef', 'Release') else 0
            elif name == 'IsLost':
                r = 0
            else:
                raise Stop('unimplemented DirectDraw call %s from %x' % (key, self.u32(self.reg(UC_X86_REG_ESP))))
        except Stop as e:
            self.error = str(e)
            self.mu.emu_stop()
            return
        self.ret(4 * (nargs + 1), r if r is not None else 0)  # stdcall: this + the arguments

    # IDirectDraw
    def dd_dd_CreateSurface(self, this, desc, out, outer):
        flags, h, w = struct.unpack('<III', self.peek(desc + 4, 12))
        caps = self.u32(desc + 0x68)
        if caps & 0x200:  # primary (with an optional back buffer)
            s = self.new_surface(self.screen[0], self.screen[1], 8, True)
            if flags & 0x20:  # DDSD_BACKBUFFERCOUNT
                b = self.new_surface(self.screen[0], self.screen[1], 8)
                s.attached = b.addr
        else:
            s = self.new_surface(w, h, 8)
        self.w32(out, s.addr)
        return 0

    screen = (800, 600)

    def set_screen(self, w, h):
        """Change the screen size after the Display exists (the loaded game is kept): the two globals the drawing code
        clamps to, and new memory for the primary / back surfaces (Display `+0x20` / `+0x24`)."""
        self.screen = (w, h)
        self.poke(SCREEN_W_ADDR, struct.pack('<H', w))
        self.poke(SCREEN_H_ADDR, struct.pack('<H', h))
        disp = self.u32(DISPLAY_PTR)
        for off in (0x20, 0x24):
            s = self.surfaces.get(self.u32(disp + off))
            if s is not None:
                s.w, s.h, s.pitch = w, h, (w + 3) & ~3
                s.buf = self.alloc(s.pitch * h)

    def dd_dd_CreatePalette(self, this, flags, entries, out, outer):
        p = self.new_object('pal')
        self.palettes[p] = bytearray(self.peek(entries, 1024)) if entries else bytearray(1024)
        self.w32(out, p)
        return 0

    def dd_dd_GetVerticalBlankStatus(self, this, out):
        self.w32(out, 1)
        return 0

    def dd_dd_CreateClipper(self, this, flags, out, outer):
        self.w32(out, self.new_object('clip'))
        return 0

    def dd_dd_GetDisplayMode(self, this, desc):
        self.poke(desc + 4, struct.pack('<III', 0x1007, self.screen[1], self.screen[0]))
        self.fill_format(desc)
        return 0

    def dd_dd_QueryInterface(self, this, iid, out):
        self.w32(out, this)
        return 0

    def dd_pal_SetEntries(self, this, flags, start, count, entries):
        self.palettes[this][4 * start:4 * (start + count)] = self.peek(entries, 4 * count)
        return 0

    def dd_pal_GetEntries(self, this, flags, start, count, entries):
        self.poke(entries, bytes(self.palettes[this][4 * start:4 * (start + count)]))
        return 0

    # IDirectDrawSurface
    def fill_format(self, desc):
        self.poke(desc + 0x48, struct.pack('<8I', 32, 0x60, 0, 8, 0, 0, 0, 0))  # palettised, 8 bits

    def dd_surf_Lock(self, this, rect, desc, flags, event):
        s = self.surfaces[this]
        if os.environ.get('RO_LOG_LOCK') and s.w >= 500:
            self.log('  [lock] %dx%d primary=%s from %x' % (s.w, s.h, s.primary, self.u32(self.reg(UC_X86_REG_ESP))))
        base = s.buf
        if rect:
            l, t, r, b = struct.unpack('<4i', self.peek(rect, 16))
            base += t * s.pitch + l
        self.poke(desc + 4, struct.pack('<III', 0x100F, s.h, s.w) + struct.pack('<i', s.pitch))
        self.w32(desc + 0x24, base)
        self.fill_format(desc)
        s.locked = True
        return 0

    def dd_surf_Unlock(self, this, ptr):
        self.surfaces[this].locked = False
        return 0

    def dd_surf_GetSurfaceDesc(self, this, desc):
        s = self.surfaces[this]
        self.poke(desc + 4, struct.pack('<III', 0x100F, s.h, s.w) + struct.pack('<i', s.pitch))
        self.w32(desc + 0x24, s.buf)
        self.fill_format(desc)
        return 0

    def dd_surf_GetPixelFormat(self, this, pf):
        self.poke(pf, struct.pack('<8I', 32, 0x60, 0, 8, 0, 0, 0, 0))
        return 0

    def dd_surf_SetColorKey(self, this, flags, key):
        lo, hi = struct.unpack('<II', self.peek(key, 8)) if key else (0, 0)
        self.surfaces[this].key = (lo, hi) if key else None
        return 0

    def dd_surf_SetPalette(self, this, pal):
        self.surfaces[this].palette = pal
        return 0

    def dd_surf_GetAttachedSurface(self, this, caps, out):
        s = self.surfaces[this]
        self.w32(out, s.attached)
        return 0 if s.attached else 0x887600A2

    def dd_surf_GetCaps(self, this, caps):
        self.w32(caps, 0x4040)
        return 0

    def dd_surf_QueryInterface(self, this, iid, out):
        self.w32(out, this)
        return 0

    def _rect(self, p, s):
        if not p:
            return 0, 0, s.w, s.h
        return struct.unpack('<4i', self.peek(p, 16))

    def blit(self, dst, dx, dy, src, sl, st, sr, sb, use_key):
        """Copy a rectangle (clipped to both surfaces) with an optional source colour key (8-bit indices)."""
        w, h = sr - sl, sb - st
        if sl < 0:
            dx, w, sl = dx - sl, w + sl, 0
        if st < 0:
            dy, h, st = dy - st, h + st, 0
        if dx < 0:
            sl, w, dx = sl - dx, w + dx, 0
        if dy < 0:
            st, h, dy = st - dy, h + dy, 0
        w = min(w, src.w - sl, dst.w - dx)
        h = min(h, src.h - st, dst.h - dy)
        if w <= 0 or h <= 0:
            return
        key = src.key if use_key else None
        for y in range(h):
            row = self.peek(src.buf + (st + y) * src.pitch + sl, w)
            if key is None:
                self.poke(dst.buf + (dy + y) * dst.pitch + dx, row)
            else:
                cur = bytearray(self.peek(dst.buf + (dy + y) * dst.pitch + dx, w))
                lo, hi = key
                for i, c in enumerate(row):
                    if not (lo <= c <= hi):
                        cur[i] = c
                self.poke(dst.buf + (dy + y) * dst.pitch + dx, bytes(cur))

    def dd_surf_Blt(self, this, drect, src, srect, flags, fx):
        d = self.surfaces[this]
        dl, dt, dr, db = self._rect(drect, d)
        if flags & 0x400:  # DDBLT_COLORFILL
            color = self.u32(fx + 0x50) & 0xFF
            if os.environ.get('RO_LOG_FILL'):
                self.log('  [fill] surface %dx%d rect %s colour %d' % (d.w, d.h, (dl, dt, dr, db), color))
            for y in range(max(dt, 0), min(db, d.h)):
                l, r = max(dl, 0), min(dr, d.w)
                if r > l:
                    self.poke(d.buf + y * d.pitch + l, bytes([color]) * (r - l))
            return 0
        if not src:
            raise Stop('Blt without source or colour fill, flags %x' % flags)
        s = self.surfaces[src]
        if src == self.book_watch:
            self.log('  [book] Blt from the book surface to %dx%d rect %s from %x' % (d.w, d.h, (dl, dt, dr, db), self.u32(self.reg(UC_X86_REG_ESP))))
        sl, st, sr, sb = self._rect(srect, s)
        if (sr - sl, sb - st) != (dr - dl, db - dt):
            raise Stop('stretching Blt (%dx%d -> %dx%d)' % (sr - sl, sb - st, dr - dl, db - dt))
        self.blit(d, dl, dt, s, sl, st, sr, sb, bool(flags & 0x8000) and s.key is not None)
        return 0

    def dd_surf_BltFast(self, this, x, y, src, srect, flags):
        d, s = self.surfaces[this], self.surfaces[src]
        if src and src == self.book_watch:
            self.log('  [book] BltFast from the book surface to %dx%d at (%d, %d) from %x' % (d.w, d.h, x, y, self.u32(self.reg(UC_X86_REG_ESP))))
        x = x - (1 << 32) if x & 0x80000000 else x
        y = y - (1 << 32) if y & 0x80000000 else y
        sl, st, sr, sb = self._rect(srect, s)
        if os.environ.get('RO_LOG_FILL'):
            self.log('  [bltfast] dest %dx%d at (%d, %d) from %dx%d rect %s key %s flags %x' % (d.w, d.h, x, y, s.w, s.h, (sl, st, sr, sb), s.key, flags))
        self.blit(d, x, y, s, sl, st, sr, sb, bool(flags & 1) and s.key is not None)
        return 0


def xtx_decrypt(d):
    """The .xtx text files: XOR with a fixed word, as the original's own reader does."""
    o = bytearray(d)
    for i in range(len(d) // 4):
        w = struct.unpack_from('<I', o, 4 * i)[0] ^ 0xFADEDEAF
        struct.pack_into('<I', o, 4 * i, w)
    for i in range(len(d) % 4):
        j = (len(d) // 4) * 4
        o[j] = (~o[j]) & 0xFF  # TODO(verify): mirrors tools/ghidra_scripts/Emu.java's decrypt (only the first tail byte)
    return bytes(o)


SCREEN_W_ADDR, SCREEN_H_ADDR = 0x7C0028, 0x7C002C
GAME_PTR = 0x7C0024  # global: the game object
DISPLAY_PTR = 0x7C0004  # global: the Display (DirectDraw wrapper) object
SCREEN_W, SCREEN_H = 0x7C0028, 0x7C002C  # globals: screen size, 16 bit each


def step(m, what, ok):
    now = time.time()
    m.log('%-44s %s%s  [%.1fs]' % (what, 'ok' if ok else 'FAILED', '' if ok else '  (%s)' % m.error, now - m.clock))
    m.clock = now
    return ok


def startup(m):
    """C initialisers, the game object, the Display on the DirectDraw fake, and the art loaders."""
    for lo, hi in ((0x79A434, 0x79A644), (0x79A000, 0x79A330)):
        for a in range(lo, hi, 4):
            f = m.u32(a)
            if f and not m.call(f, 0):
                return step(m, 'initialiser %x' % f, False)
    # the Display object (what App start-up builds at 0x72A27B): constructor 0x5CD960, then Display_create on the fake
    disp = m.alloc(0x440)
    m.w32(DISPLAY_PTR, disp)
    m.poke(SCREEN_W, struct.pack('<H', 800))
    m.poke(SCREEN_H, struct.pack('<H', 600))
    if not step(m, 'Display constructor 0x5CD960', m.call(0x5CD960, disp)):
        return None
    if not step(m, 'Display_create 0x5CDE70 (fake DirectDraw)', m.call(0x5CDE70, disp, 0x1234, 800, 600)
                and m.reg(UC_X86_REG_EAX) == 1):
        return None
    game = m.alloc(0x40000)
    m.w32(GAME_PTR, game)
    if not step(m, 'game constructor 0x650EE0', m.call(0x650EE0, game, 0)):
        return None
    for f, this in ((0x72AED0, game), (0x5C1D80, game), (0x727660, game + 0x7B8), (0x5C1E50, game)):
        step(m, 'start-up call %x' % f, m.call(f, this))
    m.log('art pointers: +7C8=%x +52C=%x +938=%x' % (m.u32(game + 0x7C8), m.u32(game + 0x52C), m.u32(game + 0x938)))
    # sprite tables: Sprites_load 0x5C2780(flag 0) reads the people / vehicle tables, the reload 0x5C1E80 the files
    step(m, 'Sprites_load 0x5C2780', m.call(0x5C2780, game, 0) and m.reg(UC_X86_REG_EAX) & 1)
    step(m, 'Map_loadSpriteFiles 0x5C1E80', m.call(0x5C1E80, game))
    m.log('art pointers: +7C8=%x +52C=%x +858=%x +938=%x +940=%x' % tuple(
        m.u32(game + o) for o in (0x7C8, 0x52C, 0x858, 0x938, 0x940)))
    return game


def load_heads(m):
    """The people / portrait tables (global 0x7C0018) as App start-up builds them: a 0x69C-byte object, then Heads_load."""
    if m.u32(0x7C0018):
        return True
    obj = m.alloc(0x69C)
    ok = m.call(0x53EC40, obj, m.u32(0x8FCC0C))
    m.w32(0x7C0018, obj)
    f = m.alloc_str('graphics\\Interface\\640\\Heads.dat')
    d = m.alloc_str('graphics\\Interface\\640\\')
    return step(m, 'Heads_load 0x53FD80', ok and m.call(0x53FD80, obj, f, d, 0x40, 0x40) and m.reg(UC_X86_REG_EAX) & 1)


def load_save(m, game, data):
    """Game_load_saved 0x657D90 with its chunk reads served from an unpacked save (count, then id / size / bytes)."""
    chunks, pos = {}, {}
    count, p = struct.unpack_from('<I', data, 0)[0], 4
    for _ in range(count):
        cid, size = data[p], struct.unpack_from('<I', data, p + 5)[0]
        chunks[cid] = data[p + 9:p + 9 + size]
        pos[cid] = 0
        p += 9 + size
    cur = [-1]

    def open_chunk(mm):
        mm.ret(8, 1)

    def select(mm):
        cid = mm.arg(0) & 0xFF
        if cid in chunks:
            cur[0] = cid
        mm.ret(4, 1 if cid in chunks else 0)

    def read(mm):
        dst, size = mm.arg(0), mm.arg(1)
        c = chunks.get(cur[0])
        at = pos.get(cur[0], 0)
        if c is None or at + size > len(c):
            raise Stop('chunk read past the end (chunk %d)' % cur[0])
        mm.poke(dst, c[at:at + size])
        pos[cur[0]] = at + size
        mm.ret(8, 1)

    m.hook(0x5F0F80, open_chunk)
    m.hook(0x5F1020, select)
    m.hook(0x5F11C0, read)
    name = m.alloc_str('save.bin')
    return step(m, 'Game_load_saved 0x657D90 (%d chunks)' % count, m.call(0x657D90, game, name))


class Scene:
    """The street-draw and city-plan drawing set-up on a loaded machine; one object serves a whole script."""

    def __init__(self, m, game, out):
        self.m, self.game, self.out = m, game, out
        self.done = False
        self.in_street = False
        self.calls = []
        self.sprite_base = m.u32(game + 0x938)  # the object sprite records (0x18 bytes each)
        self.buffers_for = None
        self.ticks = 0
        self.orgs, self.books = {}, {}
        self.no_periodic = False
        self.pal_logged = False
        m.hook(0x5CEA50, self._finished)
        m.watch(0x5C7430, self._tile_entry)
        m.watch(0x401500, lambda mm: self._log_call('s', mm))
        m.watch(0x5CBB00, lambda mm: self._log_call('a', mm))

    def _finished(self, mm):
        # 0x5CEA50 is the Display's back-surface getter (`mov eax, [ecx + 0x24]; ret`); the street draw calls it when the
        # picture is complete (the hand-over to the screen): stop there. Other callers (the plan) get its result.
        if self.in_street:
            self.done = True
            mm.mu.emu_stop()
        else:
            mm.ret(0, mm.u32(mm.reg(UC_X86_REG_ECX) + 0x24))

    def _tile_entry(self, mm):  # as the emulator oracle: the tile routine's uninitialised local is fixed to -1
        mm.w32(mm.reg(UC_X86_REG_ESP) - 8, 0xFFFFFFFF)

    def _log_call(self, kind, mm):
        a = struct.unpack('<6i', mm.peek(mm.reg(UC_X86_REG_ESP) + 4, 24))
        rec = a[3] if kind == 's' else a[1]  # the sprite record: Sprite_draw_under arg 4, Sprite_draw_at_anchor arg 2
        w, h = struct.unpack('<2h', mm.peek(rec, 4))
        self.calls.append((kind,) + a + (w, h, (rec - self.sprite_base) // 0x18 if rec >= self.sprite_base else -1))

    def screen(self, w, h):
        if (w, h) != self.m.screen:
            self.m.set_screen(w, h)

    def advance(self, n):
        """Game_tick 0x663EF0 until n ticks have run in all (about 2.4 s per tick in this emulator)."""
        m = self.m
        t0, left = time.time(), n - self.ticks
        while self.ticks < n:
            if not m.call(0x663EF0, self.game):
                raise Stop('Game_tick failed after %d ticks: %s' % (self.ticks, m.error))
            self.ticks += 1
        step(m, 'ticks: %d more (%d in all)' % (left, n), True)
        m.log('  seed %x, tick byte +0x504 = %d, %.0f s' % (m.u32(0x9008E4), m.u32(self.game + 0x504) & 0xFF, time.time() - t0))

    def civilians(self):
        """The heap's Civilian objects (type byte `+0xA` = 0x10, a code vtable at +0, a plausible map position at +4:
        x = low word, y = high word, sub-tile 0x30 / 0x30 at +8), in address order. The person popup's scroll
        0x4A9380 reads exactly that position; the most-wanted slots hold hood objects (their +4 is a code address)."""
        m = self.m
        if getattr(self, '_civs', None) is not None:
            return self._civs
        lo, hi = BIG_HEAP, m.heap_next
        raw = m.peek(lo, (hi - lo) // 4 * 4)
        out = []
        for i in range(0, len(raw) - 0x100, 4):
            vt = struct.unpack_from('<I', raw, i)[0]
            if not (0x770000 <= vt <= 0x790000) or raw[i + 0xA] != 0x10:
                continue
            d = struct.unpack_from('<I', raw, i + 4)[0]
            x, y = d & 0xFFFF, (d >> 16) & 0xFFFF
            sub = struct.unpack_from('<H', raw, i + 8)[0]
            if x <= 400 and y <= 400 and (sub >> 8) == 0x30 and (sub & 0xFF) == 0x30:
                out.append(lo + i)
        self._civs = out
        m.log('  civilians (type 0x10 with a map position at +4): %d objects' % len(out))
        return out

    def draw_buffers(self):
        """The street drawing's buffers: the frame copy +0x520 and the coverage / owner cells (+0x524 / +0x528, sized
        for the screen); the region list +0x510 when the game has none. Kept per screen size."""
        m, game = self.m, self.game
        SW, SH = m.screen
        if self.buffers_for != (SW, SH):
            cells = ((SW + 0x40) // 32 + 4) * ((SH + 0x40) // 16 + 4) * 4
            self.surf = m.alloc(SW * SH + 0x10000)
            m.w32(game + 0x520, self.surf)
            m.w32(game + 0x524, m.alloc(cells))
            m.w32(game + 0x528, m.alloc(cells))
            if not m.u32(game + 0x510):
                m.w32(game + 0x510, m.alloc(0x40000))
            self.buffers_for = (SW, SH)
        return self.surf

    def street_state(self, wx, wy, w, h, cut, wrap):
        """The game's drawing state that `StreetDraw_region` needs and that the street window's own draw sets before
        each frame: the cut rectangle's percentages (+0x2538 / +0x253C: 35 / 35 at 640 pixels wide, else 45 / 10),
        the two view flags (+0x2534 the Remove Buildings key, +0x984 the cut-away), the eight region slots +0x2EE8 that
        the draw fills in, and the DirectDraw clip rectangle (`Machine.region`). Measured: the person popup's own draw
        paints nothing into the frame copy until these hold the street's values - its client is a StreetDraw_region
        call like the street window's."""
        m, game = self.m, self.game
        SW, SH = m.screen
        m.w32(game + 0x2538, 35 if SW == 640 else 45)
        m.w32(game + 0x253C, 35 if SW == 640 else 10)
        m.region = (wx, wy, w, h)
        m.w32(game + 0x2534, cut)
        m.w32(game + 0x984, wrap)
        for k in range(8):
            m.w32(game + 0x2EE8 + 4 * k, 0)

    def street(self, name, v, win=(0, 0)):
        """StreetDraw_region 0x5C5400 for a view "sx sy w h flip +0x2534 +0x984 main"; writes OUT.<name>.surf / .calls.
        `win` is the window's place on the screen (arguments 3 / 4); the picture lands window-relative at (0, 0) of the
        surface either way (the original's 792 x 551 client sits at (4, 45); the port's snapshot is the whole frame)."""
        m, game = self.m, self.game
        SW, SH = m.screen
        WX, WY = win
        self.draw_buffers()
        w, h = v[2], v[3]
        self.street_state(WX, WY, w, h, v[5], v[6])
        m.poke(self.surf, bytes(SW * SH))
        self.calls.clear()
        self.done = False
        self.in_street = True
        if self.no_periodic:  # game +0x16F0 set: the tile draw skips Civilian_tick_periodic 0x5D8160 (see docs/decisions/render-oracle.md)
            m.w32(game + 0x16F0, 1)
        ok = m.call(0x5C5400, game, v[0], v[1], WX, WY, w, h, 0x1234, v[7], v[4])
        self.in_street = False
        if self.no_periodic:
            m.w32(game + 0x16F0, 0)
        step(m, 'street %s: StreetDraw_region %s' % (name, ' '.join(map(str, v))), ok or self.done)
        px = m.peek(self.surf, SW * SH)
        m.log('  %s: %d sprite calls, %d / %d surface bytes non-zero' % (name, len(self.calls), sum(1 for b in px if b), SW * SH))
        if m.trail:
            m.log('  last instructions:' + ''.join(' %x' % x for x in m.trail))
        if self.out:
            pathlib.Path('%s.%s.surf' % (self.out, name)).write_bytes(px)
            with open('%s.%s.calls' % (self.out, name), 'w') as f:
                for c in self.calls:
                    f.write(' '.join(map(str, c)) + '\n')

    def frames_init(self):
        """The window-frame manager (global 0x80C818, `WindowFrames_init` 0x62C6D0 -- the app start-up routine at
        0x72D63C): without it a window's client rect (`Window_client_rect` 0x736B90) comes out 0 and every game window
        draws nothing. The organiser's own page draw never needs it (it paints the book picture), the popups do."""
        m = self.m
        if m.u32(0x80C818):
            return True
        ok = m.call(0x62C6D0, 0)
        step(m, 'window-frames init 0x62C6D0 (global 0x80C818)', ok and m.u32(0x80C818) != 0)
        return ok and m.u32(0x80C818) != 0

    def popup(self, name, rect, person):
        """The person popup (window type 6): `Window_open` 0x62CC00 type 6 with the client rect, then the four setters
        `Popups_add_person` 0x752820 calls after the ctor (window `+0x24` / `+0x30` / `+0x28` = 1 through 0x62E5A0 /
        0x62EA60 / 0x62E5C0 by window index, `Window_set_strip` 0x62EA80 index 4), `PersonPopup_set_person`
        0x4A91C0(popup object, person), and the window's own draw (vtable slot 5, 0x4A8D10) on a cleared back buffer,
        which goes to OUT.<name>.surf. `rect` = the client (x, y, w, h) the way the ctor takes it; `person` = an object
        address (`mwK` takes the K-th most-wanted slot, game `+0x1E4 + 4K`)."""
        m, game = self.m, self.game
        if isinstance(person, str) and person.startswith('mw'):
            person = m.u32(game + 0x1E4 + 4 * int(person[2:]))
        elif isinstance(person, str) and person.startswith('civ'):
            # `civK`: the K-th Civilian object (type 0x10, vtable 0x7803C0) in address order - the object class the
            # popup's scroll 0x4A9380 expects (its position is the dword at +4, sub-tile at +8). The most-wanted
            # slots hold the *hood* objects, whose +4 is a code address, so their popup would scroll to nowhere.
            person = self.civilians()[int(person[3:] or 0)]
        self.draw_buffers()
        self.frames_init()
        back = m.surfaces[m.u32(m.u32(DISPLAY_PTR) + 0x24)]
        x, y, w, h = rect
        ok = m.call(0x62CC00, 0, x, y, w, h, 0xFFFFFFFF, edx=6)
        idx = m.reg(UC_X86_REG_EAX)
        win = m.u32(0x80C828 + idx * 8) if idx < 0x32 else 0
        step(m, 'popup %s: Window_open 0x62CC00 type 6 at %d,%d %dx%d, window index %d (%x)' % (name, x, y, w, h, idx, win), ok and win != 0)
        if not (ok and win):
            raise Stop('Window_open type 6 failed: %s' % m.error)
        ok = m.call(0x62E5A0, idx, 1) and m.call(0x62EA60, idx, 1) and m.call(0x62E5C0, idx, 1) and m.call(0x62EA80, idx, 4)
        step(m, '  popup: the setters +-0x24 / +0x30 / +0x28 = 1 and Window_set_strip 4', ok)
        ok = ok and m.call(0x4A91C0, win, person)
        step(m, '  popup: PersonPopup_set_person 0x4A91C0(%x)' % person, ok)
        if os.environ.get('RO_POPUP_UPDATE'):  # the popup's own update 0x4A8D20 before the draw: it should set the
            # strip's zone / button state fields (+0x94 / +0x40) the draw's `disabled` faces read, but it stops at a
            # null call from 0x4A8D9B in this scene (an object the harness does not build) - kept as the probe
            # (docs/status/render-oracle.md, round twenty-four).
            step(m, '  popup: update 0x4A8D20', m.call(0x4A8D20, win))
        self.street_state(x + 4, y + 21 + 24, w, max(h - 24, 0), 1, 1)  # its client is a StreetDraw_region call
        m.poke(back.buf, bytes(back.pitch * back.h))
        ok = ok and m.call(m.u32(m.u32(win) + 0x14), win)
        step(m, '  popup: slot 5 draw (%x)' % m.u32(m.u32(win) + 0x14), ok)
        px = m.peek(back.buf, back.pitch * back.h)
        m.log('  %s: %d / %d back-buffer bytes non-zero' % (name, sum(1 for b in px if b), len(px)))
        if self.out and ok:
            pathlib.Path('%s.%s.surf' % (self.out, name)).write_bytes(px)

    def heads_at_screen(self):
        """The original's shared heads object 0x7AFA00 - `Portrait_draw` 0x53E610's source - exists only after the
        organiser loaded its sprites (`Organiser_load_sprites` 0x5FDF90, called by `Organiser_open` 0x5FD740), and its
        size is the screen *width at that moment*: 64 at 640, else 80 (`(-(w == 640) & -16) + 0x50`). The suites'
        snapshot is a whole-memory dump, so the object it carries is whatever the process that wrote the snapshot had
        loaded - the suites' one came from a 640 organiser run, i.e. the 64-pixel set, which was the whole of the
        portrait square's difference at 800 / 1024. This runs the organiser's own loader once per screen size when the
        object is missing, so every building frame gets the faces its own resolution uses."""
        m = self.m
        if m.u32(0x7AFA00):
            return True
        w, h = m.screen
        if self.orgs.get((w, h)) is None:
            before = set(m.surfaces)
            org = m.alloc(0x8000)
            ok = m.call(0x5FC220, org, 0, 0, w, h) and m.call(0x5FD740, org)
            step(m, 'heads: organiser window 0x5FC220 + Organiser_open 0x5FD740 at %dx%d' % (w, h), ok)
            if not ok:
                return False
            self.orgs[(w, h)] = org
            made = [m.surfaces[a] for a in m.surfaces if a not in before]
            books = [sf for sf in made if (sf.w, sf.h) == (w, h) and not sf.primary]
            if books:
                self.books[(w, h)] = books[0]
        h0, h1 = m.u32(0x7AFA00), m.u32(0x7AFA04)
        # the object's own fields: +8 is what `Portrait_draw` 0x53E610 tests before it blits
        m.log('  heads: 0x7AFA00 %x (fields %s) 0x7AFA04 %x (fields %s) - the %d-pixel set at %dx%d' % (
            h0, list(m.peek(h0, 12)) if h0 else [], h1, list(m.peek(h1, 12)) if h1 else [], 64 if w == 640 else 80, w, h))
        return True

    def building(self, name, tx, ty):
        """The building window (window type 10) for tile (tx, ty), opened the way the game opens it:
        `Popups_add_location` 0x752BD0(popups manager = game + 0x14E0, a label record whose bytes +4 / +5 are the
        tile). The window ctor is 0x6B0380 (the base window ctor with the frame rect, vtable 0x7811A8), its refresh
        0x6B10A0 sets the strip and the texts. Then every new window of the list is drawn through its slot 5 into a
        cleared back buffer, which goes to OUT.<name>.surf."""
        m, game = self.m, self.game
        self.frames_init()
        self.street_state(0, 0, 800, 600, 1, 1)
        back = m.surfaces[m.u32(m.u32(DISPLAY_PTR) + 0x24)]
        rec = m.alloc(16)  # zeroed by the bump allocator; only the tile bytes are set
        m.poke(rec + 4, bytes([tx & 0xFF, ty & 0xFF]))
        before = set(m.surfaces)
        wins_before = self.windows()
        manager = m.u32(game + 0x14E0)
        ok = m.call(0x752BD0, manager, rec)
        wins = self.windows()
        new = [w for w in wins if w not in wins_before]
        step(m, 'building %s: Popups_add_location 0x752BD0(#%x, tile %d,%d) -> %d new window(s)' % (name, ok, tx, ty, len(new)),
             ok and bool(new))
        if not new:
            raise Stop('no building window was created for tile %d,%d' % (tx, ty))
        m.poke(back.buf, bytes(back.pitch * back.h))
        # the window fields `BuildingWindow_draw` 0x6B09B0 branches on (counts and field offsets only)
        w0 = new[0]
        m.log('  %s: +0x40 strip %d, +0x50 mode %d, +0x114 %d, +0x170 person %d, +0x1A8 stars %d, +0x1C0 %d, '
              '+0x148 ctrl %x, +0x1AC owner %x, buttons +0x120..+0x123 = %s, heads 0x7AFA00 %x 0x7AFA04 %x' % (
                  name, m.u32(w0 + 0x40), m.u32(w0 + 0x50), m.u32(w0 + 0x114), m.u32(w0 + 0x170), m.u32(w0 + 0x1A8),
                  m.u32(w0 + 0x1C0), m.u32(w0 + 0x148), m.u32(w0 + 0x1AC), list(m.peek(w0 + 0x120, 4)),
                  m.u32(0x7AFA00), m.u32(0x7AFA04)))
        # the window's own tile object (+0x14C) and the pair at +0x56 / +0x58 that 0x6B10A0's office test compares with
        # the *virtual* tile's coordinates (the clicked tile's anchor for a linked part, `virtual_tile`)
        tile = m.u32(w0 + 0x14C)
        por = m.u32(w0 + 0x114)
        m.log('  %s: portrait object +0x114 %x fields %s, +8 %x, +0x14 %x' % (
            name, por, list(m.peek(por, 12)) if por else [],
            m.u32(por + 8) if por else 0, m.u32(por + 0x14) if por else 0))
        m.log('  %s: tile +0x14C %x at (%s), +0x56/+0x58 = (%d, %d)' % (
            name, tile, tuple(m.peek(tile + 4, 2)) if tile else (),
            struct.unpack('<h', m.peek(tile + 0x56, 2))[0] if tile else -1,
            struct.unpack('<h', m.peek(tile + 0x58, 2))[0] if tile else -1))
        for win in new:
            ok = ok and m.call(m.u32(m.u32(win) + 0x14), win)
            step(m, '  building window %x: slot 5 draw (%x)' % (win, m.u32(m.u32(win) + 0x14)), ok)
        px = m.peek(back.buf, back.pitch * back.h)
        m.log('  %s: %d / %d back-buffer bytes non-zero, frame rect %d,%d %dx%d' % (
            name, sum(1 for b in px if b), len(px), m.u32(new[0] + 0x60), m.u32(new[0] + 0x64), m.u32(new[0] + 0x58), m.u32(new[0] + 0x5c)))
        if self.out and ok:
            pathlib.Path('%s.%s.surf' % (self.out, name)).write_bytes(px)

    def plan(self, name, x, y, w, h, sx, sy, overlay=0, legend=False):
        """CityPlanView_draw 0x4EE5B0: the window is built with its own constructor 0x4EAD90 (x, y, w, h; no overlay), its
        scroll `+0x118` / `+0x11C` set (plan pixels) and drawn into the Display's back buffer, which goes to OUT.<name>.surf.
        `overlay` = the overlay flag word the window's `+0x1C8` carries (the toolbar's overlay buttons / `plan.rs`
        `Overlays`): 0x10 land value, 0x20 controlled businesses, 0x40 recent events, 0x80 security, 0x100 building
        types, 0x200 hostility, 0x400 crime, 0x800 territory, 8 lieutenant area. `legend`: the window last opened by
        `window` becomes the view's legend (`+0x150` Controlled Businesses, `+0x154` Building Types: 0x4EE5B0 reads the
        type filter 0x5445F0 and the mode 0x544620 through them), as the overlay toggle 0x4EBF00 links its own."""
        m = self.m
        back = m.surfaces[m.u32(m.u32(DISPLAY_PTR) + 0x24)]
        m.poke(back.buf, bytes(back.pitch * back.h))
        win = m.alloc(0x400)
        ok = m.call(0x4EAD90, win, x, y, w, h)
        if ok:
            m.w32(win + 0x118, sx)
            m.w32(win + 0x11C, sy)
            m.w32(win + 0x1C8, overlay)
            if legend and getattr(self, 'last_window', None):
                m.w32(win + 0x150, self.last_window)
                m.w32(win + 0x154, self.last_window)
                m.log('  legend window %x linked at view +0x150 / +0x154' % self.last_window)
            ok = m.call(0x4EE5B0, win)
        step(m, 'plan %s: CityPlanView_draw %d %d %d %d %d %d' % (name, x, y, w, h, sx, sy), ok)
        px = m.peek(back.buf, back.pitch * back.h)
        m.log('  %s: %d / %d back-buffer bytes non-zero' % (name, sum(1 for b in px if b), len(px)))
        if self.out and ok:
            pathlib.Path('%s.%s.surf' % (self.out, name)).write_bytes(px)


    def rooftop(self, name, x, y, w, h, sx, sy, overlay=0):
        """RooftopView_draw 0x756FE0: the window is built with its own constructor 0x7534F0 (x, y, w, h), its scroll
        `+0x118` / `+0x11C` set (Rooftop pixels, 20 a tile) and drawn into the Display's back buffer, which goes to
        OUT.<name>.surf. Like `plan`, no window-manager registration and no slot 2 (opened) call."""
        m = self.m
        back = m.surfaces[m.u32(m.u32(DISPLAY_PTR) + 0x24)]
        m.poke(back.buf, bytes(back.pitch * back.h))
        win = m.alloc(0x400)
        ok = m.call(0x7534F0, win, x, y, w, h)
        trace = []
        if os.environ.get('RO_ROOF_SPRITES'):  # the sprite calls (0x6A0820): sheet object, x, y, frame
            def log_sprite(mm):
                esp = mm.reg(UC_X86_REG_ESP)
                trace.append((mm.reg(UC_X86_REG_ECX),) + struct.unpack('<3i', mm.peek(esp + 4, 12)))
            m.watch(0x6A0820, log_sprite)
        if ok:
            m.w32(win + 0x118, sx)
            m.w32(win + 0x11C, sy)
            m.w32(win + 0x200, overlay)
            ok = m.call(0x756FE0, win)
        if trace:
            with open('%s.%s.sprites' % (self.out, name), 'w') as f:
                for t in trace:
                    f.write('%x %d %d %d\n' % t)
        step(m, 'rooftop %s: RooftopView_draw %d %d %d %d %d %d' % (name, x, y, w, h, sx, sy), ok)
        px = m.peek(back.buf, back.pitch * back.h)
        m.log('  %s: %d / %d back-buffer bytes non-zero' % (name, sum(1 for b in px if b), len(px)))
        if self.out and ok:
            pathlib.Path('%s.%s.surf' % (self.out, name)).write_bytes(px)

    def windows(self):
        """The window objects in the window manager's list order (list head 0x80CA1C, nodes: next at +4, table index at +8,
        table 0x80C828: object pointer, flag byte at +4), as `UI_frame` 0x62D850 walks them."""
        m = self.m
        head = m.u32(0x80CA1C)
        out, cur = [], m.u32(head + 4)
        while cur != head and len(out) < 64:
            idx = m.u32(cur + 8)
            if m.peek(0x80C82C + idx * 8, 1)[0]:
                out.append(m.u32(0x80C828 + idx * 8))
            cur = m.u32(cur + 4)
        return out

    def log_display_palette(self, name, force=False):
        """What the original has put in the display's palette by now (counts only): the palette object set on the primary /
        back surface, compared with the install's `Graphics/game.pal` and the three book pictures' palettes, in the
        DirectDraw byte order (r, g, b) and in the BMP file's (b, g, r). This is the palette the screen really shows, so it
        is the one a frame's colour indices must be read through (the 640 book's differs from game.pal at 247 of 256
        entries, by up to 3)."""
        if self.pal_logged and not force:
            return
        self.pal_logged = True
        m = self.m
        disp = m.u32(DISPLAY_PTR)
        known = m.known_palettes()
        for off, what in ((0x24, 'back'), (0x20, 'primary')):
            surf = m.surfaces.get(m.u32(disp + off))
            pal = surf.palette if surf is not None else 0
            if not pal or pal not in m.palettes:
                m.log('  %s: the %s surface carries no palette object' % (name, what))
                continue
            ent = bytes(m.palettes[pal])[:1024]
            rgb = [bytes((ent[4 * i + 0], ent[4 * i + 1], ent[4 * i + 2])) for i in range(256)]
            best = []
            for nm, kp in known.items():
                for order in ('r,g,b', 'b,g,r'):
                    k = [bytes(e if order == 'r,g,b' else (e[2], e[1], e[0])) for e in kp]
                    diff = sum(1 for i in range(min(256, len(k))) if k[i] != rgb[i])
                    delta = max((max(abs(a - b) for a, b in zip(rgb[i], k[i])) for i in range(min(256, len(k)))), default=0)
                    best.append((diff, delta, nm, order))
            best.sort()
            g = known.get('game.pal')
            gd = sum(1 for i in range(256) if bytes(g[i]) != rgb[i]) if g else -1
            d, delta, nm, order = best[0]
            m.log('  %s: %s-surface palette = %s read as %s (%d entries differ, max delta %d); vs game.pal as r,g,b: %d entries'
                  % (name, what, nm, order, d, delta, gd))

    def organiser_ui(self, name, left, right, scroll=None):
        """The organiser the way the game opens it: `Window_open` 0x62CC00 (type 0xD), so the windows `Organiser_set_pages`
        opens (the map windows of the map pages) are registered in the window manager too; then every window of the list is
        drawn through its slot 5 in list order, as `UI_frame` does (windows whose `+0x34` is set are skipped).
        TODO(verify): the book picture is still copied first (see `organiser`)."""
        m = self.m
        w, h = m.screen
        self.frames_init()
        back = m.surfaces[m.u32(m.u32(DISPLAY_PTR) + 0x24)]
        if (w, h) not in self.orgs:
            before = set(m.surfaces)
            ok = m.call(0x62CC00, 0, 0, 0, w, h, 0xFFFFFFFF, edx=0xD)
            idx = m.reg(UC_X86_REG_EAX)
            step(m, 'organiser (Window_open 0x62CC00 type 0xD) at %dx%d, window index %d' % (w, h, idx), ok and idx < 0x32)
            if not ok:
                raise Stop('Window_open failed: %s' % m.error)
            made = [m.surfaces[a] for a in m.surfaces if a not in before]
            books = [sf for sf in made if (sf.w, sf.h) == (w, h) and not sf.primary]
            if not books:
                raise Stop('the book picture surface was not created')
            self.orgs[(w, h)] = m.u32(0x80C828 + idx * 8)
            self.books[(w, h)] = books[0]
        org = self.orgs[(w, h)]
        m.poke(back.buf, bytes(back.pitch * back.h))
        ok = m.call(0x414BA0, org, left, right)
        step(m, 'organiser %s: Organiser_set_pages %d %d' % (name, left, right), ok)
        m.blit(back, 0, 0, self.books[(w, h)], 0, 0, w, h, False)
        wins = self.windows()
        if scroll:  # the scroll of the City Plan windows (vtable 0x77F120) in the list: `+0x118` / `+0x11C`, plan pixels
            for win in wins:
                if m.u32(win) == 0x77F120:
                    m.w32(win + 0x118, scroll[0])
                    m.w32(win + 0x11C, scroll[1])
        m.log('  windows in the list: %s' % ' '.join('%x' % x for x in wins))
        for win in wins:
            if m.u32(win + 0x34):
                continue
            ok = ok and m.call(m.u32(m.u32(win) + 0x14), win)
            step(m, '  window %x: slot 5 draw' % win, ok)
        # The City Plan windows (vtable 0x77F120) draw the plan itself in `CityPlanView_draw` 0x4EE5B0, which their
        # slot 5 does not call (measured: the map window's slot-5 draw leaves the page blank): the plan is drawn here
        # the way the game's own frame does, after the organiser's page, over the page's map area.
        for win in wins:
            if m.u32(win) != 0x77F120 or m.u32(win + 0x34):
                continue
            ok = ok and m.call(0x4EE5B0, win)
            step(m, '  window %x: CityPlanView_draw 0x4EE5B0' % win, ok)
        px = m.peek(back.buf, back.pitch * back.h)
        m.log('  %s: %d / %d back-buffer bytes non-zero' % (name, sum(1 for b in px if b), len(px)))
        self.log_display_palette(name)
        if self.out and ok:
            pathlib.Path('%s.%s.surf' % (self.out, name)).write_bytes(px)

    def window(self, name, kind, x, y, w, h, pokes=(), gang=None):
        """A game window of type `kind` opened with `Window_open` 0x62CC00 at (x, y) w x h (the map legend: type 0xC
        Building Types / 0x17 Controlled Businesses at (400, 0x46) 0x80 x 0x80, as the plan's overlay toggle 0x4EBF00
        opens it), then every window of the list drawn through its slot 5 in list order (its children too), over a
        cleared back buffer. `pokes`: (window index in the list, offset, dword) written before the draw (e.g. a list's
        expanded flag). Writes OUT.<name>.surf."""
        m = self.m
        self.frames_init()
        back = m.surfaces[m.u32(m.u32(DISPLAY_PTR) + 0x24)]
        m.poke(back.buf, bytes(back.pitch * back.h))
        ok = m.call(0x62CC00, 0, x, y, w, h, 0xFFFFFFFF, edx=kind)
        idx = m.reg(UC_X86_REG_EAX)
        step(m, 'window %s (Window_open type %#x) at %d,%d %dx%d, index %d' % (name, kind, x, y, w, h, idx), ok and idx < 0x32)
        self.last_window = m.u32(0x80C828 + idx * 8) if ok else None
        if gang is not None:  # the legend's `LegendWindow_set_gang` 0x543580 (0xFF: every type), as 0x4EBF00 calls it
            win = m.u32(0x80C828 + idx * 8)
            ok = ok and m.call(0x543580, win, gang)
            step(m, '  LegendWindow_set_gang 0x543580(%#x)' % gang, ok)
        wins = self.windows()
        m.log('  windows in the list: %s' % ' '.join('%x (vt %x)' % (v, m.u32(v)) for v in wins))
        for i, off, val in pokes:
            if i < len(wins):
                m.w32(wins[i] + off, val)
        for win in wins:
            if m.u32(win + 0x34):
                continue
            ok = ok and m.call(m.u32(m.u32(win) + 0x14), win)
            step(m, '  window %x: slot 5 draw' % win, ok)
        px = m.peek(back.buf, back.pitch * back.h)
        m.log('  %s: %d / %d back-buffer bytes non-zero' % (name, sum(1 for b in px if b), len(px)))
        if self.out and ok:
            pathlib.Path('%s.%s.surf' % (self.out, name)).write_bytes(px)

    def organiser(self, name, left, right, nobook=False):
        """The Gang Organiser (window type 0xD) on page pair (left, right): the window is built with its own constructor
        0x5FC220 and opened with `Organiser_open` 0x5FD740 once per screen size, the pages are set with
        `Organiser_set_pages` 0x414BA0 and the window's drawing hook `Organiser_draw` 0x46FAD0 paints them into the Display's
        back buffer. TODO(verify): the book picture (Newspaper*.bmp, frame-sized) is put on the back buffer here, before the
        hook runs, with a plain copy of the surface `Organiser_open` made of it; the routine that does this in the
        original is not identified (no Blt / BltFast from that surface occurs in the hook)."""
        m = self.m
        w, h = m.screen
        back = m.surfaces[m.u32(m.u32(DISPLAY_PTR) + 0x24)]
        org = self.orgs.get((w, h))
        m.book_watch = 0
        if org is None:
            before = set(m.surfaces)
            org = m.alloc(0x8000)
            ok = m.call(0x5FC220, org, 0, 0, w, h) and m.call(0x5FD740, org)
            step(m, 'organiser: window 0x5FC220 + Organiser_open 0x5FD740 at %dx%d' % (w, h), ok)
            if not ok:
                raise Stop('Organiser_open failed: %s' % m.error)
            made = [m.surfaces[a] for a in m.surfaces if a not in before]
            books = [sf for sf in made if (sf.w, sf.h) == (w, h) and not sf.primary]
            if not books:
                raise Stop('the book picture surface was not created')
            self.orgs[(w, h)] = org
            self.books[(w, h)] = books[0]
            m.book_watch = self.books[(w, h)].addr  # any blit from the book picture is logged (Blt / BltFast)
        if not nobook:
            m.poke(back.buf, bytes(back.pitch * back.h))
        if os.environ.get('RO_ORG_DEBUG'):
            m.log('  organiser +0x3C7B..+0x3C7E = %s, +0x4110 = %d' % (list(m.peek(org + 0x3C7B, 4)), m.u32(org + 0x4110) & 0xFF))
        ok = m.call(0x414BA0, org, left, right)
        step(m, 'organiser %s: Organiser_set_pages %d %d' % (name, left, right), ok)
        if os.environ.get('RO_ORG_UPDATE'):  # the game's per-frame Organiser_update 0x58EFD0 before the draw
            step(m, '  Organiser_update 0x58EFD0', m.call(0x58EFD0, org))
        if not nobook:
            m.blit(back, 0, 0, self.books[(w, h)], 0, 0, w, h, False)
        bk = self.books[(w, h)]
        m.read_watch = (bk.buf, bk.buf + bk.pitch * bk.h) if os.environ.get('RO_READ_WATCH') else None
        m.read_hits = []
        ok = ok and m.call(0x46FAD0, org)
        m.read_watch = None
        if m.read_hits:
            m.log("  %s: the book picture's pixels are read %d times (first readers above): it IS painted in "
                  "Organiser_draw" % (name, len(m.read_hits)))
        else:
            m.log("  %s: nothing in Organiser_draw read the book picture's pixels" % name)
        step(m, 'organiser %s: Organiser_draw 0x46FAD0' % name, ok)
        px = m.peek(back.buf, back.pitch * back.h)
        m.log('  %s: %d / %d back-buffer bytes non-zero' % (name, sum(1 for b in px if b), len(px)))
        self.log_display_palette(name)
        if self.out and ok:
            pathlib.Path('%s.%s.surf' % (self.out, name)).write_bytes(px)


def run_script(scene, lines):
    """Script lines: `screen WxH`, `ticks N` (absolute), `street NAME sx sy w h flip c2534 c984 main [winx winy]`,
    `plan NAME x y w h scroll_x scroll_y`, `rooftop NAME x y w h scroll_x scroll_y [overlay_flag]` (0x756FE0; with
    `RO_ROOF_SPRITES=1` also OUT.NAME.sprites: one `sheet x y frame` line per 0x6A0820 call), `organiser NAME left right`
    (page ids); `#` comments."""
    for raw in lines:
        f = raw.split('#')[0].split()
        if not f:
            continue
        if f[0] == 'screen':
            scene.screen(*(int(v) for v in f[1].split('x')))
        elif f[0] == 'ticks':
            scene.advance(int(f[1]))
        elif f[0] == 'periodic':  # `periodic off`: street draws without the draw-time Civilian_tick_periodic
            scene.no_periodic = f[1] == 'off'
        elif f[0] == 'heads':  # `heads`: the organiser's own sprite load (the shared heads object 0x7AFA00)
            scene.heads_at_screen()
        elif f[0] == 'snap':  # `snap FILE`: the machine as it is now (for a later --snapshot run or an inspection)
            scene.m.snapshot(f[1], scene.game)
        elif f[0] == 'street':
            v = [int(x) for x in f[2:10]]
            scene.street(f[1], v, tuple(int(x) for x in f[10:12]) if len(f) >= 12 else (0, 0))
        elif f[0] == 'popup':  # `popup NAME x y w h PERSON` (client rect; PERSON = an address or `mwK`)
            scene.popup(f[1], tuple(int(v) for v in f[2:6]), f[6])
        elif f[0] == 'building':  # `building NAME tile_x tile_y`
            scene.building(f[1], int(f[2], 0), int(f[3], 0))
        elif f[0] == 'plan':  # `plan NAME x y w h scroll_x scroll_y [overlay_flag] [legend]`
            scene.plan(f[1], *(int(x) for x in f[2:8]), overlay=int(f[8], 0) if len(f) > 8 else 0, legend='legend' in f[9:])
        elif f[0] == 'rooftop':  # `rooftop NAME x y w h scroll_x scroll_y [overlay_flag]`
            scene.rooftop(f[1], *(int(x) for x in f[2:8]), overlay=int(f[8], 0) if len(f) > 8 else 0)
        elif f[0] == 'organiser':
            scene.organiser(f[1], int(f[2], 0), int(f[3], 0), nobook=len(f) > 4 and f[4] == 'nobook')
        elif f[0] == 'window':  # `window NAME TYPE x y w h [gang=G] [INDEX:OFFSET=VALUE ...]` (Window_open, every slot 5)
            gang = next((int(p[5:], 0) for p in f[7:] if p.startswith('gang=')), None)
            pokes = [tuple(int(v, 0) for v in p.replace('=', ':').split(':')) for p in f[7:] if not p.startswith('gang=')]
            scene.window(f[1], int(f[2], 0), *(int(v, 0) for v in f[3:7]), pokes=pokes, gang=gang)
        elif f[0] == 'game-dword':  # `game-dword OFF [VALUE]`: log (and with VALUE set) the game object's dword at OFF
            off = int(f[1], 0)
            if len(f) > 2:
                scene.m.w32(scene.game + off, int(f[2], 0))
            scene.m.log('game +%#x = %#x' % (off, scene.m.u32(scene.game + off)))
        elif f[0] == 'legend-filter':  # `legend-filter`: the type filter 0x5445F0 and mode 0x544620 of the last `window`
            m, win = scene.m, getattr(scene, 'last_window', None)
            if win:
                ok = m.call(0x5445F0, win)
                flt = m.reg(UC_X86_REG_EAX)
                ok = ok and m.call(0x544620, win)
                mode = m.reg(UC_X86_REG_EAX) & 0xFF
                count = m.u32(win + 0x118)
                step(m, 'legend %x: +0x118 = %#x, filter 0x5445F0 = %d, mode 0x544620 = %d' % (win, count, struct.unpack('<i', struct.pack('<I', flt))[0], mode), ok)
        elif f[0] == 'local-gang':  # `local-gang`: game +0x210 = the gang of slot +0x505 (+0x1FC + 4 slot), as a load sets it
            m, g = scene.m, scene.game
            slot = m.peek(g + 0x505, 1)[0]
            before = m.u32(g + 0x210)
            m.w32(g + 0x210, m.u32(g + 0x1FC + 4 * slot))
            m.log('local gang: slot +0x505 = %d, game +0x210 %#x -> %#x' % (slot, before, m.u32(g + 0x210)))
        elif f[0] == 'organiser-ui':  # `organiser-ui NAME left right [scroll_x scroll_y]`
            scene.organiser_ui(f[1], int(f[2], 0), int(f[3], 0), (int(f[4]), int(f[5])) if len(f) >= 6 else None)
        else:
            raise Stop('unknown script line: ' + raw)


def run_stages(args):
    m = Machine(args.game_exe)
    snap = args.snapshot
    if snap and pathlib.Path(snap).exists():
        game = m.restore(snap)
        m.log('restored the loaded game from the snapshot (game object %x)' % game)
        loaded = True
    else:
        game = startup(m)
        loaded = False
        if game and args.save:
            load_heads(m)
            loaded = load_save(m, game, pathlib.Path(args.save).read_bytes())
            if loaded and snap:
                m.snapshot(snap, game)
    if game and loaded and args.script:
        try:
            run_script(Scene(m, game, args.out), pathlib.Path(args.script).read_text().splitlines())
        except Stop as e:
            m.log('STOPPED: %s' % e)
            return 1
    m.log('DirectDraw calls: ' + ', '.join('%s x%d' % kv for kv in sorted(m.dd_calls.items())))
    m.log('text files read: %d, missing: %s' % (m.text_files, m.text_missing))
    m.log('CRT files opened: %d' % len(m.opened))
    if os.environ.get('RO_LOG_FILES'):
        for n in m.opened:
            m.log('  opened ' + n)
    return 0 if game else 1


def main(argv):
    ap = argparse.ArgumentParser()
    ap.add_argument('--game-exe', required=True, help='selected executable file')
    ap.add_argument('--save')
    ap.add_argument('--script', help='frames to draw: lines `screen WxH`, `ticks N`, `street NAME ...`, `plan NAME ...`')
    ap.add_argument('--out')
    ap.add_argument('--snapshot', help='file to save the loaded game to / restore it from (skips the 2 minute save load)')
    return run_stages(ap.parse_args(argv))


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
