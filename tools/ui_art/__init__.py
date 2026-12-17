# SPDX-License-Identifier: GPL-3.0-or-later
"""The interface kit: procedural pictures for the organiser and the front end."""
import pathlib
import sys

# The kit's modules import each other by plain name (render.py runs as a script).
_HERE = str(pathlib.Path(__file__).resolve().parent)
if _HERE not in sys.path:
    sys.path.insert(0, _HERE)
