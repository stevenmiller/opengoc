# SPDX-License-Identifier: GPL-3.0-or-later
r"""Trig tables for EmuSteps specs: EmuSteps stubs Trig_tables_init 0x6AF560 (x87), so the tangent table 0x8FCD70
and the cosine table 0x8FCDF8 are zero in the emulator and every vehicle heading off the axes moves straight
(Vehicle_set_axis 0x613680 reads tan). `fill_lines()` writes them as the running game has them (sim::trig, with
the program's PI = 3.1415926536, truncated toward zero)."""
import math
import struct

PI = 3.1415926536


def tables():
    tan = [int(math.tan(j * PI / 128) * 65536.0) for j in range(33)]
    cos = [int(math.cos(j * PI / 128) * 65536.0) for j in range(33)]
    return tan, cos


def fill_lines():
    tan, cos = tables()
    hx = lambda v: struct.pack("<33i", *v).hex()
    return ["fill #8fcd70 " + hx(tan), "fill #8fcdf8 " + hx(cos)]
