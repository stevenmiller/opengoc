# SPDX-License-Identifier: GPL-3.0-or-later
"""Print PE header facts for a Windows executable/DLL: machine, timestamp, linker, sections, imports,
exports, resources summary, Rich header (compiler ids), debug directory.

    python -I tools/peinfo.py <selected-executable-file>
"""
import struct
import sys
import time

# Rich header product ids -> name (subset; enough to recognise MSVC 5/6 era tools)
RICH_PRODUCTS = {
    0x0001: "Import0", 0x0002: "Linker510", 0x0004: "Linker600", 0x0006: "Cvtres500",
    0x000A: "Utc12_C", 0x000B: "Utc12_CPP", 0x000E: "Linker600 (ImpLib)", 0x000F: "Masm613",
    0x0012: "Masm614", 0x0013: "Linker512", 0x0015: "Utc12_C_Std", 0x0016: "Utc12_CPP_Std",
    0x0019: "Implib700", 0x001C: "Utc12_C_Book", 0x001D: "Utc12_CPP_Book",
    0x005D: "Utc13_C", 0x005E: "Utc13_CPP", 0x005F: "Utc13_CPP_LTCG", 0x0060: "Utc13_C (7.0)",
}


def u16(b, o): return struct.unpack_from("<H", b, o)[0]
def u32(b, o): return struct.unpack_from("<I", b, o)[0]


def cstr(b, o):
    e = b.index(b"\0", o)
    return b[o:e].decode("latin-1")


class PE:
    def __init__(self, data):
        self.d = data
        self.pe = u32(data, 0x3C)
        assert data[self.pe:self.pe + 4] == b"PE\0\0"
        c = self.pe + 4
        self.machine, self.nsec, self.timestamp = u16(data, c), u16(data, c + 2), u32(data, c + 4)
        self.opt_size, self.chars = u16(data, c + 16), u16(data, c + 18)
        o = c + 20
        self.opt = o
        self.magic = u16(data, o)
        self.linker = (data[o + 2], data[o + 3])
        self.entry = u32(data, o + 16)
        self.image_base = u32(data, o + 28)
        self.subsystem = u16(data, o + 68)
        self.os_ver = (u16(data, o + 40), u16(data, o + 42))
        self.ndirs = u32(data, o + 92)
        self.dirs = [(u32(data, o + 96 + 8 * i), u32(data, o + 100 + 8 * i)) for i in range(self.ndirs)]
        s = o + self.opt_size
        self.sections = []
        for i in range(self.nsec):
            so = s + 40 * i
            name = data[so:so + 8].rstrip(b"\0").decode("latin-1")
            vsize, va, rsize, raw = u32(data, so + 8), u32(data, so + 12), u32(data, so + 16), u32(data, so + 20)
            self.sections.append((name, va, vsize, raw, rsize, u32(data, so + 36)))

    def off(self, rva):
        for name, va, vsize, raw, rsize, _ in self.sections:
            if va <= rva < va + max(vsize, rsize):
                return raw + rva - va
        return None

    def rich(self):
        d = self.d
        i = d.find(b"Rich", 0, self.pe)
        if i < 0:
            return None
        key = u32(d, i + 4)
        j = i - 4
        out = []
        while j > 0x40:
            v = u32(d, j) ^ key
            if v == 0x536E6144:  # "DanS"
                break
            j -= 4
        k = j + 16
        while k < i:
            comp, cnt = u32(d, k) ^ key, u32(d, k + 4) ^ key
            out.append((comp >> 16, comp & 0xFFFF, cnt))
            k += 8
        return out

    def imports(self):
        rva, size = self.dirs[1]
        res = []
        o = self.off(rva)
        while o is not None:
            ilt, _, _, name_rva, iat = struct.unpack_from("<5I", self.d, o)
            if name_rva == 0:
                break
            dll = cstr(self.d, self.off(name_rva))
            funcs = []
            t = self.off(ilt or iat)
            while True:
                e = u32(self.d, t)
                if e == 0:
                    break
                if e & 0x80000000:
                    funcs.append("#%d" % (e & 0xFFFF))
                else:
                    funcs.append(cstr(self.d, self.off(e) + 2))
                t += 4
            res.append((dll, funcs))
            o += 20
        return res

    def exports(self):
        rva, size = self.dirs[0]
        if not rva:
            return []
        o = self.off(rva)
        n_names, names_rva = u32(self.d, o + 24), u32(self.d, o + 32)
        no = self.off(names_rva)
        return [cstr(self.d, self.off(u32(self.d, no + 4 * i))) for i in range(n_names)]

    def debug(self):
        rva, size = self.dirs[6] if self.ndirs > 6 else (0, 0)
        out = []
        if not rva:
            return out
        o = self.off(rva)
        for i in range(size // 28):
            typ, sz, raw = u32(self.d, o + 12), u32(self.d, o + 16), u32(self.d, o + 24)
            entry = {"type": typ, "size": sz}
            if typ == 2:  # CodeView
                sig = self.d[raw:raw + 4]
                entry["sig"] = sig.decode("latin-1")
                if sig == b"NB10":
                    entry["pdb"] = cstr(self.d, raw + 16)
                elif sig == b"RSDS":
                    entry["pdb"] = cstr(self.d, raw + 24)
            out.append(entry)
            o += 28
        return out

    def resources(self):
        rva, size = self.dirs[2]
        if not rva:
            return {}
        base = self.off(rva)
        types = {}
        n1, n2 = u16(self.d, base + 12), u16(self.d, base + 14)
        for i in range(n1 + n2):
            name_id, sub = u32(self.d, base + 16 + 8 * i), u32(self.d, base + 20 + 8 * i)
            if name_id & 0x80000000:
                p = base + (name_id & 0x7FFFFFFF)
                ln = u16(self.d, p)
                key = self.d[p + 2:p + 2 + 2 * ln].decode("utf-16le")
            else:
                key = name_id
            sd = base + (sub & 0x7FFFFFFF)
            types[key] = u16(self.d, sd + 12) + u16(self.d, sd + 14)
        return types


RES_NAMES = {1: "CURSOR", 2: "BITMAP", 3: "ICON", 4: "MENU", 5: "DIALOG", 6: "STRING", 9: "ACCELERATOR",
             10: "RCDATA", 12: "GROUP_CURSOR", 14: "GROUP_ICON", 16: "VERSION", 24: "MANIFEST"}


def main(path):
    d = open(path, "rb").read()
    p = PE(d)
    print("file      ", path, len(d), "bytes")
    print("machine   ", hex(p.machine), "chars", hex(p.chars), "magic", hex(p.magic))
    print("timestamp ", hex(p.timestamp), time.strftime("%Y-%m-%d %H:%M:%S UTC", time.gmtime(p.timestamp)))
    print("linker    ", "%d.%d" % p.linker, " os", "%d.%d" % p.os_ver, " subsystem", p.subsystem)
    print("imagebase ", hex(p.image_base), " entry", hex(p.image_base + p.entry))
    print("sections:")
    for name, va, vsize, raw, rsize, ch in p.sections:
        print("   %-8s va=%08x vsize=%08x raw=%08x rsize=%08x chars=%08x" % (name, p.image_base + va, vsize, raw, rsize, ch))
    end = max(raw + rsize for _, _, _, raw, rsize, _ in p.sections)
    if end < len(d):
        print("overlay    %d bytes after last section at %x" % (len(d) - end, end))
    r = p.rich()
    if r:
        print("rich header (product, build, count):")
        for prod, build, cnt in r:
            print("   %-22s build %5d  x%d" % (RICH_PRODUCTS.get(prod, "prod_%#x" % prod), build, cnt))
    for e in p.debug():
        print("debug     ", e)
    res = p.resources()
    if res:
        print("resources ", ", ".join("%s:%d" % (RES_NAMES.get(k, k), v) for k, v in res.items()))
    ex = p.exports()
    if ex:
        print("exports    %d: %s" % (len(ex), ", ".join(ex[:40])))
    print("imports:")
    for dll, funcs in p.imports():
        print("   %s (%d): %s" % (dll, len(funcs), ", ".join(funcs)))


if __name__ == "__main__":
    for a in sys.argv[1:]:
        main(a)
        print()
