# SPDX-License-Identifier: GPL-3.0-or-later
r"""Run 76 g: EmuSteps spec for bug GU20 (building window round buttons on a business run by someone else).

    python -I tools/gu20_emu_spec.py > gu20.spec
    powershell -ExecutionPolicy Bypass -File tools\ghidra.ps1 -Proj 19 EmuSteps.java <game dir> <Week 25.011 .bin> gu20.spec
        fast eax 406852:0:7 404cd2:0:0 403e2c:0:0 401df7:0:0 407ad6:0:61000000 402f63:0:0 407fcc:4:0 405fce:8:0

(paths without spaces). A zeroed fake window at 0x60000000 (vtable 0x7811A8, +0x14C = the tile, client origin 0x100),
the round-button sprite set [0x7BBBFC] faked as 26 x 25 full-mask frames 0 / 3 / 6 (BuildingWindow.spr is not loaded
in the emulator), a tooltip object at 0x60004000, layer byte 0x80C9E0 and game +0x16E8 (end of week) set for the
organiser. Stubs: Window_index_of / 0x62EA80 (refresh), Window_update, Window_find (0), Window_get (a zeroed organiser
object 0x61000000), BuildingWindow_build_text, 0x738370 / 0x738520 (resize). Results: docs/BUGS.md GU20,
re/notes/run76_g_handover.md. The fake regions are not in EmuSteps' snapshot, so every case zeroes them first.
"""
W='#60000000'
tiles={'R':(76,91),'G':(106,102),'N':(16,6),'O':(27,6),'OG':(41,31),'E':(17,7)}
frame='1a00190000000000'+'00'*12+'00300060'
out=[]
def setup(name,t,layer):
    out.append(f'case {name}')
    x,y=tiles[t]
    out.append(f'tile T {x} {y}')
    out.append('fill #60000000 '+'00'*0x200)
    out.append('fill #60004000 '+'00'*0x90)
    out.append('fill #61000100 '+'00'*0x20)
    out.append('fill #61004120 '+'00'*0x20)
    out.append(f'w {W} 7811a8 4')
    out.append(f'w {W}+14c $T 4')
    out.append(f'w {W}+b8 100 4')
    out.append(f'w {W}+bc 100 4')
    out.append(f'w {W}+c 1 4')
    out.append('w #7bbbfc 60002000 4')
    out.append('w #60002000 60002100 4')
    for i in (0,3,6):
        out.append(f'fill #{0x60002100+i*0x18:x} {frame}')
    out.append('fill #60003000 '+'ff'*100)
    out.append('w #7c003c 60004000 4')
    out.append(f'w #80c9e0 {layer} 4')
    out.append(f'w g+16e8 {1 if layer else 0} 4')
def refresh_reads(pre=False):
    k='readpre' if pre else 'read'
    for a,n in (('148',4),('150',4),('170',4),('120',7),('140',4),('1c8',4),('1a8',4)):
        out.append(f'{k} {W}+{a} {n}')
# A: refresh per tile, layer 1 (and R in layer 0)
for t in tiles:
    setup(f'refresh_{t}_L1',t,1)
    out.append(f'readpre $T+2c 8')
    out.append(f'func 6b10a0'); out.append(f'this {W}')
    refresh_reads(); out.append('end')
setup('refresh_R_L0','R',0)
out.append(f'func 6b10a0'); out.append(f'this {W}')
refresh_reads(); out.append('end')
# B: hit test at the three round buttons
for t,layer in (('R',1),('G',1),('N',1),('O',1),('OG',1),('E',1),('R',0),('N',0)):
    for bx,nm in ((0x46,'sack'),(0x60,'give'),(0x7a,'pay')):
        setup(f'hit_{t}_L{layer}_{nm}',t,layer)
        out.append(f'pre 6b10a0 {W}')
        out.append(f'w #80c9d0 {0x100+bx+5:x} 4')
        out.append(f'w #80c9d4 {0x100+0x31+6:x} 4')
        out.append(f'func 6b0cf0'); out.append(f'this {W}')
        out.append('read #60004000+74 12')
        out.append('end')
    # a point on the text away from the buttons
    setup(f'hit_{t}_L{layer}_text',t,layer)
    out.append(f'pre 6b10a0 {W}')
    out.append('w #80c9d0 1a0 4'); out.append('w #80c9d4 1a0 4')
    out.append(f'func 6b0cf0'); out.append(f'this {W}')
    out.append('read #60004000+74 12'); out.append('end')
def press(zone,down):
    out.append(f'w {W}+94 {zone:x} 4')
    out.append(f'w #7b3b70 {down} 4')
    out.append(f'pre 6b3de0 {W}')
# C: Return to Base through BuildingWindow_update (press, release), then refresh
for t in ('R','G','N'):
    setup(f'give_{t}','{}'.format(t),1)
    out.append('readpre $T+2c 8')
    out.append(f'pre 6b10a0 {W}')
    out.append(f'readpre {W}+148 4')
    out.append('w #8ffedc 0 4'); out.append(f'w {W}+130 1 4')
    press(0x199,1)
    out.append(f'readpre {W}+125 1')
    out.append(f'w {W}+94 199 4'); out.append('w #7b3b70 0 4')
    out.append(f'pre 6b3de0 {W}')
    out.append(f'readpre #61000000+4124 12')
    out.append(f'readpre {W}+125 1')
    out.append('readpre $T+2c 8')
    out.append(f'func 6b10a0'); out.append(f'this {W}')
    refresh_reads(); out.append('end')
# D: Hood Pay on the rival hood: open, (increase | decrease | nothing), leave
for var in ('up','down','none'):
    setup(f'pay_R_{var}','R',1)
    out.append(f'pre 6b10a0 {W}')
    out.append(f'readpre {W}+148*+7e 2')
    out.append(f'readpre {W}+1c8 4')
    out.append('w #8ffedc 0 4'); out.append(f'w {W}+130 1 4')
    press(0x19a,1)
    out.append(f'readpre {W}+140 4'); out.append(f'readpre {W}+126 1')
    press(0x19a,0)
    if var!='none':
        z=199 if var=='up' else 200
        press(z,1)
        out.append(f'readpre {W}+1c4 8'); out.append(f'readpre {W}+127 2')
        press(z,0)
    out.append(f'w {W}+94 19a 4'); out.append('w #7b3b70 1 4')
    out.append(f'func 6b3de0'); out.append(f'this {W}')
    out.append(f'read {W}+140 4'); out.append(f'read {W}+126 1'); out.append(f'read {W}+1c4 8')
    out.append(f'read {W}+148*+7e 2'); out.append('read #61000000+4124 4'); out.append('read #61000000+4134 4')
    out.append('end')
# E: Sack Hood press on the rival hood
setup('sack_R','R',1)
out.append(f'pre 6b10a0 {W}')
out.append('w #8ffedc 0 4'); out.append(f'w {W}+130 1 4')
out.append(f'w {W}+94 198 4'); out.append('w #7b3b70 1 4')
out.append(f'func 6b3de0'); out.append(f'this {W}')
out.append(f'read {W}+140 4'); out.append(f'read {W}+124 1'); out.append('end')
print(chr(10).join(out))
