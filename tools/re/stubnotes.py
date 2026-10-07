#!/usr/bin/env python3
"""Describe tiny functions (stubs, getters, thunks) from their instructions.

    stubnotes.py STUBS.tsv CAT.txt FLOATS.txt [--skip LO-HI ...] > notes.txt

STUBS.tsv: `addr<TAB>instr ; instr ; ...` (an `l:addr:3` listing up to the RET / JMP).
CAT.txt:   `C:` catalogue output (owners by vtable slot).
FLOATS.txt: `b:addr:1` output (addr, hex, float) for FLD operands.
Writes `docrows.py` notes: one section per owning class, one row per stub.
"""
import re
import sys


def describe(ins, floats):
    s = ins
    pops = re.search(r'RET 0x([0-9a-f]+)$', s)
    args = f' (pops {int(pops.group(1), 16) // 4} argument{"s" if int(pops.group(1), 16) > 4 else ""})' if pops else ''
    if re.fullmatch(r'RET( 0x[0-9a-f]+)?', s):
        return 'empty virtual: does nothing' + args
    m = re.fullmatch(r'XOR EAX,EAX ; RET( 0x[0-9a-f]+)?', s)
    if m:
        return 'returns 0 / false' + args
    if re.fullmatch(r'MOV AL,0x1 ; RET( 0x[0-9a-f]+)?', s):
        return 'returns true (byte)' + args
    if re.fullmatch(r'XOR AL,AL ; RET( 0x[0-9a-f]+)?', s):
        return 'returns false (byte)' + args
    m = re.fullmatch(r'MOV EAX,(0x[0-9a-f]+) ; RET( 0x[0-9a-f]+)?', s)
    if m:
        v = int(m.group(1), 16)
        if v > 0x400000:
            return f'returns the constant pointer `0x{v:08X}` (type / name data)' + args
        return f'returns {v}' + args
    m = re.fullmatch(r'OR EAX,0xffffffff ; RET( 0x[0-9a-f]+)?', s)
    if m:
        return 'returns −1' + args
    m = re.fullmatch(r'FLD float ptr \[ECX \+ (0x[0-9a-f]+)\] ; RET', s)
    if m:
        return f'getter: returns the float `+{m.group(1)}`'
    if s == 'FLDZ ; RET':
        return 'returns 0.0'
    m = re.fullmatch(r'INC dword ptr \[ECX \+ (0x[0-9a-f]+)\] ; RET', s)
    if m:
        return f'increments the counter `+{m.group(1)}`'
    if re.fullmatch(r'FLD1 ; RET', s):
        return 'returns 1.0'
    m = re.fullmatch(r'FLD float ptr \[0x([0-9a-f]+)\] ; RET', s)
    if m:
        return f'returns {floats.get(m.group(1).rjust(8, "0"), "the float at 0x" + m.group(1))}'
    m = re.fullmatch(r'MOV EAX,dword ptr \[ECX \+ (0x[0-9a-f]+)\] ; RET', s)
    if m:
        return f'getter: returns the field `+{m.group(1).upper().replace("0X", "0x")}`'
    m = re.fullmatch(r'MOV EAX,\[0x([0-9a-f]+)\] ; RET', s)
    if m:
        return f'returns the global `DAT_{m.group(1).upper()}`'
    m = re.fullmatch(r'MOV EAX,dword ptr \[ESP \+ 0x4\] ; MOV dword ptr \[ECX \+ (0x[0-9a-f]+)\],EAX ; RET 0x4', s)
    if m:
        return f'setter: stores its argument in `+{m.group(1)}`'
    m = re.fullmatch(r'MOV EAX,dword ptr \[ECX\] ; MOV E[A-D]X,dword ptr \[EAX \+ (0x[0-9a-f]+)\] ; JMP E[A-D]X', s)
    if m:
        return f'forwards to its own vtable slot `+{m.group(1)}`'
    m = re.fullmatch(r'JMP (0x[0-9a-f]+)', s)
    if m:
        return f'thunk: jumps to `{m.group(1).upper().replace("0X", "0x")}`'
    m = re.fullmatch(r'MOV ECX,dword ptr \[ECX\] ; JMP (0x[0-9a-f]+)', s)
    if m:
        return f'forwards to `{m.group(1)}` on the object at `+0`'
    m = re.fullmatch(r'MOV ECX,(0x[0-9a-f]+) ; JMP (0x[0-9a-f]+)', s)
    if m:
        return f'calls `{m.group(2)}` on the global object `{m.group(1)}`'
    m = re.fullmatch(r'MOV EAX,ECX ; MOV dword ptr \[EAX\],0x0 ; RET', s)
    if m:
        return 'constructor: clears the first word, returns `this`'
    return 'instructions: `' + s + '`'


def main():
    sys.stdout.reconfigure(encoding='utf-8')
    args = sys.argv[1:]
    skips = []
    while '--skip' in args:
        i = args.index('--skip')
        lo, hi = args[i + 1].split('-')
        skips.append((int(lo, 16), int(hi, 16)))
        del args[i:i + 2]
    stubs, cat, floats_path = args
    floats = {}
    for line in open(floats_path):
        p = line.split()
        if len(p) == 3 and not line.startswith('===='):
            floats[p[0]] = p[2]
    owners = {}
    for line in open(cat, encoding='utf-8', errors='replace'):
        p = line.rstrip('\n').split('\t')
        if len(p) >= 4 and not line.startswith('===='):
            owners[p[0]] = p[3]
    groups = {}
    for line in open(stubs):
        a, ins = line.rstrip('\n').split('\t', 1)
        if any(lo <= int(a, 16) < hi for lo, hi in skips) or 'CALL' in ins:
            continue
        own = owners.get(a, '')
        first = own.split(' ')[0] if own else ''
        cls = re.sub(r'\[.*', '', first) or 'free functions'
        slot = re.search(r'\[([0-9a-f]+)\]', first)
        many = len(own.split(' ')) > 2
        group = 'shared default virtuals' if many else cls
        name = f'{cls} vt+0x{slot.group(1)}' if slot else f'FUN_{a}'
        groups.setdefault(group, []).append(f'{a} | {name} | {describe(ins, floats)}')
    for g in sorted(groups):
        print(f'## Small functions: {g}')
        print('\n'.join(groups[g]))


if __name__ == '__main__':
    main()
