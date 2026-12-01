# SPDX-License-Identifier: GPL-3.0-or-later
"""Sampling profiler for the game's headless bench (run 64 a; Windows, x86_64-pc-windows-gnu builds).

    python tools/tickprof.py OUT.txt path/to/game.exe --game-dir ... --save ... --png x.png --bench-week 10

Starts the exe, suspends its main thread about every 0.5-1 ms and records RIP (GetThreadContext). An RIP inside the
exe is named from the exe's COFF symbol table (the gnu toolchain keeps it; a release build is enough, no debug info
needed); an RIP outside it is named "ext:<dll>:<nearest export>" (exports read from System32, the DLL bases are the
same in every process of a boot). With TICKONLY=1 only the samples of the tick loop are counted: the window is the
longest stretch without a Map::from_game sample (the load before it, the week turn's map rebuild after it);
TICKMARK=a,b,... names other marker substrings (since run 65 a's map cache from_game is rare: run 67 b uses
TICKMARK=from_game,population_week,place_map,week).
Self time only (no call stacks). Shares in OUT are % of the counted samples. Nothing is written but OUT.
Run 73 a: STACKS=file also writes inclusive shares (each sample counts once for every exe function with a return
address in the raw stack above RSP: a word in the exe's code that follows a call instruction; stale words over-count
small functions, so read it for the big callers only); CALLERS=a,b adds the first CALLDEPTH (4) return addresses of
the samples inside functions named a, b ("C" lines). STACKBYTES (24576) sets how much stack is read per sample.
"""
import bisect, collections, ctypes, ctypes.wintypes as W, os, struct, subprocess, sys, threading, time

k32 = ctypes.WinDLL('kernel32', use_last_error=True)
psapi = ctypes.WinDLL('psapi')


class CONTEXT(ctypes.Structure):
    _fields_ = [('P1Home', ctypes.c_uint64 * 6), ('ContextFlags', W.DWORD), ('MxCsr', W.DWORD),
                ('seg', W.WORD * 6), ('EFlags', W.DWORD), ('Dr', ctypes.c_uint64 * 6),
                ('gp', ctypes.c_uint64 * 16), ('Rip', ctypes.c_uint64), ('rest', ctypes.c_byte * 1024)]


class TE32(ctypes.Structure):
    _fields_ = [('dwSize', W.DWORD), ('cntUsage', W.DWORD), ('th32ThreadID', W.DWORD),
                ('th32OwnerProcessID', W.DWORD), ('tpBasePri', W.LONG), ('tpDeltaPri', W.LONG), ('dwFlags', W.DWORD)]


def pe_sections(d):
    pe = struct.unpack_from('<I', d, 0x3C)[0]
    nsec = struct.unpack_from('<H', d, pe + 6)[0]
    opt = struct.unpack_from('<H', d, pe + 20)[0]
    secs = [struct.unpack_from('<IIII', d, pe + 24 + opt + i * 40 + 8) for i in range(nsec)]
    return pe, secs


def coff_symbols(path):
    """(rva, name) of the exe's function symbols, sorted."""
    d = open(path, 'rb').read()
    pe, secs = pe_sections(d)
    symp, nsym = struct.unpack_from('<II', d, pe + 12)
    strt = symp + nsym * 18
    out = []
    i = 0
    while i < nsym:
        o = symp + i * 18
        raw = d[o:o + 8]
        if raw[:4] == bytes(4):
            so = strt + struct.unpack_from('<I', raw, 4)[0]
            name = d[so:d.index(bytes(1), so)]
        else:
            name = raw.rstrip(bytes(1))
        val, sec, typ, cls, aux = struct.unpack_from('<IhHBB', d, o + 8)
        if sec > 0 and (typ & 0x20 or cls in (2, 3)):
            out.append((secs[sec - 1][1] + val, name.decode(errors='replace')))
        i += 1 + aux
    out.sort()
    return out


def exports(path):
    """(rva, name) of a DLL's exports, sorted."""
    d = open(path, 'rb').read()
    pe, secs = pe_sections(d)

    def off(rv):
        for vs, va, rs, ro in secs:
            if va <= rv < va + max(vs, rs):
                return rv - va + ro
    eo = off(struct.unpack_from('<I', d, pe + 24 + 112)[0])
    _, nn, af, anp, aop = struct.unpack_from('<IIIII', d, eo + 20)
    out = []
    for i in range(nn):
        no = off(struct.unpack_from('<I', d, off(anp) + 4 * i)[0])
        o2 = struct.unpack_from('<H', d, off(aop) + 2 * i)[0]
        out.append((struct.unpack_from('<I', d, off(af) + 4 * o2)[0], d[no:d.index(bytes(1), no)].decode()))
    out.sort()
    return out


def short(n):
    """The last identifiers of a mangled Rust name (legacy _ZN or v0 _R), crate hashes dropped."""
    ids, j = [], 0
    body = n[3:] if n.startswith('_ZN') else n[2:] if n.startswith('_R') else None
    if body is None:
        return n
    body = body.split('.llvm.')[0]
    while j < len(body):
        if body[j] in 'Bs' and not body.startswith('_', j):
            # v0 back-reference `B<base62>_` / disambiguator `s<base62>_` (crate hashes too)
            k = body.find('_', j)
            j = len(body) if k < 0 else k + 1
            continue
        if body[j].isdigit():
            k = j
            while k < len(body) and body[k].isdigit():
                k += 1
            ln = int(body[j:k])
            if k < len(body) and body[k] == '_':
                k += 1
            ident = body[k:k + ln]
            if not (ident.startswith('h') and len(ident) == 17):
                ids.append(ident)
            j = k + ln
        else:
            j += 1
    return '::'.join(ids[-3:]) if ids else n


def main():
    out, exe = sys.argv[1], os.path.abspath(sys.argv[2])
    p = subprocess.Popen([exe] + sys.argv[3:], stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    time.sleep(0.05)
    snap = k32.CreateToolhelp32Snapshot(4, 0)
    te = TE32()
    te.dwSize = ctypes.sizeof(TE32)
    tid, ok = None, k32.Thread32First(snap, ctypes.byref(te))
    while ok:
        if te.th32OwnerProcessID == p.pid:
            tid = te.th32ThreadID
            break
        ok = k32.Thread32Next(snap, ctypes.byref(te))
    k32.CloseHandle(snap)
    ph = k32.OpenProcess(0x1F0FFF, False, p.pid)
    th = k32.OpenThread(0x1FFFFF, False, tid)
    mb = (ctypes.c_void_p * 1024)()
    nd = W.DWORD()
    # the module list can still be empty right after the start (run 69 f): asked again until the exe is in it
    for _ in range(200):
        psapi.EnumProcessModules(ph, mb, ctypes.sizeof(mb), ctypes.byref(nd))
        if mb[0]:
            break
        time.sleep(0.005)
    img = mb[0]
    buf = ctypes.create_string_buffer(ctypes.sizeof(CONTEXT) + 16)
    addr = (ctypes.addressof(buf) + 15) & ~15
    ctx = CONTEXT.from_address(addr)
    lines, samples, mods = [], [], []
    stacks = os.environ.get('STACKS')
    sbuf, stk = ctypes.create_string_buffer(int(os.environ.get('STACKBYTES', '24576'))), []
    threading.Thread(target=lambda: [lines.append(l.decode(errors='replace')) for l in p.stdout], daemon=True).start()
    while p.poll() is None:
        if k32.SuspendThread(th) == 0xFFFFFFFF:
            break
        ctx.ContextFlags = 0x100001
        if k32.GetThreadContext(th, ctypes.c_void_p(addr)):
            samples.append((ctx.Rip, time.perf_counter()))
            if stacks:
                # run 73 a: the raw stack above RSP (scanned for return addresses after the run)
                rsp = ctx.gp[4]
                got = ctypes.c_size_t()
                k32.ReadProcessMemory(ph, ctypes.c_void_p(rsp), sbuf, len(sbuf), ctypes.byref(got))
                stk.append(sbuf.raw[:got.value])
        k32.ResumeThread(th)
        if len(samples) == 1000 and not mods:
            psapi.EnumProcessModules(ph, mb, ctypes.sizeof(mb), ctypes.byref(nd))
            for j in range(nd.value // 8):
                mi = (ctypes.c_void_p * 3)()
                psapi.GetModuleInformation(ph, ctypes.c_void_p(mb[j]), mi, 24)
                nb = ctypes.create_string_buffer(260)
                psapi.GetModuleBaseNameA(ph, ctypes.c_void_p(mb[j]), nb, 260)
                base = mi[0] or 0
                mods.append((base, base + ctypes.c_uint32.from_buffer(mi, 8).value, nb.value.decode()))
        time.sleep(0.0005)
    syms = coff_symbols(exe)
    addrs = [a for a, _ in syms]
    exp = {}

    def name(r):
        if mb[0] and 0 <= r - img < (1 << 28):
            k = bisect.bisect_right(addrs, r - img) - 1
            if k >= 0:
                return short(syms[k][1])
        for a0, a1, m in mods:
            if a0 <= r < a1:
                if m not in exp:
                    try:
                        exp[m] = exports(os.path.join(os.environ['SystemRoot'], 'System32', m))
                    except Exception:
                        exp[m] = []
                e = exp[m]
                k = bisect.bisect_right([a for a, _ in e], r - a0) - 1
                return f'ext:{m}:{e[k][1] if k >= 0 else "?"}'
        return 'ext:?'

    named = [(name(r), t) for r, t in samples]
    lo, hi = named[0][1] if named else 0, named[-1][1] if named else 0
    if os.environ.get('TICKONLY') == '1':
        marks = os.environ.get('TICKMARK', 'from_game').split(',')
        fg = [t for n, t in named if any(m in n for m in marks)]
        gaps = sorted((b - a, a, b) for a, b in zip(fg, fg[1:]))
        if gaps:
            _, lo, hi = gaps[-1]
            lo, hi = lo + 0.05, hi - 0.05
    c = collections.Counter(n for n, t in named if lo <= t <= hi)
    if os.environ.get('RIPDUMP'):
        # run 69 b: the exe RVAs of the counted samples, one per line (tools/lineprof.py maps them to source lines)
        with open(os.environ['RIPDUMP'], 'w') as f:
            f.writelines('%x\n' % (r - img) for (r, t) in samples if lo <= t <= hi and mb[0] and 0 <= r - img < (1 << 28))
    tot = max(1, sum(c.values()))
    if stacks:
        # run 73 a: inclusive shares: a sample counts once for every exe function with a return address on its stack
        # (a word in the exe's code range that follows a call instruction; stale words can over-count a little)
        exe_d = open(exe, 'rb').read()
        pe0, secs0 = pe_sections(exe_d)
        text = [(va, va + vs, ro) for vs, va, rs, ro in secs0 if va <= syms[0][0] < va + vs] or [(0, 0, 0)]
        t0, t1, tro = text[0]

        def after_call(rva):
            o = rva - t0 + tro
            if not (t0 + 6 <= rva < t1):
                return False
            b = exe_d[o - 6:o]
            return b[1] == 0xE8 or (b[4] == 0xFF and (b[5] & 0x38) == 0x10) or (b[0] == 0xFF and (b[1] & 0x38) == 0x10) \
                or (b[3] == 0xFF and (b[4] & 0x38) == 0x10) or (b[2] == 0xFF and (b[3] & 0x38) == 0x10)
        inc = collections.Counter()
        # CALLERS=a,b: also the chains (first CALLDEPTH exe return addresses) of samples inside functions named a, b
        want = [x for x in os.environ.get('CALLERS', '').split(',') if x]
        depth = int(os.environ.get('CALLDEPTH', '4'))
        chains = collections.Counter()
        for (r, t), raw in zip(samples, stk):
            if not (lo <= t <= hi):
                continue
            fs = {name(r)}
            leaf = name(r)
            if want and any(x in leaf for x in want):
                ch = [leaf]
                for j in range(0, len(raw) - 7, 8):
                    v = struct.unpack_from('<Q', raw, j)[0] - img
                    if 0 <= v < (1 << 28) and after_call(v):
                        k = bisect.bisect_right(addrs, v) - 1
                        if k >= 0:
                            ch.append(short(syms[k][1]))
                            if len(ch) > depth:
                                break
                chains[' < '.join(ch)] += 1
            for j in range(0, len(raw) - 7, 8):
                v = struct.unpack_from('<Q', raw, j)[0] - img
                if 0 <= v < (1 << 28) and after_call(v):
                    k = bisect.bisect_right(addrs, v) - 1
                    if k >= 0:
                        fs.add(short(syms[k][1]))
            inc.update(fs)
        with open(stacks, 'w') as f:
            for k, v in chains.most_common(60):
                f.write(f'C {v * 100 / tot:5.2f} {k}' + chr(10))
            for k, v in inc.most_common(150):
                f.write(f'{v * 100 / tot:5.1f} {k}\n')
    ext = sum(v for k, v in c.items() if k.startswith('ext:'))
    with open(out, 'w') as f:
        f.write(''.join(lines))
        f.write(f'{tot} samples counted ({len(samples)} in all), window {hi - lo:.3f} s, outside the exe {ext * 100 / tot:.1f} %\n')
        for k, v in c.most_common(80):
            f.write(f'{v * 100 / tot:5.1f} {k}\n')


if __name__ == '__main__':
    main()
