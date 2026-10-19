#!/usr/bin/env python3
"""Edit / query docs/re/r00_functions.tsv (address, status, area) without opening it.

  tsv.py set STATUS "AREA" ADDR [ADDR ...]   set rows (adds missing ones), stays sorted
  tsv.py get ADDR [ADDR ...]                 print rows
  tsv.py stats [REGEX]                       status counts, optionally of areas matching REGEX
  tsv.py todo LO HI [N]                      first N (40) not-started addresses in [LO, HI)
  tsv.py file STATUS "AREA" FILE             set every address listed in FILE (first column)

Addresses: 0x00BE4030, 00be4030 or be4030. STATUS: translated | partial | not started |
middleware | not R-00 | ... (free text, as in the file).
"""
import re
import sys
from pathlib import Path

TSV = Path(__file__).resolve().parents[2] / "docs" / "re" / "r00_functions.tsv"


def norm(a):
    return "0x%08X" % int(a, 16)


def load():
    head, rows = [], {}
    for ln in TSV.read_text(encoding="utf-8").splitlines():
        if ln.startswith("#") or not ln.strip():
            head.append(ln)
            continue
        p = ln.split("\t")
        p += [""] * (3 - len(p))
        rows[norm(p[0])] = p[1:]
    return head, rows


def save(head, rows):
    body = ["\t".join([a] + rows[a]) for a in sorted(rows, key=lambda a: int(a, 16))]
    TSV.write_text("\n".join(head + body) + "\n", encoding="utf-8")


def main(argv):
    if not argv:
        print(__doc__)
        return
    cmd = argv[0]
    head, rows = load()
    if cmd in ("set", "file"):
        status, area = argv[1], argv[2]
        addrs = argv[3:] if cmd == "set" else [
            l.split()[0] for l in Path(argv[3]).read_text().splitlines() if l.strip() and not l.startswith("#")]
        # Only update rows that already exist: a typo or a non-function token
        # (e.g. a constant like 0xFFFFFFFF) must not append a new row.
        bad = [a for a in addrs if norm(a) not in rows]
        for a in addrs:
            if norm(a) in rows:
                rows[norm(a)] = [status, area]
        save(head, rows)
        print(f"set {len(addrs) - len(bad)} rows")
        if bad:
            print("skipped (not in TSV): " + " ".join(bad))
    elif cmd == "get":
        for a in argv[1:]:
            print(norm(a), *rows.get(norm(a), ["(absent)"]), sep="\t")
    elif cmd == "stats":
        rx = re.compile(argv[1]) if len(argv) > 1 else None
        c = {}
        for s, area in rows.values():
            if rx is None or rx.search(area):
                c[s] = c.get(s, 0) + 1
        for s, n in sorted(c.items(), key=lambda x: -x[1]):
            print(n, s)
    elif cmd == "todo":
        lo, hi = int(argv[1], 16), int(argv[2], 16)
        n = int(argv[3]) if len(argv) > 3 else 40
        hits = [a for a in sorted(rows, key=lambda a: int(a, 16))
                if lo <= int(a, 16) < hi and rows[a][0] == "not started"]
        print(f"{len(hits)} not started")
        print(" ".join(hits[:n]))
    else:
        print(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
