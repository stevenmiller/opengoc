# SPDX-License-Identifier: GPL-3.0-or-later
r"""Offline oracle: run routines of the original exe in Unicorn, straight from the player's install (no Ghidra needed).

    python -I tools/pe_emu.py GAME_EXE_OR_FOLDER SPEC_FILE > OUT_FILE

Reads the same spec text as tools/ghidra_scripts/EmuCases.java: case NAME / func HEX / this HEX / arg HEX / seed HEX /
load ADDR FILE / w ADDR VALUE SIZE / stub ADDR:ARGBYTES:RET (RET "ecx" = the this pointer) / jump JADDR:TARGET[:REG~VAL]
/ ctor ADDR ARGBYTES VTABLE / hit ADDR / hitargs ADDR N / ftol / read, goals, wps, list, objs (printed after the call) /
end. (Not supported: ftolround, and the Java tool's own options such as fast / pc64.) Each case starts from a fresh
image (the exe's sections at their load address) plus a scratch stack and a zeroed thread block behind FS, calls the
routine with the thiscall convention (this in ecx, arguments on the stack, callee cleans) and prints, in the Java
tool's output shape:

    case NAME
    rand#N ...                 one line per call of the game's and the C runtime's random functions
    returned true EAX=HEX divzero=N
    read ADDR = b0 b1 ...

Like the Java tool: memory is sparse and zero-filled (an unmapped page is mapped on first touch), operator new / malloc /
realloc use a bump allocator (the spec cannot stub them), a division by zero gives 0 and is skipped, a stub whose byte
count is not decimal is ignored. Errors print `STOPPED at ADDR: ...`. Unsupported directives stop with an error. Only
reads the exe; writes nothing. Environment: GOC_PE_TRACE=1 adds the last instruction addresses to a STOPPED line;
GOC_PE_STATS=FILE appends "case-name routine" per case; GOC_EMU=pe + OPENGOC_GAME_EXE switch the tools/*case*.py
generators to this tool through run() below (GOC_EMU_CMD=PROGRAM: any other oracle wrapper).
"""
import os
import pathlib
import struct
import subprocess
import sys

try:  # unicorn is only needed to run a spec; the helper run() below works without it
    from unicorn import Uc, UcError, UC_ARCH_X86, UC_MODE_32, UC_PROT_ALL, UC_HOOK_CODE, UC_HOOK_MEM_READ_UNMAPPED, UC_HOOK_MEM_WRITE_UNMAPPED
    from unicorn import UC_ERR_EXCEPTION
    from unicorn.x86_const import UC_X86_REG_GDTR, UC_X86_REG_FS, UC_X86_REG_SS, UC_X86_REG_DS, UC_X86_REG_ES, UC_X86_REG_EDX, UC_X86_REG_EAX, UC_X86_REG_ECX, UC_X86_REG_ESP, UC_X86_REG_EIP, UC_X86_REG_FPCW
except ImportError:
    pass


def run(cmd, **kw):
    """subprocess.run, except: with GOC_EMU=pe a `ghidra.ps1 ... EmuCases.java <dir> <spec>` command line is run on
    this tool instead (executable read from OPENGOC_GAME_EXE). Lets the *case.py generators switch oracle."""
    if os.environ.get('GOC_EMU') == 'pe' and any(str(c) == 'EmuCases.java' for c in cmd):
        cmd = [sys.executable, os.path.abspath(__file__), os.environ['OPENGOC_GAME_EXE'], cmd[-1]]
    elif os.environ.get('GOC_EMU_CMD') and any(str(c) == 'EmuCases.java' for c in cmd):
        cmd = [sys.executable, os.environ['GOC_EMU_CMD'], cmd[-1]]  # any other oracle wrapper: SPEC in, Java-shaped output on stdout
    return subprocess.run(cmd, **kw)

STACK = 0x7F000000
STACK_SIZE = 0x100000
SENTINEL = 0x00000FF0
MAX_INSNS = 400_000_000
GAME_RAND, CRT_RAND, SEED = 0x712500, 0x76B160, 0x9008E4
NEW_FNS, FREE_FNS, REALLOC_FN = (0x76A240, 0x76AC10), (0x76A250, 0x76B190), 0x76BC60  # operator new / malloc, delete / free, realloc
TEB = 0x0FE00000
HEAP, HEAP_SIZE = 0x10000000, 0x4000000  # same base and 16-byte padding as the Java oracle's allocator
IMPORT_BASE = 0x7E100000  # each imported function gets a stub address here; the IAT slot points at it
# stdcall imports: name -> (argument bytes popped, return value); the same stand-ins as the Java oracle uses
IMPORTS = {n: (int(a), int(r)) for n, a, r in (x.split(':') for x in (
    'EnterCriticalSection:4:0 LeaveCriticalSection:4:0 InitializeCriticalSection:4:0 DeleteCriticalSection:4:0 '
    'MessageBoxA:16:1 GetTickCount:0:1000 timeGetTime:0:1000 OutputDebugStringA:4:0 Sleep:4:0 SetCursor:4:0 '
    'ShowCursor:4:0 PostMessageA:16:1 SendMessageA:16:0 InvalidateRect:12:1 GetLastError:0:0 SetLastError:4:0 '
    'CloseHandle:4:1 GetLocalTime:4:0 GetSystemTime:4:0 timeKillEvent:4:0 timeSetEvent:20:1 KillTimer:8:1 '
    'SetTimer:16:1 wsprintfA:0:0 GetKeyState:4:0 GlobalUnlock:4:1 GlobalFree:4:0 DeleteFileA:4:1 '
    'GetFileAttributesA:4:4294967295 SetCurrentDirectoryA:4:1 RegCloseKey:4:0 RegOpenKeyExA:20:2 '
    'RegQueryValueExA:24:2 RegSetValueExA:24:0 RegCreateKeyExA:36:2 GetActiveWindow:0:1 GetFocus:0:1 SetFocus:4:1 '
    'GetDC:4:1 ReleaseDC:8:1 GetSystemMetrics:4:640 GetClientRect:8:1 GetWindowRect:8:1 SetWindowPos:28:1 '
    'ShowWindow:8:1 UpdateWindow:4:1 DestroyWindow:4:1 EnableWindow:8:0 SetWindowTextA:8:1 GetDeviceCaps:8:8 '
    'LoadCursorA:8:1 GetDlgItem:8:1 SetDlgItemTextA:12:1 SendDlgItemMessageA:20:0 SetUnhandledExceptionFilter:4:0 '
    'CreateWindowExA:48:1 SetCursorPos:8:1').split())}


def load_pe(path):
    """(image base, [(virtual address, bytes)]) for the sections of a 32-bit PE file."""
    d = pathlib.Path(path).read_bytes()
    pe = struct.unpack_from('<I', d, 0x3C)[0]
    assert d[pe:pe + 4] == b'PE\0\0'
    nsec = struct.unpack_from('<H', d, pe + 6)[0]
    opt_size = struct.unpack_from('<H', d, pe + 20)[0]
    opt = pe + 24
    base = struct.unpack_from('<I', d, opt + 28)[0]
    hdr_size = struct.unpack_from('<I', d, opt + 60)[0]
    segs = [(base, d[:hdr_size])]
    imp_rva = struct.unpack_from('<I', d, opt + 96 + 8)[0]  # data directory 1: imports
    for i in range(nsec):
        s = opt + opt_size + 40 * i
        vsize, va, rsize, raw = struct.unpack_from('<IIII', d, s + 8)
        data = d[raw:raw + min(rsize, vsize)] if rsize else b''
        segs.append((base + va, data.ljust(vsize, b'\0')))
    secs = []
    for i in range(nsec):
        s0 = opt + opt_size + 40 * i
        vsize, va, rsize, raw = struct.unpack_from('<IIII', d, s0 + 8)
        secs.append((va, max(vsize, rsize), raw))

    def raw_of(rva):
        for va, size, raw in secs:
            if va <= rva < va + size:
                return raw + rva - va
        return None

    def cstr(rva):
        o = raw_of(rva)
        return d[o:d.index(b'\0', o)].decode('latin-1')

    imports = []  # (address of the IAT slot, function name)
    while imp_rva:
        o = raw_of(imp_rva)
        orig_first, _, _, name_rva, iat_rva = struct.unpack_from('<IIIII', d, o)
        if not name_rva:
            break
        k = 0
        thunks = raw_of(orig_first or iat_rva)
        while True:
            t = struct.unpack_from('<I', d, thunks + 4 * k)[0]
            if not t:
                break
            if not t & 0x80000000:
                imports.append((base + iat_rva + 4 * k, cstr(t + 2)))
            k += 1
        imp_rva += 20
    return base, segs, imports


def fresh(segs, imports):
    mu = Uc(UC_ARCH_X86, UC_MODE_32)
    pages = set()
    for va, data in segs:
        for p in range(va & ~0xFFF, (va + len(data) + 0xFFF) & ~0xFFF, 0x1000):
            pages.add(p)
    runs = []
    for p in sorted(pages):
        if runs and runs[-1][1] == p:
            runs[-1][1] = p + 0x1000
        else:
            runs.append([p, p + 0x1000])
    for a, b in runs:
        mu.mem_map(a, b - a, UC_PROT_ALL)
    for va, data in segs:
        mu.mem_write(va, data)
    mu.mem_map(STACK, STACK_SIZE, UC_PROT_ALL)
    mu.mem_map(0x20000000, 0x2000000, UC_PROT_ALL)  # fabricated objects, as in the case files
    mu.mem_map(SENTINEL & ~0xFFF, 0x1000, UC_PROT_ALL)
    mu.reg_write(UC_X86_REG_FPCW, 0x27F)  # x87 precision control 53 bits, as the original's C runtime sets it (the Java oracle's "pc53")
    mu.mem_map(TEB, 0x1000, UC_PROT_ALL)  # thread block (zeroed) behind FS, for the SEH frames of the C++ prologues
    gdt = 0x7E200000  # one data descriptor (selector 8) whose base is the thread block; FS = that selector
    mu.mem_map(gdt, 0x1000, UC_PROT_ALL)
    desc = (0xFFF & 0xFFFF) | ((TEB & 0xFFFFFF) << 16) | (0x92 << 40) | (0x40 << 48) | ((TEB >> 24) << 56)
    mu.mem_write(gdt + 8, struct.pack('<Q', desc))
    mu.reg_write(UC_X86_REG_GDTR, (0, gdt, 0xFF, 0))
    mu.mem_write(gdt + 16, struct.pack('<Q', 0x00CF92000000FFFF))  # selector 0x10: flat 4 GB data, for SS / DS / ES
    mu.reg_write(UC_X86_REG_FS, 8)
    for seg in (UC_X86_REG_SS, UC_X86_REG_DS, UC_X86_REG_ES):
        mu.reg_write(seg, 0x10)
    mu.mem_map(HEAP, HEAP_SIZE, UC_PROT_ALL)  # bump allocator for operator new / malloc
    mu.mem_map(IMPORT_BASE, 0x10000, UC_PROT_ALL)
    for k, (slot, _) in enumerate(imports):
        mu.mem_write(slot, struct.pack('<I', IMPORT_BASE + 16 * k))
    return mu


def run_case(segs, imports, name, func, this, args, writes, post, loads=(), stubs=(), jumps=(), hits=None, ctors=None):
    hits = hits or {}
    ctors = ctors or {}
    mu = fresh(segs, imports)
    def put(addr, data):  # setup writes may touch pages nothing mapped (the oracle's memory is sparse): map them
        for page in range(addr & ~0xFFF, addr + len(data), 0x1000):
            try:
                mu.mem_map(page, 0x1000, UC_PROT_ALL)
            except UcError:
                pass  # already mapped
        mu.mem_write(addr, data)

    for addr, data in loads:
        put(addr, data)
    for addr, val, size in writes:
        put(addr, val.to_bytes(size, 'little'))
    draws = [0]

    def rand_hook(uc, address, size, user):
        n = draws[0]
        draws[0] += 1
        if address == GAME_RAND:
            seed = struct.unpack('<I', uc.mem_read(SEED, 4))[0]
            val = (((seed * 214013 + 2531011) & 0xFFFFFFFF) >> 16) & 0x7FFF
            print('rand#%d game value=%d' % (n, val))
        else:
            print('rand#%d CRT' % n)

    def peek(addr, n):  # reads of never-written memory give zeros, as in the oracle
        for page in range(addr & ~0xFFF, addr + n, 0x1000):
            try:
                mu.mem_map(page, 0x1000, UC_PROT_ALL)
            except UcError:
                pass
        return mu.mem_read(addr, n)

    def u32(a):
        return struct.unpack('<I', peek(a, 4))[0]

    def hit_hook(uc, address, size, user):
        line = 'hit %x' % address
        if user is not None:  # entry: ESP -> return address, then the stack arguments; ECX = this
            sp = uc.reg_read(UC_X86_REG_ESP)
            line += ' ecx=%x args' % uc.reg_read(UC_X86_REG_ECX) + ''.join(' %x' % u32(sp + 4 + 4 * k) for k in range(user))
        print(line)

    def ctor_hook(uc, address, size, user):
        argbytes, vtable = user
        obj = uc.reg_read(UC_X86_REG_ECX)
        uc.mem_write(obj, struct.pack('<I', vtable))
        stub_hook(uc, address, size, (argbytes, obj))

    def jump_hook(uc, address, size, user):
        target, regs = user
        for reg, val in regs:
            uc.reg_write(reg, val)
        uc.reg_write(UC_X86_REG_EIP, target)

    def stub_hook(uc, address, size, user):
        argbytes, ret = user
        esp = uc.reg_read(UC_X86_REG_ESP)
        back = struct.unpack('<I', uc.mem_read(esp, 4))[0]
        if ret is None:  # "ecx": a stubbed constructor returns its this pointer
            ret = uc.reg_read(UC_X86_REG_ECX)
        uc.reg_write(UC_X86_REG_EAX, ret)
        uc.reg_write(UC_X86_REG_ESP, esp + 4 + argbytes)
        uc.reg_write(UC_X86_REG_EIP, back)

    heap = [HEAP, {}]  # next free address, block address -> size (for realloc)

    def ret_cdecl(uc, value):
        esp = uc.reg_read(UC_X86_REG_ESP)
        uc.reg_write(UC_X86_REG_EAX, value)
        uc.reg_write(UC_X86_REG_EIP, struct.unpack('<I', uc.mem_read(esp, 4))[0])
        uc.reg_write(UC_X86_REG_ESP, esp + 4)

    def alloc(uc, n):
        a = heap[0]
        heap[0] += ((n + 15) & ~15) + 16
        heap[1][a] = n
        return a

    def heap_hook(uc, address, size, user):
        esp = uc.reg_read(UC_X86_REG_ESP)
        arg = lambda i: struct.unpack('<I', uc.mem_read(esp + 4 + 4 * i, 4))[0]
        if address in NEW_FNS:
            ret_cdecl(uc, alloc(uc, arg(0)))
        elif address == REALLOC_FN:
            old, n = arg(0), arg(1)
            a = alloc(uc, n)
            if old in heap[1]:
                uc.mem_write(a, bytes(uc.mem_read(old, min(heap[1][old], n))))
            ret_cdecl(uc, a)
        else:
            ret_cdecl(uc, 0)

    def import_hook(uc, address, size, user):
        name = imports[(address - IMPORT_BASE) // 16][1]
        esp = uc.reg_read(UC_X86_REG_ESP)
        arg = lambda i: struct.unpack('<I', uc.mem_read(esp + 4 + 4 * i, 4))[0]
        if name == 'HeapAlloc':
            argbytes, val = 12, alloc(uc, arg(2))
        elif name == 'GlobalAlloc':
            argbytes, val = 8, alloc(uc, arg(1))
        elif name in IMPORTS:
            argbytes, val = IMPORTS[name]
        else:
            print('import without stub: ' + name)
            uc.emu_stop()
            return
        uc.reg_write(UC_X86_REG_EAX, val)
        uc.reg_write(UC_X86_REG_EIP, struct.unpack('<I', uc.mem_read(esp, 4))[0])
        uc.reg_write(UC_X86_REG_ESP, esp + 4 + argbytes)

    if imports:
        mu.hook_add(UC_HOOK_CODE, import_hook, begin=IMPORT_BASE, end=IMPORT_BASE + 16 * len(imports))
    for a in NEW_FNS + FREE_FNS + (REALLOC_FN,):
        mu.hook_add(UC_HOOK_CODE, heap_hook, begin=a, end=a)
    for a in (GAME_RAND, CRT_RAND):
        mu.hook_add(UC_HOOK_CODE, rand_hook, begin=a, end=a)
    for a, nargs in hits.items():  # before the stub / jump at the same address, so the hit line comes first
        mu.hook_add(UC_HOOK_CODE, hit_hook, begin=a, end=a, user_data=nargs)
    runtime = NEW_FNS + FREE_FNS + (REALLOC_FN,)  # the oracle handles these first: a spec stub / jump on one is ignored
    stubs = [x for x in stubs if x[0] not in runtime]
    jumps = [x for x in jumps if x[0] not in runtime]
    for a, argbytes, ret in stubs:
        mu.hook_add(UC_HOOK_CODE, stub_hook, begin=a, end=a, user_data=(argbytes, ret))
    for a, target, regs in jumps:
        mu.hook_add(UC_HOOK_CODE, jump_hook, begin=a, end=a, user_data=(target, regs))
    for a, (argbytes, vtable) in ctors.items():
        mu.hook_add(UC_HOOK_CODE, ctor_hook, begin=a, end=a, user_data=(argbytes, vtable))
    sp = STACK + STACK_SIZE - 0x1000
    for a in reversed(args):
        sp -= 4
        mu.mem_write(sp, struct.pack('<I', a))
    sp -= 4
    mu.mem_write(sp, struct.pack('<I', SENTINEL))
    mu.reg_write(UC_X86_REG_ESP, sp)
    mu.reg_write(UC_X86_REG_ECX, this)
    print('case ' + name)
    trail = []
    if os.environ.get('GOC_PE_TRACE'):  # debugging aid: the last instruction addresses are printed on an error
        mu.hook_add(UC_HOOK_CODE, lambda uc, address, size, user: ((address < 0x20000000 or address > 0x21000000) and trail.append(address), trail[:-16] and trail.pop(0)))
    def lazy_map(uc, access, address, size, value, user):
        # the Java oracle's memory is sparse and zero-filled: a read or write of an unmapped page just works
        uc.mem_map(address & ~0xFFF, 0x1000, UC_PROT_ALL)
        return True
    mu.hook_add(UC_HOOK_MEM_READ_UNMAPPED | UC_HOOK_MEM_WRITE_UNMAPPED, lazy_map)
    divzero, start, left = 0, func, MAX_INSNS
    while True:
        try:
            mu.emu_start(start, SENTINEL, count=left)
        except UcError as e:
            eip = mu.reg_read(UC_X86_REG_EIP)
            ins = _insn_at(mu.mem_read(eip, 16), eip) if e.errno == UC_ERR_EXCEPTION else None
            if ins is not None and ins.mnemonic in ('div', 'idiv'):
                # as the Java oracle: a division by zero gives quotient and remainder 0, the instruction is skipped
                print('divide by 0 at %x skipped (EAX=EDX=0)' % eip)
                mu.reg_write(UC_X86_REG_EAX, 0)
                mu.reg_write(UC_X86_REG_EDX, 0)
                divzero += 1
                start, left = eip + ins.size, MAX_INSNS
                continue
            print('STOPPED at %x: error %s' % (eip, e) + (' trail ' + ' '.join('%x' % x for x in trail) if trail else ''))
            return
        break
    if mu.reg_read(UC_X86_REG_EIP) != SENTINEL:
        print('STOPPED at %x: error instruction limit reached' % mu.reg_read(UC_X86_REG_EIP))
        return
    print('returned true EAX=%x divzero=%d' % (mu.reg_read(UC_X86_REG_EAX), divzero))
    for p in post:
        addr = int(p[1], 16)
        if p[0] == 'goals':
            print('count %d' % struct.unpack('<h', peek(addr + 4, 2))[0])
            g = u32(addr + 8)
            for _ in range(400):
                if not g:
                    break
                b = bytes(peek(g, 0x14))
                sb = lambda i: struct.unpack('b', b[i:i + 1])[0]
                print('goal', sb(4), sb(5), sb(8), sb(9), struct.unpack('<h', b[10:12])[0], struct.unpack('<h', b[12:14])[0],
                      sb(14), sb(15), sb(16), sb(17))
                g = u32(g + 0x20)
        elif p[0] == 'list':
            vals, node = [], u32(addr)
            for _ in range(int(p[2])):
                if not node:
                    break
                vals.append('%x' % u32(node))
                node = u32(node + 4)
            print('list %s =' % p[1] + ''.join(' ' + v for v in vals))
        elif p[0] == 'objs':
            node, size = u32(addr), int(p[3], 16)
            for _ in range(int(p[2])):
                if not node:
                    break
                o = u32(node)
                print('obj %x =' % o + ''.join(' %d' % x for x in peek(o, size)))
                if len(p) > 4:
                    sub, n2 = [], u32(o + int(p[4], 16))
                    for _ in range(1000):
                        if not n2:
                            break
                        sub.append(' %x' % u32(n2))
                        n2 = u32(n2 + 4)
                    print('  sub =' + ''.join(sub))
                node = u32(node + 4)
        elif p[0] == 'wps':
            print('count %d' % u32(addr))
            g = u32(addr + 4)
            for _ in range(400):
                if not g:
                    break
                b = bytes(peek(g, 0xC))
                sb = lambda i: struct.unpack('b', b[i:i + 1])[0]
                print('wp', sb(0), struct.unpack('<h', b[2:4])[0], struct.unpack('<h', b[4:6])[0], *[sb(j) for j in range(6, 12)])
                g = u32(g + 0x10)
        else:
            print('read %x = %s' % (addr, ' '.join(str(b) for b in peek(addr, int(p[2])))))


REGS = {}  # register name -> unicorn constant, for jump directives
if 'UC_X86_REG_EAX' in globals():
    from unicorn import x86_const as _xc
    REGS = {n[len('UC_X86_REG_'):]: getattr(_xc, n) for n in dir(_xc) if n.startswith('UC_X86_REG_')}


def _insn_at(code, addr):
    """The instruction at addr (capstone), or None."""
    from capstone import Cs, CS_ARCH_X86, CS_MODE_32
    return next(Cs(CS_ARCH_X86, CS_MODE_32).disasm(bytes(code), addr, 1), None)


def selected_executable(path):
    """Accept a chosen executable, or a chosen folder containing exactly one valid PE executable."""
    path = pathlib.Path(path)
    if path.is_file():
        return path
    matches = []
    for candidate in path.glob('*.exe'):
        try:
            load_pe(candidate)
            matches.append(candidate)
        except (OSError, ValueError, struct.error):
            continue
    return matches[0] if len(matches) == 1 else None


def main(argv):
    game, spec = argv
    executable = selected_executable(game)
    if executable is None:
        raise SystemExit('select one executable file or a folder containing exactly one valid executable')
    _, segs, imports = load_pe(executable)
    name = None
    for line in open(spec, encoding='utf-8'):
        p = line.split()
        if not p or p[0].startswith('#'):
            continue
        k = p[0]
        if k == 'case':
            name, func, this, args, writes, post, loads, stubs = p[1], 0, 0, [], [], [], [], []
            jumps, hits, ctors = [], {}, {}
        elif k == 'func':
            func = int(p[1], 16)
        elif k == 'this':
            this = int(p[1], 16)
        elif k == 'arg':
            args.append(int(p[1], 16))
        elif k == 'w':
            writes.append((int(p[1], 16), int(p[2], 16), int(p[3])))
        elif k in ('read', 'goals', 'wps', 'list', 'objs'):
            post.append(p)
        elif k == 'seed':
            writes.append((SEED, int(p[1], 16), 4))
        elif k == 'load':
            loads.append((int(p[1], 16), pathlib.Path(p[2]).read_bytes()))
        elif k in ('stub', 'jump'):
            if p[1].startswith('J'):  # Jaddr:target[:REG~value ...]
                q = p[1][1:].split(':')
                regs = [(REGS[r.split('~')[0].upper()], int(r.split('~')[1], 16)) for r in q[2:]]
                jumps.append((int(q[0], 16), int(q[1], 16), regs))
            else:
                a, nb, r = p[1].split(':')
                if not nb.isdigit():  # the Java oracle only accepts a decimal byte count; anything else is ignored there
                    print('note: stub %s ignored (byte count not decimal), as the Java oracle does' % p[1], file=sys.stderr)
                    if os.environ.get('GOC_PE_STATS'):
                        open(os.environ['GOC_PE_STATS'] + '.notes', 'a').write('ignored stub ' + p[1] + chr(10))
                    continue
                stubs.append((int(a, 16), int(nb), None if r == 'ecx' else int(r, 16)))
        elif k == 'ftol':
            pass  # Unicorn runs the x87 control word natively, as the original does
        elif k == 'hit':
            hits[int(p[1], 16)] = None
        elif k == 'hitargs':
            hits[int(p[1], 16)] = int(p[2])
        elif k == 'ctor':
            ctors[int(p[1], 16)] = (int(p[2]), int(p[3], 16))
        elif k == 'end':
            if os.environ.get('GOC_PE_STATS'):  # one line per case run: name and routine address (for a coverage table)
                open(os.environ['GOC_PE_STATS'], 'a').write('%s %x' % (name, func) + chr(10))
            run_case(segs, imports, name, func, this, args, writes, post, loads, stubs, jumps, hits, ctors)
        else:
            sys.exit('unsupported directive: ' + k)


if __name__ == '__main__':
    main(sys.argv[1:])
