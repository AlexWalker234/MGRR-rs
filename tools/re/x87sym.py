"""Symbolic x87 tracer for Ghidra listings (l: output of Dump.java).

Usage: python x87sym.py listing.txt start end [branch overrides addr=taken|fall ...]
Follows a single path; conditional jumps fall through unless overridden
(addr=taken). Prints every float store with its symbolic expression.
"""
import re, sys

lines = []
for ln in open(sys.argv[1], encoding='utf-8', errors='replace'):
    m = re.match(r'([0-9a-f]{8})\s+(.*?)(?:\s+#([0-9a-f]+))?$', ln.strip())
    if m:
        lines.append((int(m.group(1), 16), m.group(2).strip(), bytes.fromhex(m.group(3) or '')))
start, end = int(sys.argv[2], 16), int(sys.argv[3], 16)
over = {}
EXTRA = {}
for a in sys.argv[4:]:
    k, v = a.split('=')
    if v.startswith('pop'):
        EXTRA[int(k, 16)] = int(v[3:])
    else:
        over[int(k, 16)] = v
idx = {a: i for i, (a, _, _b) in enumerate(lines)}
CLEAN = {'0x00d82510': 8, '0x00a925a0': 4, '0x00a92640': 4}
for a in sys.argv[4:]:
    pass

st = []          # st[0] = top
mem = {}         # stack slot offset (relative to entry ESP) -> expr
esp = 0          # relative
regs = {}
fpu_flags = None


def S(i):
    return st[i] if i < len(st) else f'?st{i}'


def push(v):
    st.insert(0, v)


def pop():
    return st.pop(0) if st else '?pop'


def p(x):
    x = str(x)
    return x if re.fullmatch(r'[\w\.\-\[\]+]+', x) else f'({x})'


def addr_of(op):
    m = re.search(r'\[(.+)\]', op)
    inner = m.group(1).replace(' ', '')
    m2 = re.fullmatch(r'ESP\+?(0x[0-9a-f]+)?', inner)
    if m2:
        off = int(m2.group(1), 16) if m2.group(1) else 0
        return ('esp', esp + off)
    if re.fullmatch(r'0x[0-9a-f]+', inner):
        return ('g', inner)
    return ('r', inner)


def load(op):
    a = addr_of(op)
    if a[0] == 'esp':
        return mem.get(a[1], f'S{a[1]:+#x}')
    if a[0] == 'g':
        return f'G{a[1][2:]}'
    r = a[1]
    for k, v in regs.items():
        r = r.replace(k, v)
    return f'[{r}]'


def store(op, v):
    a = addr_of(op)
    if a[0] == 'esp':
        mem[a[1]] = v
        print(f'   S{a[1]:+#x} := {v}')
    else:
        r = a[1]
        for k, val in regs.items():
            r = r.replace(k, val)
        print(f'   [{r}] := {v}')


def sti(op):
    m = re.fullmatch(r'ST(\d)', op)
    return int(m.group(1)) if m else None


i = idx[start]
while i < len(lines) and lines[i][0] < end:
    a, ins, by = lines[i]
    i += 1
    parts = ins.split(None, 1)
    mn = parts[0]
    ops = [o.strip() for o in parts[1].split(',')] if len(parts) > 1 else []
    print(f'{a:08x} {ins:40s} | st={[p(x) for x in st[:4]]}')
    if mn in ('FLD',):
        o = ops[0]
        if sti(o) is not None:
            push(S(sti(o)))
        else:
            push(load(o))
    elif mn == 'FILD':
        push('int' + p(load(ops[0])))
    elif mn == 'FLDZ':
        push('0')
    elif mn == 'FLD1':
        push('1')
    elif mn in ('FST', 'FSTP'):
        o = ops[0]
        if sti(o) is not None:
            st[sti(o)] = S(0)
        else:
            store(o, S(0))
        if mn == 'FSTP':
            pop()
    elif len(by) == 2 and by[0] in (0xD8, 0xDC, 0xDE) and by[1] >= 0xC0 and ((by[1] >> 3) & 7) not in (2, 3):
        j = by[1] & 7
        kind = (by[1] >> 3) & 7  # 0 add 1 mul 4 sub/subr 5 .. 6 div 7 ..
        def f(x, y, o):
            return f'{p(x)} {o} {p(y)}'
        if by[0] == 0xD8:
            o = {0: ('+', 0), 1: ('*', 0), 4: ('-', 0), 5: ('-', 1), 6: ('/', 0), 7: ('/', 1)}[kind]
            st[0] = f(S(0), S(j), o[0]) if not o[1] else f(S(j), S(0), o[0])
        else:
            o = {0: ('+', 0), 1: ('*', 0), 4: ('-', 1), 5: ('-', 0), 6: ('/', 1), 7: ('/', 0)}[kind]
            st[j] = f(S(j), S(0), o[0]) if not o[1] else f(S(0), S(j), o[0])
            if by[0] == 0xDE:
                pop()
    elif mn in ('FADD', 'FSUB', 'FMUL', 'FDIV', 'FSUBR', 'FDIVR', 'FADDP', 'FSUBP', 'FMULP', 'FDIVP', 'FSUBRP', 'FDIVRP'):
        base = mn.rstrip('P') if mn.endswith('P') and mn not in ('FSUBP',) else mn
        if mn == 'FSUBP':
            base = 'FSUB'
        popit = mn.endswith('P')
        sym = {'FADD': '+', 'FSUB': '-', 'FMUL': '*', 'FDIV': '/', 'FSUBR': 'r-', 'FDIVR': 'r/'}[base]

        def op2(x, y):  # dest op src
            if sym == 'r-':
                return f'{p(y)} - {p(x)}'
            if sym == 'r/':
                return f'{p(y)} / {p(x)}'
            return f'{p(x)} {sym} {p(y)}'
        if not ops:
            # FADDP with no operand = ST1 = ST1 op ST0, pop
            st[1] = op2(S(1), S(0))
            pop()
        elif len(ops) == 1 and sti(ops[0]) is None:
            st[0] = op2(S(0), load(ops[0]))
        elif len(ops) == 1:
            j = sti(ops[0])
            if popit:
                st[j] = op2(S(j), S(0))
                pop()
            else:
                # "FMUL ST1" (DC C9) = ST1 := ST1 op ST0
                st[j] = op2(S(j), S(0))
        else:
            d, s_ = sti(ops[0]), sti(ops[1])
            st[d] = op2(S(d), S(s_))
            if popit:
                pop()
    elif mn == 'FXCH':
        j = sti(ops[0]) if ops else 1
        st[0], st[j] = S(j), S(0)
    elif mn == 'FCHS':
        st[0] = f'-{p(S(0))}'
    elif mn == 'FABS':
        st[0] = f'abs{p(S(0))}'
    elif mn == 'FSQRT':
        st[0] = f'sqrt{p(S(0))}'
    elif mn == 'FPATAN':
        y, x = S(1), S(0)
        pop()
        st[0] = f'atan2({y}, {x})'
    elif mn in ('FCOM', 'FCOMP', 'FCOMPP', 'FUCOM', 'FUCOMP', 'FUCOMPP'):
        o = ops[0] if ops else 'ST1'
        other = S(sti(o)) if sti(o) is not None else load(o)
        print(f'      CMP {S(0)} vs {other}')
        n = 2 if mn.endswith('PP') else (1 if mn.endswith('P') else 0)
        for _ in range(n):
            pop()
    elif mn == 'PUSH':
        esp -= 4
        o = ops[0]
        if o.startswith('0x') or o.isdigit():
            mem[esp] = o
        else:
            mem[esp] = regs.get(o, o)
    elif mn == 'POP':
        esp += 4
    elif mn == 'ADD' and ops[0] == 'ESP':
        esp += int(ops[1], 16)
    elif mn == 'SUB' and ops[0] == 'ESP':
        esp -= int(ops[1], 16)
    elif mn == 'LEA':
        a2 = addr_of(ops[1])
        regs[ops[0]] = f'&S{a2[1]:+#x}' if a2[0] == 'esp' else a2[1]
    elif mn == 'MOV' and ops[0] in ('EAX', 'ECX', 'EDX', 'EBX', 'ESI', 'EDI', 'EBP'):
        src = ops[1]
        if '[' in src:
            a2 = addr_of(src)
            regs[ops[0]] = f'*S{a2[1]:+#x}' if a2[0] == 'esp' else f'*{a2[1]}'
        else:
            regs[ops[0]] = regs.get(src, src)
    elif mn == 'CALL':
        args = [mem.get(esp + 4 * k, '?') for k in range(4)]
        print(f'      CALL {ops[0]} args(esp..)={args} ecx={regs.get("ECX")} st0={S(0)}')
        if ops[0] in ('0x00fdc4e0', '0x00ddba30', '0x00fddce0', '0x00ddbaa0'):
            if st and ops[0] == '0x00fdc4e0':
                st[0] = f'{ops[0][-6:]}({S(0)})'
            if ops[0] in ('0x00ddba30', '0x00ddbaa0', '0x00fddce0'):
                push(f'{ops[0][-6:]}({args[0]})')
        elif ops[0] in ('0x00a958c0', '0x00e049b0'):
            push(f'ret_{ops[0][-6:]}')
        regs['EAX'] = f'ret_{ops[0][-6:]}'
        esp += CLEAN.get(ops[0], 0) + EXTRA.get(a, 0)
    elif mn.startswith('J'):
        tgt = int(ops[0], 16) if ops and ops[0].startswith('0x') else None
        take = over.get(a)
        if mn == 'JMP' or take == 'taken':
            if tgt in idx:
                i = idx[tgt]
            print(f'      -> jump {tgt:#x}')
    # others ignored
print('final st', st, 'esp', esp)
