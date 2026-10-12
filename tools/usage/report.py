#!/usr/bin/env python3
"""Token usage audit from Claude Code's local transcripts (owner, 2026-10-12).

Reads ~/.claude/projects/<project>/*.jsonl (main sessions) and
<project>/<session>/subagents/*.jsonl (helper agents), and prints where tokens went:
per day, per model, per session / agent, per tool, and the biggest tool results.
Read-only; the transcript format is Claude Code's internal one, so unknown lines are
skipped. Token counts are the API's; "tool result tokens" are chars / 4 (estimate).

  python tools/usage/report.py                 # last 24 h, projects matching "mgrr" or "metal-gear-rising"
  python tools/usage/report.py --days 7 --match "" --top 25 --out usage.md
"""
import argparse, glob, json, os, sys
from collections import defaultdict
from datetime import datetime, timedelta, timezone

def ts(s):
    try:
        return datetime.fromisoformat(s.replace('Z', '+00:00'))
    except Exception:
        return None

def short(s, n=70):
    s = ' '.join(str(s).split())
    return s if len(s) <= n else s[:n - 1] + '…'

def tool_target(name, inp):
    if not isinstance(inp, dict):
        return ''
    for k in ('file_path', 'path', 'pattern', 'command', 'query', 'url', 'description', 'prompt'):
        if k in inp:
            return short(inp[k])
    return short(json.dumps(inp))

def result_len(c):
    if isinstance(c, str):
        return len(c)
    if isinstance(c, list):
        n = 0
        for x in c:
            if isinstance(x, dict):
                if x.get('type') == 'text':
                    n += len(x.get('text', ''))
                elif x.get('type') == 'image':
                    n += 6000  # ~1.5K tokens per image (estimate)
                else:
                    n += len(json.dumps(x))
        return n
    return len(json.dumps(c)) if c is not None else 0

def k(n):
    return f'{n/1e6:.2f}M' if n >= 1e6 else f'{n/1e3:.1f}K' if n >= 1e3 else str(int(n))

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--days', type=float, default=1)
    ap.add_argument('--match', default='mgrr|metal-gear-rising', help='substrings of the project dir, |-separated (case-insensitive)')
    ap.add_argument('--root', default=os.path.expanduser('~/.claude/projects'))
    ap.add_argument('--top', type=int, default=15)
    ap.add_argument('--out')
    a = ap.parse_args()
    since = datetime.now(timezone.utc) - timedelta(days=a.days)

    files = []
    for p in glob.glob(os.path.join(a.root, '*')):
        if a.match and not any(m in os.path.basename(p).lower() for m in a.match.lower().split('|')):
            continue
        files += [(f, None) for f in glob.glob(os.path.join(p, '*.jsonl'))]
        files += [(f, 'sub') for f in glob.glob(os.path.join(p, '*', 'subagents', '*.jsonl'))]

    seen = set()
    U = ('input_tokens', 'cache_creation_input_tokens', 'cache_read_input_tokens', 'output_tokens')
    by_day = defaultdict(lambda: defaultdict(int))
    by_model = defaultdict(lambda: defaultdict(int))
    by_sess = defaultdict(lambda: defaultdict(int))
    sess_info = {}
    tool_cnt = defaultdict(int); tool_chars = defaultdict(int)
    biggest = []
    for f, kind in files:
        uses = {}
        sid = os.path.basename(f)[:-6]
        key = ('agent ' + sid.replace('agent-', '')[:10]) if kind else ('session ' + sid[:10])
        try:
            fh = open(f, encoding='utf-8', errors='replace')
        except OSError:
            continue
        with fh:
            for line in fh:
                try:
                    e = json.loads(line)
                except Exception:
                    continue
                t = ts(e.get('timestamp', ''))
                if not t or t < since:
                    continue
                m = e.get('message') or {}
                if e.get('type') == 'assistant' and isinstance(m, dict):
                    for c in m.get('content') or []:
                        if isinstance(c, dict) and c.get('type') == 'tool_use':
                            uses[c.get('id')] = (c.get('name'), c.get('input'))
                    u = m.get('usage')
                    mid = (m.get('id'), e.get('requestId'))
                    if not u or mid in seen:
                        continue
                    seen.add(mid)
                    day = t.astimezone().strftime('%Y-%m-%d')
                    model = m.get('model', '?')
                    ctx = sum(u.get(x, 0) or 0 for x in U[:3])
                    for x in U:
                        v = u.get(x, 0) or 0
                        by_day[day][x] += v; by_model[model][x] += v; by_sess[key][x] += v
                    by_sess[key]['calls'] += 1
                    by_sess[key]['peak'] = max(by_sess[key]['peak'], ctx)
                    si = sess_info.setdefault(key, [t, t, model])
                    si[0] = min(si[0], t); si[1] = max(si[1], t)
                elif e.get('type') == 'user' and isinstance(m, dict) and isinstance(m.get('content'), list):
                    for c in m['content']:
                        if isinstance(c, dict) and c.get('type') == 'tool_result':
                            name, inp = uses.get(c.get('tool_use_id'), ('?', None))
                            n = result_len(c.get('content'))
                            tool_cnt[name] += 1; tool_chars[name] += n
                            biggest.append((n, name, tool_target(name, inp), key))

    out = []
    w = out.append
    tot = defaultdict(int)
    for d in by_day.values():
        for x, v in d.items():
            tot[x] += v
    w(f'# Token usage, last {a.days:g} day(s) ({len(by_sess)} sessions/agents)\n')
    w('Columns: fresh input / cache write / cache read / output. Cache reads are the whole')
    w('context re-sent each call; output and cache writes are the expensive parts.\n')
    def row(label, d):
        return f'| {label} | {k(d["input_tokens"])} | {k(d["cache_creation_input_tokens"])} | {k(d["cache_read_input_tokens"])} | {k(d["output_tokens"])} |'
    hdr = '| | input | cache write | cache read | output |\n|---|---|---|---|---|'
    w('## Total\n'); w(hdr); w(row('all', tot)); w('')
    w('## Per day\n'); w(hdr)
    for d in sorted(by_day): w(row(d, by_day[d]))
    w('\n## Per model\n'); w(hdr)
    for mo in sorted(by_model, key=lambda x: -by_model[x]['output_tokens']): w(row(mo, by_model[mo]))
    w(f'\n## Top {a.top} sessions / agents (by cache write + output)\n')
    w('| session | model | calls | peak context | cache write | cache read | output |\n|---|---|---|---|---|---|---|')
    order = sorted(by_sess, key=lambda s: -(by_sess[s]['cache_creation_input_tokens'] + by_sess[s]['output_tokens']))
    for s in order[:a.top]:
        d = by_sess[s]
        w(f'| {s} | {sess_info[s][2]} | {d["calls"]} | {k(d["peak"])} | {k(d["cache_creation_input_tokens"])} | {k(d["cache_read_input_tokens"])} | {k(d["output_tokens"])} |')
    w('\n## Tool results (≈ tokens = chars / 4)\n')
    w('| tool | calls | ≈ tokens | ≈ per call |\n|---|---|---|---|')
    for t in sorted(tool_chars, key=lambda x: -tool_chars[x])[:a.top]:
        w(f'| {t} | {tool_cnt[t]} | {k(tool_chars[t]/4)} | {k(tool_chars[t]/4/max(1,tool_cnt[t]))} |')
    w(f'\n## {a.top} biggest single tool results\n')
    w('| ≈ tokens | tool | target | where |\n|---|---|---|---|')
    for n, name, tgt, s in sorted(biggest, reverse=True)[:a.top]:
        w(f'| {k(n/4)} | {name} | `{tgt.replace("|", "/").replace("`", "")}` | {s} |')
    text = '\n'.join(out) + '\n'
    if a.out:
        open(a.out, 'w', encoding='utf-8').write(text)
    sys.stdout.reconfigure(encoding='utf-8', errors='replace')
    print(text)

if __name__ == '__main__':
    main()
