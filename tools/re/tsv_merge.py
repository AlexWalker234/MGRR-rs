#!/usr/bin/env python3
"""Resolve a git merge conflict in docs/re/r00_functions.tsv: for each address keep
the more advanced status (translated > partial > documented > replaced / middleware /
not R-00 > not started). Run inside the conflicted merge, then `git add` the file.
"""
import subprocess
from pathlib import Path

TSV = "docs/re/r00_functions.tsv"
RANK = {"not started": 0, "documented": 2, "partial": 3, "translated": 4}


def load(text):
    head, rows = [], {}
    for line in text.splitlines():
        if line.startswith("#") or not line.strip():
            head.append(line)
            continue
        p = line.split("\t")
        p += [""] * (3 - len(p))
        rows["0x%08X" % int(p[0], 16)] = p[1:3]
    return head, rows


def side(n):
    return subprocess.run(["git", "show", f":{n}:{TSV}"], capture_output=True, text=True,
                          encoding="utf-8", check=True).stdout


head, a = load(side(2))
_, b = load(side(3))
out = {}
for k in set(a) | set(b):
    x, y = a.get(k), b.get(k)
    if not x or not y:
        out[k] = x or y
    else:
        out[k] = x if RANK.get(x[0], 1) >= RANK.get(y[0], 1) else y
body = ["\t".join([k] + out[k]) for k in sorted(out, key=lambda s: int(s, 16))]
Path(TSV).write_text("\n".join(head + body) + "\n", encoding="utf-8")
print(f"resolved {len(out)} rows")
