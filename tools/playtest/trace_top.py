#!/usr/bin/env python3
"""Streaming summary of a Bevy Chrome trace (`--features bevy/trace_chrome`):
per span name the total, count, mean and max duration in ms, plus the spans
that were longest anywhere (stalls).
  python tools/playtest/trace_top.py trace.json [--frames SPAN] [--top N] [--stalls MS]
--frames names the span counted as one frame (default `Render`: the render
schedule); totals are also printed per frame."""
import json, sys, argparse, collections

ap = argparse.ArgumentParser()
ap.add_argument("trace")
ap.add_argument("--frames", default="Render")
ap.add_argument("--top", type=int, default=30)
ap.add_argument("--stalls", type=float, default=100.0)
ap.add_argument("--top-stalls", type=int, default=15)
a = ap.parse_args()

stacks = collections.defaultdict(list)
tot = collections.defaultdict(float)
cnt = collections.defaultdict(int)
mx = collections.defaultdict(float)
stalls = []
with open(a.trace, "r", encoding="utf8", errors="replace") as f:
    for line in f:
        line = line.strip().rstrip(",")
        if not line.startswith("{"):
            continue
        try:
            e = json.loads(line)
        except ValueError:
            continue
        ph = e.get("ph")
        if ph == "B":
            stacks[e["tid"]].append((e["name"], e["ts"]))
        elif ph == "E":
            st = stacks[e["tid"]]
            if not st:
                continue
            name, t0 = st.pop()
            d = (e["ts"] - t0) / 1000.0
            tot[name] += d
            cnt[name] += 1
            if d > mx[name]:
                mx[name] = d
            if d >= a.stalls:
                stalls.append((d, name, t0 / 1e6))
        elif ph == "X":
            d = e.get("dur", 0) / 1000.0
            name = e["name"]
            tot[name] += d
            cnt[name] += 1
            mx[name] = max(mx[name], d)
frames = max(cnt.get(a.frames, 0), 1)
print(f"frames ({a.frames}): {frames}")
print(f"{'span':60s} {'total/frame':>11s} {'mean':>8s} {'max':>8s} {'n':>7s}")
for name, t in sorted(tot.items(), key=lambda kv: -kv[1])[: a.top]:
    print(f"{name[:60]:60s} {t / frames:11.3f} {t / cnt[name]:8.3f} {mx[name]:8.1f} {cnt[name]:7d}")
print("stalls:")
for d, name, t in sorted(stalls, reverse=True)[: a.top_stalls]:
    print(f"  {d:8.1f} ms  {name}  at {t:.2f} s")
