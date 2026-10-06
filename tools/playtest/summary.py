"""Summary of a playtest run (`tools/playtest/playtest.sh`): per scenario the
report's numbers and flagged events, plus the distinct warnings / errors /
panics of its log (missing files, motions, effects)."""
import collections
import pathlib
import re
import sys

d = pathlib.Path(sys.argv[1])
FLAGS = ("BIG_HIT", "INSTANT_KILL", "STUN_LOCK", "ENEMY_FELL", "ENEMY_STUCK", "raiden_fell", "not_finite")
warn_all = collections.Counter()
lines = []
for rep in sorted(d.glob("*.txt")):
    name = rep.stem
    kv, events = {}, []
    mode = None
    for ln in rep.read_text(errors="replace").splitlines():
        if ln == "events:":
            mode = "e"
        elif ln == "acts:":
            mode = "a"
        elif ln.startswith("  ") and mode == "e":
            events.append(ln.strip())
        elif ": " in ln and not ln.startswith("  "):
            k, v = ln.split(": ", 1)
            kv[k] = v
            mode = None
    log = d / f"{name}.log"
    warns = collections.Counter()
    panic = []
    if log.exists():
        for ln in log.read_text(errors="replace").splitlines():
            ln = re.sub(r"\x1b\[[0-9;]*m", "", ln)
            if "panicked" in ln:
                panic.append(ln.strip())
            m = re.search(r"\b(WARN|ERROR)\b\s+(\S+:\s*)?(.*)", ln)
            if m:
                msg = re.sub(r"\d+(\.\d+)?", "N", m.group(3))[:160]
                warns[f"{m.group(1)} {msg}"] += 1
    warn_all.update({k: 1 for k in warns})
    flagged = [e for e in events if any(f in e for f in FLAGS)]
    lines.append(
        f"## {name}: exit {kv.get('exit_code', '?')}, {kv.get('stage_seconds', '?')} s, hits {kv.get('hits_taken', '?')}, "
        f"min hp {kv.get('min_hp', '?')}, deaths {kv.get('deaths', '?')}, longest out of control {kv.get('longest_out_of_control', '?')}, "
        f"enemies down {kv.get('enemies_down', '?')}/{kv.get('enemies_seen', '?')}, tick p99 {kv.get('tick_ms_p99', '?')} ms "
        f"max {kv.get('tick_ms_max', '?')} ms ({kv.get('ticks_over_16ms', '?')} over 16 ms)"
        + (
            f", FRAMES p50 {kv.get('frame_ms_p50')} p99 {kv.get('frame_ms_p99')} max {kv.get('frame_ms_max')} ms "
            f"({kv.get('frames_over_33ms')} over 33 ms)"
            if name.startswith("perf_")
            else ""
        )
    )
    for p in panic[:3]:
        lines.append(f"   PANIC {p}")
    for e in flagged[:12]:
        lines.append(f"   {e}")
    for w, n in warns.most_common(8):
        lines.append(f"   {n:4}x {w}")
lines.append("\n## warnings across scenarios (scenario count)")
for w, n in warn_all.most_common(40):
    lines.append(f"   {n:3} {w}")
text = "\n".join(lines)
(d / "summary.md").write_text(text, encoding="utf-8")
print(text)
