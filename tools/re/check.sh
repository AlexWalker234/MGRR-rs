#!/bin/bash
# Quiet build + test of the game crate: prints only errors / warnings in new code and the
# test summary, so a check costs a few lines of output instead of pages.
#   tools/re/check.sh            build (release) + lib tests
#   tools/re/check.sh merge BR   merge branch BR into the current branch first (stops on conflicts)
#   tools/re/check.sh fast       lib tests only (dev profile)
set -u
cd "$(dirname "$0")/../.."
. ../env.sh 2>/dev/null || true
if [ "${1:-}" = merge ]; then
  if ! git merge --no-edit "$2" >/tmp/mgrr_merge.log 2>&1; then
    # Docs conflicts resolve themselves: the TSV keeps the more advanced status per
    # row, appended .md sections keep both sides. Code conflicts stop the merge.
    for f in $(git diff --name-only --diff-filter=U); do
      case "$f" in
        *r00_functions.tsv) python tools/re/tsv_merge.py ;;
        *.md) python tools/re/keep_both.py "$f" ;;
        *) echo "CONFLICT (code) $f"; exit 1 ;;
      esac
      git add "$f"
    done
    git commit -q --no-edit || { grep -E "CONFLICT|error" /tmp/mgrr_merge.log; exit 1; }
  fi
  echo "merged $2"
  shift 2
fi
if [ "${1:-}" != fast ]; then
  cargo build --release -p mgrr-game -j 8 2>&1 | grep -E "^(error|warning: unused)|^ *--> " | head -40
  [ "${PIPESTATUS[0]}" -eq 0 ] || { echo "BUILD FAILED"; exit 1; }
  echo "build ok"
fi
cargo test -p mgrr-game --lib -j 8 2>&1 | grep -E "^test result|FAILED|panicked|^error" | head -30
