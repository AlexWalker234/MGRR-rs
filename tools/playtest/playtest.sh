#!/usr/bin/env bash
# Playtests of a build: every scenario below runs headless with `--playtest`
# (crate::playtest) and a small recording, then the reports, the log's
# warnings and contact sheets land in re/playtest/<label>/ and a summary is
# printed. Run before every release:
#   source ../env.sh; cargo build --release -p mgrr-game -j 8
#   tools/playtest/playtest.sh [label] [scenario-filter]
set -u
cd "$(dirname "$0")/../.."
label=${1:-$(git rev-parse --short HEAD)}
filter=${2:-}
exe=target/release/mgrr.exe
export MGRR_MUTE=1  # test runs stay silent (Alex)
out=re/playtest/$label
mkdir -p "$out"
ex=crates/mgrr-game/examples
idle=tools/playtest/idle.input

# name | seconds | input script ("fuzz:SEED" = tools/playtest/fuzz.py) | extra args
scenarios=(
  "pa10_idle|60|$idle|--stage pa10"
  "pa10_fuzz1|90|fuzz:1|--stage pa10"
  "pa10_fuzz2|90|fuzz:2|--stage pa10 --difficulty hard"
  "pa10_revengeance_idle|45|$idle|--stage pa10 --difficulty revengeance"
  "pa10_enemies|25|$ex/pa10_enemies.input|--stage pa10"
  "pa10_blade|20|$ex/pa10_blade.input|--stage pa10"
  "pa10_road|40|$ex/pa10_radio_road.input|--stage pa10:road_start"
  "pa10_road_fuzz|90|fuzz:3|--stage pa10:road_start"
  "pa10_13b|30|$ex/pa10_13b.input|--stage pa10"
  "ray_fight|50|$ex/pa15_ray_fight.input|--stage pa15:btl_ray01+btl_ray02_1_start+btl_ray02_2"
  "ray_idle|60|$idle|--stage pa15:btl_ray01+btl_ray02_1_start+btl_ray02_2"
  "ray_fuzz|90|fuzz:4|--stage pa15:btl_ray01+btl_ray02_1_start+btl_ray02_2"
  "ray_roof|25|$ex/pa15_ray_roof.input|--stage pa15:btl_ray01+btl_ray02_1_start --boss-start stream"
  "sam_idle|60|$idle|--stage pa50:btl_sam"
  "sam_fight|40|re/sam/fight.input|--stage pa50:btl_sam"
  "sam_fuzz1|90|fuzz:5|--stage pa50:btl_sam"
  "sam_fuzz2|90|fuzz:6|--stage pa50:btl_sam --difficulty very-hard"
  "sam2_fuzz|60|fuzz:7|--stage pa50:btl_sam_2"
  "sam_duel_fuzz|60|fuzz:8|--stage pa50:btl_sam_2_end"
  "newgame|40|$idle|--title --movie 0 --stage pa10 --title-seconds 3 --press-at 1.0 --skip-at 5"
)

for sc in "${scenarios[@]}"; do
  IFS='|' read -r name secs input args <<<"$sc"
  [[ -n "$filter" && "$name" != *$filter* ]] && continue
  if [[ $input == fuzz:* ]]; then
    python tools/playtest/fuzz.py "${input#fuzz:}" "$secs" > "$out/$name.input"
    input=$out/$name.input
  fi
  [[ -f $input ]] || { echo "$name: no input $input"; continue; }
  t0=$(date +%s)
  # shellcheck disable=SC2086
  $exe $args --input-script "$input" --no-sound --playtest "$out/$name.txt" \
    --record "$out/$name.mp4" --seconds "$secs" --width 480 --height 270 --msaa 1 \
    > "$out/$name.log" 2>&1
  code=$?
  wall=$(( $(date +%s) - t0 ))
  echo "exit_code: $code" >> "$out/$name.txt"
  echo "wall_seconds: $wall" >> "$out/$name.txt"
  # Contact sheet: one frame per 3 s.
  ffmpeg -loglevel error -y -i "$out/$name.mp4" -vf "fps=1/3,scale=240:-1,tile=6x5" -frames:v 1 "$out/${name}_sheet.png" 2>/dev/null
  echo "== $name (exit $code, ${wall}s)"
done

# Frame rate: windowed (real time, vsync as the game runs it), 1600x900.
perf=(
  "perf_pa10|60|fuzz:11|--stage pa10"
  "perf_ray|60|fuzz:12|--stage pa15:btl_ray01+btl_ray02_1_start+btl_ray02_2"
  "perf_sam|60|fuzz:13|--stage pa50:btl_sam"
)
for sc in "${perf[@]}"; do
  IFS='|' read -r name secs input args <<<"$sc"
  [[ -n "$filter" && "$name" != *$filter* ]] && continue
  python tools/playtest/fuzz.py "${input#fuzz:}" "$secs" > "$out/$name.input"
  # shellcheck disable=SC2086
  $exe $args --input-script "$out/$name.input" --no-sound --playtest "$out/$name.txt" --exit-after "$secs" \
    > "$out/$name.log" 2>&1
  echo "exit_code: $?" >> "$out/$name.txt"
  echo "== $name"
done

python tools/playtest/summary.py "$out"
