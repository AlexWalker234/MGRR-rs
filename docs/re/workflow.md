# RE workflow scripts (token-saving)

Owner direction (2026-10-07): automate the repetitive parts of decompiling and keep
tool output compact. Every agent uses these; add to them when a step repeats.

## Ghidra queries

`/c/Users/Alex/MGRR-ghidra/q.sh out.txt CMD...` runs one headless pass of
`scripts/Dump.java` (30–60 s; batch every command you need into one call). Per-agent
project copies: `GHP=/c/Users/Alex/MGRR-ghidra-<topic> qp.sh ...`.

| Command | Output |
|---|---|
| `K:<file>` | **compact decompile** of every address in the file (one per line) + the values of the `DAT_` globals each names (`//@c addr f32 f64 i32`). Feed to `gd.py`. |
| `D:<file>` | plain decompile of a list |
| `d:addr` / `F:lo:hi` | decompile one / a range |
| `x:addr` `p:callee:lo:hi` | xrefs / call sites |
| `l:addr` / `L:addr:n` | listing / listing with instruction bytes (for the x87 tracer) |
| `b:addr:n` | words as hex + float (the exe on disk is encrypted: read data here) |
| `s:` `g:lo:hi:regex` `y:` `V:` `R:` `C:` `r:` | strings, instruction search, symbols, vftables, reachability, catalogue, rename |

Write every dump to a file and read it by range (`grep -n ADDR`, `sed -n a,bp`) after
`gd.py -o`; never print a whole dump (owner, 2026-10-12: token budget).

Python can't open msys `/tmp` paths: write outputs under `/c/Users/...` or `re/`.

## Post-processing (in `tools/re/`)

- `gd.py dump.txt [-o out]` — shrinks `K:` output: no local declarations / warnings /
  blank lines, short float constants inlined (f32 first, else f64; int-like words and
  `&DAT_` operands keep their names), `(float10)`-style casts dropped, the RTTI-cast
  blocks (`FUN_00dd6d80` / `FUN_00dd6c90`) collapsed to `v = cast(p)`. ~30–40 % fewer
  tokens per function. Typical loop:
  `printf '%s\n' 00BE4030 00BF89B0 > /c/Users/Alex/MGRR-ghidra/k.txt; q.sh /c/Users/Alex/MGRR-ghidra/k_out.txt K:C:/Users/Alex/MGRR-ghidra/k.txt; python tools/re/gd.py /c/Users/Alex/MGRR-ghidra/k_out.txt`
- `x87sym.py listing.txt start end [addr=taken|popN]` — symbolic x87 tracer over an `L:`
  listing; decodes `FMUL ST1`-style operands by their bytes (Ghidra prints D8 C9 and
  DC C9 the same). Prints every float store as an expression.
- `tsv.py` — `docs/re/r00_functions.tsv` without opening it: `set STATUS "AREA" ADDR..`,
  `file STATUS "AREA" list.txt`, `get ADDR..`, `stats [area-regex]`, `todo LO HI [N]`.
  Keeps the file sorted.
- `check.sh [merge BRANCH] [fast]` — merge a branch, release build, lib tests; prints
  only errors and the test summary. Merge conflicts in the TSV (`tsv_merge.py`) and in
  appended `.md` sections (`keep_both.py FILE`: keeps both sides) resolve themselves;
  code conflicts stop it.
- `../publish-build.ps1 -Notes ".."` — release build + GitHub prerelease.

Rules stay: decompiler output is a reference only (CLAUDE.md §1.2), exe-only behaviour
with inferred items marked, `MGRR_MUTE=1` and `timeout` on every game run.

## Status `documented` (2026-10-07)

Owner direction: decompile first, implement later. A function that is fully read and
described in `docs/re/*.md` (behaviour, constants, callers, data layout) but not yet
ported gets `tsv.py set documented "<area>" ADDR..`. It sits between `not started` and
`partial`; porting turns it into `partial` / `translated`.

## Running the game in tests (2026-10-12)

A helper's ad-hoc `taskkill /IM mgrr.exe` closed other agents' games during parallel runs.
Run test instances with `tools/run_game.sh SECONDS ARGS..` (muted, stops only its own PID
after SECONDS) or with `--seconds N` headless captures; never close the game by image name
(`taskkill /IM`, `Stop-Process -Name`, `pkill mgrr`). The repo's own code and scripts never
did (checked 2026-10-12: only `playtest.sh`, which waits for each run to exit).
