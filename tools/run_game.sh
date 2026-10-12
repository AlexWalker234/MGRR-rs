#!/usr/bin/env bash
# Runs one test instance of the game and closes only that instance.
#   tools/run_game.sh SECONDS [mgrr.exe args...]
# Muted (MGRR_MUTE=1); after SECONDS of wall time the process is stopped by its own PID.
# Never close test games by image name (`taskkill /IM mgrr.exe`, `Stop-Process -Name`):
# parallel agents run their own mgrr.exe from other worktrees, and a name kill ends theirs.
set -u
secs=$1; shift
cd "$(dirname "$0")/.."
exe=${MGRR_EXE:-target/release/mgrr.exe}
export MGRR_MUTE=1
"$exe" "$@" &
pid=$!
for ((i = 0; i < secs * 10; i++)); do
  kill -0 "$pid" 2>/dev/null || { wait "$pid"; exit $?; }
  sleep 0.1
done
winpid=$(cat /proc/$pid/winpid 2>/dev/null)
kill "$pid" 2>/dev/null
[ -n "$winpid" ] && taskkill //PID "$winpid" //F >/dev/null 2>&1
wait "$pid" 2>/dev/null
echo "run_game: stopped pid $pid after ${secs}s"
exit 124
