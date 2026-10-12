# Token usage audit

`python tools/usage/report.py [--days N] [--match mgrr] [--top 15] [--out file.md]`

Reads Claude Code's own transcripts on this PC (`~/.claude/projects/*MGRR*/`, helper
agents under `<session>/subagents/`) and prints, for the period:

- totals per day and per model (fresh input, cache write, cache read, output),
- the sessions / helper agents that used the most, with their peak context (should stay
  under the 400K cap set in `.claude/settings.json`),
- tokens per tool (≈ chars / 4) and the biggest single tool results with their target
  (file, command, query), which is where trimming pays off.

Nothing is sent anywhere. `--match ""` covers every project folder (worktrees have their
own folder names; the default `mgrr` matches all of `MGRR-rs*`).

The owner sees the numbers through the rewrite thread: run it at each build
(`--days 1`) and put the total line, the top 3 sessions and the top 5 results in the
build post; post the full table when asked.
