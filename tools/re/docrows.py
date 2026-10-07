#!/usr/bin/env python3
"""Turn short per-function notes into docs/re rows and TSV statuses (decompile-first passes).

Notes file format (UTF-8):

    # comment
    ## Section title            -> a markdown section; also the TSV area of its rows
    ADDR | name | what it does [| status]
    > free text                 -> a paragraph under the section (behaviour summaries)

Status defaults to `documented`; give `not R-00`, `middleware`, ... to override.
Optional catalogue (`C:` output of scripts/Dump.java, tab separated: addr, bytes, calls,
owners, strings) adds each function's size and owning vtable slot.

    docrows.py NOTES OUT.md [--cat cat_out.txt] [--no-tsv]

Rows are appended to OUT.md; `tools/re/tsv.py set` is run per section and status.
"""
import os
import subprocess
import sys


def load_cat(path):
    cat = {}
    if not path:
        return cat
    for line in open(path, encoding='utf-8', errors='replace'):
        p = line.rstrip('\n').split('\t')
        if len(p) < 4 or line.startswith('===='):
            continue
        owners = p[3].split(' ')
        own = ' '.join(owners[:2]) + (' …' if len(owners) > 2 else '')
        cat[p[0].lower().lstrip('0x').rjust(8, '0')] = (p[1], own)
    return cat


def main():
    args = sys.argv[1:]
    cat_path = None
    tsv = True
    if '--cat' in args:
        i = args.index('--cat')
        cat_path = args[i + 1]
        del args[i:i + 2]
    if '--no-tsv' in args:
        args.remove('--no-tsv')
        tsv = False
    notes, out = args
    cat = load_cat(cat_path)
    md = []
    sets = {}  # (status, area) -> [addr]
    section = 'unsorted'
    table_open = False
    for raw in open(notes, encoding='utf-8'):
        line = raw.rstrip('\n')
        if not line.strip() or line.startswith('# '):
            continue
        if line.startswith('## '):
            section = line[3:].strip()
            md.append(f'\n### {section}\n')
            table_open = False
            continue
        if line.startswith('>'):
            md.append(line[1:].strip() + '\n')
            table_open = False
            continue
        parts = [p.strip() for p in line.split('|')]
        if len(parts) < 3:
            print('bad line:', line, file=sys.stderr)
            continue
        addr = parts[0].lower().replace('0x', '').rjust(8, '0')
        name, desc = parts[1], parts[2]
        status = parts[3] if len(parts) > 3 and parts[3] else 'documented'
        size, own = cat.get(addr, ('', ''))
        if not table_open:
            md.append('\n| Address | Name | Bytes | Owner (vtable slot) | What it does | Status |\n|---|---|---|---|---|---|\n')
            table_open = True
        md.append(f'| `0x{addr.upper()}` | {name} | {size} | {own} | {desc} | {status} |\n')
        sets.setdefault((status, section), []).append('0x' + addr.upper())
    with open(out, 'a', encoding='utf-8', newline='\n') as f:
        f.write(''.join(md))
    if tsv:
        here = os.path.dirname(os.path.abspath(__file__))
        for (status, area), addrs in sets.items():
            for i in range(0, len(addrs), 200):
                subprocess.run([sys.executable, os.path.join(here, 'tsv.py'), 'set', status, area] + addrs[i:i + 200], check=True)
    print(f'{sum(len(v) for v in sets.values())} rows')


if __name__ == '__main__':
    main()
