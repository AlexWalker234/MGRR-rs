#!/usr/bin/env python3
"""Resolve merge conflicts in a docs file by keeping both sides (ours, then theirs).

For docs where two branches appended sections at the same place (functions.md,
r00_level.md). Usage: keep_both.py FILE [FILE ...], then `git add` the files.
"""
import sys
from pathlib import Path

for name in sys.argv[1:]:
    p = Path(name)
    raw = p.read_bytes().decode("utf-8")
    out, n = [], 0
    for line in raw.splitlines(keepends=True):
        s = line.rstrip("\r\n")
        if s.startswith("<<<<<<< ") or s.startswith(">>>>>>> ") or s == "=======":
            n += s.startswith("<<<<<<< ")
            continue
        out.append(line)
    p.write_bytes("".join(out).encode("utf-8"))
    print(f"{name}: kept both sides of {n} conflicts")
