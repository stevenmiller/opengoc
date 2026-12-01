# SPDX-License-Identifier: GPL-3.0-or-later
"""Source-line profile from tools/tickprof.py samples (run 69 b; Windows, x86_64-pc-windows-gnu builds).

    RIPDUMP=rips.txt TICKONLY=1 python tools/tickprof.py prof.txt game.exe ...    (the exe built with
        CARGO_PROFILE_RELEASE_DEBUG=line-tables-only: the DWARF line table, no other debug info)
    python tools/lineprof.py game.exe rips.txt [FUNC_SUBSTRING ...] [-n 40]

Maps each sampled RVA to its file:line through the exe's .debug_line (DWARF 4 / 5 line programs; inlined code
is named by the line of the inlined source) and prints the top lines, optionally only for samples inside exe
symbols (COFF, as tickprof names them) containing one of the substrings. Shares are % of the selected samples.
"""
import bisect, collections, os, struct, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from tickprof import coff_symbols, short  # noqa: E402


def sections(d):
    pe = struct.unpack_from('<I', d, 0x3C)[0]
    nsec = struct.unpack_from('<H', d, pe + 6)[0]
    opt = struct.unpack_from('<H', d, pe + 20)[0]
    symp, nsym = struct.unpack_from('<II', d, pe + 12)
    strt = symp + nsym * 18
    base = struct.unpack_from('<Q', d, pe + 24 + 24)[0]
    out = {}
    for i in range(nsec):
        o = pe + 24 + opt + i * 40
        raw = d[o:o + 8].rstrip(b'\0')
        if raw.startswith(b'/'):
            so = strt + int(raw[1:])
            raw = d[so:d.index(b'\0', so)]
        vsize, va, rsize, rptr = struct.unpack_from('<IIII', d, o + 8)
        out[raw.decode()] = (va, d[rptr:rptr + min(vsize or rsize, rsize)])
    return base, out


def uleb(b, i):
    r = s = 0
    while True:
        x = b[i]
        i += 1
        r |= (x & 0x7F) << s
        s += 7
        if x < 0x80:
            return r, i


def sleb(b, i):
    r = s = 0
    while True:
        x = b[i]
        i += 1
        r |= (x & 0x7F) << s
        s += 7
        if x < 0x80:
            if x & 0x40:
                r -= 1 << s
            return r, i


def cstr(b, i):
    j = b.index(b'\0', i)
    return b[i:j].decode(errors='replace'), j + 1


def read_form(b, i, form, off64, strs, line_strs):
    if form == 0x08:  # string
        return cstr(b, i)
    if form in (0x0e, 0x1f):  # strp / line_strp
        o = struct.unpack_from('<Q' if off64 else '<I', b, i)[0]
        src = strs if form == 0x0e else line_strs
        return cstr(src, o)[0], i + (8 if off64 else 4)
    if form == 0x0f:
        return uleb(b, i)
    if form == 0x0b:
        return b[i], i + 1
    if form == 0x05:
        return struct.unpack_from('<H', b, i)[0], i + 2
    if form == 0x06:
        return struct.unpack_from('<I', b, i)[0], i + 4
    if form == 0x07:
        return struct.unpack_from('<Q', b, i)[0], i + 8
    if form == 0x1e:
        return b[i:i + 16], i + 16
    if form == 0x09:  # block
        n, i = uleb(b, i)
        return b[i:i + n], i + n
    raise ValueError(f'form {form:#x}')


def line_rows(path):
    """[(rva, file, line)] sorted, from every line program of .debug_line."""
    d = open(path, 'rb').read()
    base, secs = sections(d)
    dl = secs['.debug_line'][1]
    strs = secs.get('.debug_str', (0, b''))[1]
    lstrs = secs.get('.debug_line_str', (0, b''))[1]
    rows = []
    i = 0
    while i < len(dl):
        ln = struct.unpack_from('<I', dl, i)[0]
        off64 = ln == 0xFFFFFFFF
        if off64:
            ln = struct.unpack_from('<Q', dl, i + 4)[0]
            i += 12
        else:
            i += 4
        end = i + ln
        ver = struct.unpack_from('<H', dl, i)[0]
        i += 2
        if ver >= 5:
            i += 2  # address size, segment selector size
        hl = struct.unpack_from('<Q' if off64 else '<I', dl, i)[0]
        i += 8 if off64 else 4
        prog = i + hl
        min_inst = dl[i]
        i += 1
        if ver >= 4:
            i += 1  # max ops per instruction
        i += 1  # default is_stmt
        line_base = struct.unpack_from('<b', dl, i)[0]
        line_range = dl[i + 1]
        opcode_base = dl[i + 2]
        i += 3
        std_len = list(dl[i:i + opcode_base - 1])
        i += opcode_base - 1
        dirs, files = [], []
        if ver < 5:
            dirs.append('')
            while dl[i]:
                s, i = cstr(dl, i)
                dirs.append(s)
            i += 1
            files.append('?')
            while dl[i]:
                s, i = cstr(dl, i)
                di, i = uleb(dl, i)
                _, i = uleb(dl, i)
                _, i = uleb(dl, i)
                files.append(s)
            i += 1
        else:
            for target in (dirs, files):
                nf = dl[i]
                i += 1
                fmt = []
                for _ in range(nf):
                    a, i = uleb(dl, i)
                    f, i = uleb(dl, i)
                    fmt.append((a, f))
                n, i = uleb(dl, i)
                for _ in range(n):
                    name = '?'
                    for a, f in fmt:
                        v, i = read_form(dl, i, f, off64, strs, lstrs)
                        if a == 1:
                            name = v
                    target.append(name)
        i = prog
        addr, fil, line = 0, 1, 1
        while i < end:
            op = dl[i]
            i += 1
            if op >= opcode_base:
                adj = op - opcode_base
                addr += (adj // line_range) * min_inst
                line += line_base + adj % line_range
                rows.append((addr, fil, line, files))
            elif op == 0:
                n, i = uleb(dl, i)
                sub = dl[i]
                if sub == 1:
                    rows.append((addr, fil, line, None))  # end of sequence
                    addr, fil, line = 0, 1, 1
                elif sub == 2:
                    addr = struct.unpack_from('<Q', dl, i + 1)[0]
                i += n
            elif op == 1:
                rows.append((addr, fil, line, files))
            elif op == 2:
                a, i = uleb(dl, i)
                addr += a * min_inst
            elif op == 3:
                a, i = sleb(dl, i)
                line += a
            elif op == 4:
                fil, i = uleb(dl, i)
            elif op in (5, 12):
                _, i = uleb(dl, i)
            elif op in (6, 7, 10, 11):
                pass
            elif op == 8:
                addr += ((255 - opcode_base) // line_range) * min_inst
            elif op == 9:
                addr += struct.unpack_from('<H', dl, i)[0]
                i += 2
            else:
                for _ in range(std_len[op - 1]):
                    _, i = uleb(dl, i)
        i = end
    out = []
    for a, f, l, files in rows:
        if a < base:
            continue
        name = None if files is None else (files[f] if f < len(files) else '?')
        out.append((a - base, name, l))
    out.sort(key=lambda r: r[0])
    return out


def main():
    args = sys.argv[1:]
    top = 40
    if '-n' in args:
        k = args.index('-n')
        top = int(args[k + 1])
        del args[k:k + 2]
    exe, rips, funcs = args[0], args[1], args[2:]
    rows = line_rows(exe)
    ra = [r[0] for r in rows]
    syms = coff_symbols(exe)
    sa = [a for a, _ in syms]
    c = collections.Counter()
    n = 0
    for s in open(rips).read().split():
        r = int(s, 16)
        if funcs:
            k = bisect.bisect_right(sa, r) - 1
            fn = short(syms[k][1]) if k >= 0 else '?'
            if not any(f in fn for f in funcs):
                continue
        n += 1
        k = bisect.bisect_right(ra, r) - 1
        if k < 0 or rows[k][1] is None:
            c['?'] += 1
        else:
            f = rows[k][1].replace('\\', '/')
            c[f'{f.split("/src/")[-1]}:{rows[k][2]}'] += 1
    print(f'{n} samples')
    for k, v in c.most_common(top):
        print(f'{v * 100 / max(1, n):5.1f} {k}')


if __name__ == '__main__':
    main()
