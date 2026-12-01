# SPDX-License-Identifier: GPL-3.0-or-later
import sys,struct,re
lines=open(sys.argv[1],encoding='utf-8-sig').read().splitlines()
def b(l): return bytes(int(x) for x in l.split('=')[1].split())
def u32(d,o): return struct.unpack_from('<I',d,o)[0]
def i32(d,o): return struct.unpack_from('<i',d,o)[0]
def u16(d,o): return struct.unpack_from('<H',d,o)[0]
for l in lines:
    if l.startswith('case '): print(l); continue
    if not (l.startswith('read ') or l.startswith('pre ')): continue
    key=l.split('=')[0].strip(); d=b(l)
    if '+4f0' in key:
        print(key, 'g', [i32(d,o) for o in (0,4,8,0x14,0x18,0x24)])
    elif key.endswith('+28 80') or key.endswith('+28'):
        raw=u32(d,0x10)
        s=f"{key} ctrl {u32(d,4):x} raw38 {raw:#x} flags {(raw>>3)&0x7ff:#x} st {raw&7} b14 {raw>>14&1} cd {d[0xd]} 40lo {d[0x18]:#x}"
        s+=f" | 44={d[0x1c]} 4c={i32(d,0x24)} 50={i32(d,0x28)} 54={d[0x2c]} 68={u16(d,0x40)} 6a={u16(d,0x42)} 6c={u16(d,0x44)} 70={i32(d,0x48)}"
        print(s)
    elif '84f0' in key or '857c' in key: print(key,[u32(d,o) for o in (0,4,8)])
    elif '27c' in key: print(key,'count',[u32(d,o) for o in (0,4,8,12)])
    elif '138' in key: print(key,[u32(d,o) for o in (0,4,8,12)])
    elif '7bfc4c' in key: print(key, hex(u32(d,0)))
    elif '280**' in key: print(key, 'id+40', hex(u32(d,0x40)), 'type', d[0xa])
    else: print(key, list(d))
