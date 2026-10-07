#!/usr/bin/env python3
"""Shrink Ghidra `K:` decompile output (scripts/Dump.java) for reading.

usage: gd.py dump.txt [-o out.txt]

- drops local declarations, warning comments and blank lines;
- inlines DAT_ / _DAT_ globals whose value is a short float (from the `//@c` lines
  `K:` prints after each function); f32 when it prints short, else f64; words that
  read as small ints (flags, pointers, counters) and `&DAT_` operands are kept;
- drops `(float10)` and `(code **)`-style casts;
- collapses Ghidra's RTTI-cast blocks (calls through `FUN_00dd6d80` / `FUN_00dd6c90`)
  to `v = cast(p)`.
Reading aid only: never paste its output into the repo (CLAUDE.md section 1.2).
"""
import re
import struct
import sys


def f32(x):
    return struct.unpack("<f", struct.pack("<f", x))[0]


def short(x, single=False):
    if x != x or abs(x) > 1e7 or (x != 0 and abs(x) < 1e-6):
        return None
    for p in range(1, 9):
        s = f"{x:.{p}g}"
        if (f32(float(s)) if single else float(s)) == x:
            if "e" in s and 1e-4 <= abs(x) < 1e7:
                s = repr(float(s))
            return s if ("." in s or "e" in s) else s + ".0"
    return None


def consts(lines):
    out = {}
    for ln in lines:
        if not ln.startswith("//@c "):
            continue
        p = ln.split()
        addr, w = p[1].lower(), int(p[4])
        if abs(w) < 0x10000:  # an int / flag word / empty slot: keep the name
            continue
        v = short(struct.unpack("<f", struct.pack("<i", w))[0], True)
        if v is None:
            v = short(float(p[3]))
        if v is not None:
            out[addr] = v
    return out


DECL = re.compile(r"^\s{2}[\w\s\*]+?\s\*?\w+(\s*\[\d+\])?;$")
CAST = re.compile(r"\(float10\)|\(code \*\*\)|\(undefined4 \*\)|\(undefined \*\)")
NULL = r"(?:0x0|0|\(\w+ \*\)0x0)"
CAST_ELSE = re.compile(
    r"if \((\w+) == " + NULL + r"\) \{\s*(\w+) = (?:0x0|0\.0|0|\(\w+ \*\)0x0);\s*\}\s*"
    r"else \{[^{}]*?FUN_00dd6(?:d80|c90)\([^{}]*?\}")
CAST_IF = re.compile(
    r"if \((\w+) != " + NULL + r"\) \{[^{}]*?FUN_00dd6(?:d80|c90)\([^{}]*?"
    r"(\w+) = [^;{}]*?& \(uint\)\1\);\s*\}")


def shrink(func):
    lines = func.split("\n")
    cs = consts(lines)
    body, in_decl = [], False
    for ln in lines:
        t = ln.strip()
        if ln.startswith("//@c") or not t or t.startswith("/* WARNING"):
            continue
        if ln == "{":
            in_decl = True
            body.append(ln)
            continue
        if in_decl and DECL.match(ln):
            continue
        in_decl = False
        body.append(ln)
    s = "\n".join(body)
    s = CAST_ELSE.sub(lambda m: f"{m.group(2)} = cast({m.group(1)});", s)
    s = CAST_IF.sub(lambda m: f"if ({m.group(1)}) {m.group(2)} = cast({m.group(1)});", s)
    s = re.sub(r"(?<![&\w])_?DAT_([0-9a-f]{8})", lambda m: cs.get(m.group(1), m.group(0)), s)
    s = CAST.sub("", s)
    return s


def main():
    src = open(sys.argv[1], encoding="utf-8", errors="replace").read()
    parts = re.split(r"(?m)^(?=// ######## )", src)
    text = "\n".join(shrink(p) for p in parts if p.startswith("// ######## "))
    if "-o" in sys.argv:
        open(sys.argv[sys.argv.index("-o") + 1], "w", encoding="utf-8").write(text)
    else:
        sys.stdout.buffer.write(text.encode("utf-8"))


if __name__ == "__main__":
    main()
