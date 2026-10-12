# §8. Progress capture  (moved out of CLAUDE.md)

After each main merge (end of a subsystem, or a visible milestone):
- `progress/YYYY-MM-DD_NN_<subsystem>.png` — screenshot from the viewer/game
  (`mgrr-viewer --screenshot <path>` once the viewer exists).
- `progress/YYYY-MM-DD_NN_<subsystem>.mp4` — 10–20 s recording. The viewer writes
  frames to a temp folder and encodes with
  `ffmpeg -framerate 60 -i frame_%05d.png -c:v libx264 -pix_fmt yuv420p out.mp4`.
- Look at the screenshot yourself (Read tool) to check it shows what you expect before
  calling the milestone done.

Exact commands (from the repo root, release build; Raiden front 3/4 + 10 s turntable):
```powershell
cargo build --release -p mgrr-viewer
.\target\release\mgrr-viewer.exe pl/pl0100.dat --screenshot progress\2026-10-03_01_models-rendering.png
.\target\release\mgrr-viewer.exe pl/pl0100.dat --record progress\2026-10-03_01_models-rendering.mp4 --seconds 10
.\target\release\mgrr-viewer.exe wp/wp1000.dat --screenshot progress\2026-10-03_01_extra.png --yaw 60 --pitch 20
# Animation milestone: idle 4 s, cross-fade into the ninja-run loop; 60 deg orbit
.\target\release\mgrr-viewer.exe pl/pl0100.dat --anim pl0010_0000,pl0010_0021 --anim-dat pl/pl0010.dat --anim-seconds 4 --anim-time 4.45 --yaw 60 --screenshot progress\2026-10-03_02_animation.png
.\target\release\mgrr-viewer.exe pl/pl0100.dat --anim pl0010_0000,pl0010_0021 --anim-dat pl/pl0010.dat --anim-seconds 4 --yaw 20 --record progress\2026-10-03_02_animation.mp4 --seconds 10
# Stages milestone: R-00 (pa10), over-the-shoulder still + 15 s default fly-through
.\target\release\mgrr-viewer.exe --stage pa10 --screenshot progress\2026-10-03_03_stages.png --camera-path "0:-1.6,2.0,-3.5:0,1.4,8" --anim-time 1.0
.\target\release\mgrr-viewer.exe --stage pa10 --record progress\2026-10-03_03_stages.mp4 --seconds 15
# Particles milestone: attack chain with sword trail, sea, explosions (core:333)
$anim="pl0010_0000:0.8,pl0010_2100:1.77,pl0010_2101:1.6,pl0010_2120:1.5,pl0010_2121:1.93,pl0010_2122:1.85,pl0010_2123:1.6,pl0010_2124:1.85"
.\target\release\mgrr-viewer.exe --stage pa10 --anim $anim --anim-dat pl/pl0010.dat --camera-path "0:-2.2,3.6,-6.5:5,0.2,22" --fx "core:333@3,0,8@2@4@0.6" --screenshot progress\2026-10-03_04_particles.png --anim-time 6.08
.\target\release\mgrr-viewer.exe --stage pa10 --anim $anim --anim-dat pl/pl0010.dat --fx "core:333@3,0,8@2@4@0.6" --record progress\2026-10-03_04_particles.mp4 --seconds 13 --camera-path "0:2.6,1.6,3.0:0,1.1,0.5;3.5:-2.8,1.9,2.6:0,1.1,0.5;6:-1.6,3.4,-5.2:5,0.2,22;9:-0.6,4.0,-4.8:5,0.2,22;13:-2.0,2.8,-3.8:3,0.6,14"
# Sounds milestone: run in place, attack chain, two explosions; mp4 has an AAC track
$anim="pl0010_0000:0.8,pl0010_0020:0.6,pl0010_0021:2.6,pl0010_2100:1.77,pl0010_2101:1.6,pl0010_2120:1.5,pl0010_2121:1.93,pl0010_2122:1.85,pl0010_2124:1.85"
$path="0:2.6,1.6,3.0:0,1.1,0.5;3:-2.8,1.9,2.6:0,1.1,0.5;5:-2.4,2.4,-3.0:0.5,0.9,3;7:-1.6,3.4,-5.2:3,0.4,10;10:-0.6,4.0,-4.8:3,0.4,10;14:-2.0,2.8,-3.8:2,0.6,8"
.\target\release\mgrr-viewer.exe --stage pa10 --anim $anim --anim-dat pl/pl0010.dat --fx "core:333@3,0,8@6@4@0.6" --record progress\2026-10-03_05_sounds.mp4 --seconds 14 --camera-path $path
.\target\release\mgrr-viewer.exe --stage pa10 --anim $anim --anim-dat pl/pl0010.dat --fx "core:333@3,0,8@6@4@0.6" --screenshot progress\2026-10-03_05_sounds.png --camera-path $path --anim-time 6.6
# Music milestone: pa10 stage BGM (Intro -> Main/Low), enemy in combat at 8 s -> SB director posts
# bgm_pa10_statusSB_battle -> High layer; Blade Mode layer 14.5-17.5 s; PNG = frame + soundtrack spectrum
$anim="pl0010_0000:0.8,pl0010_0020:0.6,pl0010_0021:2.6,pl0010_2100:1.77,pl0010_2101:1.6,pl0010_2120:1.5,pl0010_2121:1.93,pl0010_2122:1.85,pl0010_2124:1.85,pl0010_0000:2.0,pl0010_2100:1.77,pl0010_2101:1.6,pl0010_2120:1.5"
$path="0:2.6,1.6,3.0:0,1.1,0.5;3:-2.8,1.9,2.6:0,1.1,0.5;5:-2.4,2.4,-3.0:0.5,0.9,3;8:-1.6,3.4,-5.2:3,0.4,10;11:-0.6,4.0,-4.8:3,0.4,10;14:-2.0,2.8,-3.8:2,0.6,8;17:3.0,2.2,-3.0:0,1.0,3;20:4,6,9:0,1,0"
.\target\release\mgrr-viewer.exe --stage pa10 --anim $anim --anim-dat pl/pl0010.dat --fx "core:333@3,0,8@8.2@5@0.6" --enemy-at 8:12:combat --music-state-at 14.5:bgm_Zangeki_Enter --music-state-at 17.5:bgm_Zangeki_Exit --record progress\2026-10-03_06_music.mp4 --seconds 20 --camera-path $path
.\target\release\mgrr-viewer.exe --stage pa10 --anim $anim --anim-dat pl/pl0010.dat --fx "core:333@3,0,8@8.2@5@0.6" --no-sound --screenshot re\shots\music_frame.png --camera-path $path --anim-time 8.6
ffmpeg -i progress\2026-10-03_06_music.mp4 -lavfi "showspectrumpic=s=1600x300:legend=0:scale=log:fscale=log:color=intensity" re\shots\music_spec.png
# then vstack the frame (scaled to 1600x900) over the spectrum with drawbox/drawtext markers
# UI milestone: 8 s title (logo movie, PRESS ANY KEY, key press at 6 s, menu, fade) -> pa10 with
# the HUD (demo values: hit at 3.5 s, energy charge, cell gained at 5 s) and two radio subtitles
$anim="pl0010_0000:0.8,pl0010_0020:0.6,pl0010_0021:2.6,pl0010_2100:1.77,pl0010_2101:1.6,pl0010_2120:1.5,pl0010_2121:1.93,pl0010_2122:1.85,pl0010_2124:1.85"
$path="0:2.6,1.6,3.0:0,1.1,0.5;3:-2.8,1.9,2.6:0,1.1,0.5;5:-2.4,2.4,-3.0:0.5,0.9,3;7:-1.6,3.4,-5.2:3,0.4,10"
.\target\release\mgrr-viewer.exe --title --stage pa10 --hud --anim $anim --anim-dat pl/pl0010.dat --subtitle-at "1.0:5:2.6" --subtitle-at "4.0:13:2.9" --title-seconds 8 --press-at 6.0 --record progress\2026-10-03_07_ui.mp4 --seconds 15 --camera-path $path
.\target\release\mgrr-viewer.exe --stage pa10 --hud --anim $anim --anim-dat pl/pl0010.dat --subtitle-at "1.0:5:2.6" --subtitle-at "4.0:13:2.9" --no-sound --screenshot progress\2026-10-03_07_ui.png --camera-path $path --anim-time 4.6
.\target\release\mgrr-viewer.exe --title --press-at -1 --screenshot progress\2026-10-03_07_ui_title.png --anim-time 6.5
# Bevy port milestone: the same scenes from the Bevy game (`mgrr`); the title is confirmed at
# 7.4 s (decide animation + sound), then pa10. Same $anim / $path as the UI milestone.
cargo build --release -p mgrr-game
.\target\release\mgrr.exe --stage pa10 --hud --anim $anim --anim-dat pl/pl0010.dat --subtitle-at "1.0:5:2.6" --subtitle-at "4.0:13:2.9" --no-sound --screenshot progress\2026-10-04_08_bevy.png --camera-path $path --anim-time 4.6
.\target\release\mgrr.exe --title --stage pa10 --hud --anim $anim --anim-dat pl/pl0010.dat --subtitle-at "1.0:5:2.6" --subtitle-at "4.0:13:2.9" --title-seconds 8 --press-at 6.0 --record progress\2026-10-04_08_bevy.mp4 --seconds 15 --camera-path $path
# parity: ffmpeg -i a.png -i b.png -lavfi "[0]format=rgb24[a];[1]format=rgb24[b];[a][b]psnr" -f null -
# Shaders milestone: the Bevy-port frame with the game's translated shaders (+ --standin-shaders for
# the comparison, hstacked with ffmpeg drawtext labels), then 15 s of pa10 with an explosion
.\target\release\mgrr.exe --stage pa10 --hud --anim $anim --anim-dat pl/pl0010.dat --subtitle-at "1.0:5:2.6" --subtitle-at "4.0:13:2.9" --no-sound --screenshot progress\2026-10-04_09_shaders.png --camera-path $path --anim-time 4.6
$path="0:2.6,1.6,3.0:0,1.1,0.5;3:-2.8,1.9,2.6:0,1.1,0.5;5:-2.4,2.4,-3.0:0.5,0.9,3;8:-1.6,3.4,-5.2:3,0.4,10;11:-0.6,4.0,-4.8:3,0.4,10;13:0.6,1.8,-2.2:0,1.3,0;15:2.6,1.7,2.2:0,1.2,0"
.\target\release\mgrr.exe --stage pa10 --hud --anim $anim --anim-dat pl/pl0010.dat --fx "core:333@3,0,8@8.2@5@0.6" --subtitle-at "1.0:5:2.6" --subtitle-at "4.0:13:2.9" --record progress\2026-10-04_09_shaders.mp4 --seconds 15 --camera-path $path
# Prologue look + HUD (10b): standard-body Raiden, white gauge with a hit; $anim as the UI milestone
.\target\release\mgrr.exe --stage pa10 --anim $anim --anim-dat pl/pl0010.dat --no-sound --screenshot progress\2026-10-04_10_prologue.png --camera-path "0:1.5,1.75,2.3:-0.1,1.35,0" --anim-time 0.75 --hud-at "0:life=1" --hud-at "0.2:life=0.74" --subtitle-at "0.1:5:2.6"
.\target\release\mgrr.exe --title --stage pa10 --anim $anim --anim-dat pl/pl0010.dat --subtitle-at "1.0:5:2.6" --subtitle-at "4.0:13:2.9" --hud-at "0:life=1" --hud-at "1.4:life=0.78" --hud-at "3.0:life=0.52" --hud-at "5.2:life=0.92" --title-seconds 8 --press-at 6.0 --record progress\2026-10-04_10_prologue.mp4 --seconds 15 --camera-path "0:1.5,1.75,2.3:-0.1,1.35,0;2.5:2.6,1.6,3.0:0,1.1,0.5;4.5:-2.8,1.9,2.6:0,1.1,0.5;7:-2.4,2.4,-3.0:0.5,0.9,3"
# black gauge sample for the HUD comparison (crops of before / after / black stacked with ffmpeg):
.\target\release\mgrr.exe --stage pa10 --hud-style black --anim $anim --anim-dat pl/pl0010.dat --no-sound --screenshot re\p10b\g_black.png --camera-path "0:0.5,1.2,2.0:0,1.4,-6" --anim-time 6.0 --hud-at "0:life=0.937,energy=1,cells=0,bp=23459"
# Player (11): play mode from an input script (run, ninja run + vaults over two cars, jump,
# light / strong chains, camera turns); PNG = 2x2 sheet of four screenshots (xstack)
$in="crates\mgrr-game\examples\pa10_player.input"
.\target\release\mgrr.exe --stage pa10 --input-script $in --record progress\2026-10-04_11_player.mp4 --seconds 20
foreach ($t in "3.65","5.12","9.95","11.45") { .\target\release\mgrr.exe --stage pa10 --input-script $in --no-sound --screenshot "re\p11\shots\shot_$t.png" --anim-time $t }
ffmpeg -i re\p11\shots\shot_3.65.png -i re\p11\shots\shot_5.12.png -i re\p11\shots\shot_9.95.png -i re\p11\shots\shot_11.45.png -filter_complex "[0]scale=960:540[a];[1]scale=960:540[b];[2]scale=960:540[c];[3]scale=960:540[d];[a][b][c][d]xstack=inputs=4:layout=0_0|w0_0|0_h0|w0_h0" progress\2026-10-04_11_player.png
# Blade Mode (12): palm + car cut in Blade Mode, pieces falling, light attacks through them;
# white prologue gauge, fuel-cell rules so the slow shows (the real prologue has none);
# PNG = 2x2 of mp4 frames; extra labelled clip with the black HUD for the energy drain
$in="crates\mgrr-game\examples\pa10_blade.input"; $m="progress\2026-10-04_12_blademode.mp4"
.\target\release\mgrr.exe --stage pa10 --input-script $in --blade-rules cells --fuel-cells 8 --record $m --seconds 20
ffmpeg -ss 3.4 -i $m -ss 11.3 -i $m -ss 13.5 -i $m -ss 16.5 -i $m -filter_complex "[0:v]scale=960:540[a];[1:v]scale=960:540[b];[2:v]scale=960:540[c];[3:v]scale=960:540[d];[a][b][c][d]xstack=inputs=4:layout=0_0|w0_0|0_h0|w0_h0[v]" -map "[v]" -frames:v 1 progress\2026-10-04_12_blademode.png
.\target\release\mgrr.exe --stage pa10 --input-script $in --blade-rules cells --fuel-cells 5 --hud-style black --record re\p12\black_full.mp4 --seconds 14.5
ffmpeg -ss 7.5 -i re\p12\black_full.mp4 -t 7.0 -vf "drawtext=fontfile='C\:/Windows/Fonts/arial.ttf':text='--hud-style black (later-chapter HUD, not the prologue gauge)\: Blade Mode energy drain, FC LOW -> EMPTY':x=(w-text_w)/2:y=h-60:fontsize=30:fontcolor=white:box=1:boxcolor=black@0.6:boxborderw=8" -c:v libx264 -crf 18 -pix_fmt yuv420p -c:a aac -b:a 192k progress\2026-10-04_12_blademode_hud_black.mp4
# Enemies (13): pa10's three blade soldiers: spotted -> battle BGM, perfect parry, Blade Mode cut,
# spine + Zandatsu, light chains, one hit taken, a second perfect parry, both killed; PNG = 3x2 frames
$in="crates\mgrr-game\examples\pa10_enemies.input"; $m="progress\2026-10-04_13_enemies.mp4"
.\target\release\mgrr.exe --stage pa10 --input-script $in --record $m --seconds 25
ffmpeg -ss 3.2 -i $m -ss 4.8 -i $m -ss 6.4 -i $m -ss 8.0 -i $m -ss 17.3 -i $m -ss 22.9 -i $m -filter_complex "[0:v]scale=960:540[a];[1:v]scale=960:540[b];[2:v]scale=960:540[c];[3:v]scale=960:540[d];[4:v]scale=960:540[e];[5:v]scale=960:540[f];[a][b][c][d][e][f]xstack=inputs=6:layout=0_0|w0_0|w0+w1_0|0_h0|w0_h0|w0+w1_h0[v]" -map "[v]" -frames:v 1 progress\2026-10-04_13_enemies.png
# Enemies part 2 (13b): a Gekko (leg cut, body cut, B prompt, Zandatsu close-up), a rifle soldier
# (ninja run deflecting rounds, lock-on marker, chain, cut) and an RPG soldier (rockets, leg cut);
# PNG = 4x4 frames of the mp4
$in="crates\mgrr-game\examples\pa10_13b.input"; $m="progress\2026-10-05_13b_enemies.mp4"
.\target\release\mgrr.exe --stage pa10 --enemies none --spawn "em0030@0,7@180" --spawn "em0142:1@-6,30@180" --spawn "em0142:2@6,32@180" --hud-style white --input-script $in --record $m --seconds 30
$f=@(60,102,150,258,320,474,690,770,790,834,936,1062,1100,1204,1356,1680); $sel=($f | % { "eq(n\,$_)" }) -join '+'
ffmpeg -i $m -vf "select='$sel',scale=480:-1,tile=4x4" -frames:v 1 progress\2026-10-05_13b_enemies.png
# RAY (14): run A = the fight through the QTE (entrance, leg slashes, RAY leaping away, the
# blade slam's slow, perfect parry, struggle / lift mash, run up the arm, arm cut, landing);
# run C = the roof from the stream (missiles, the missile run, the last QTE, the free cut, the
# halves, the outro fade); the mp4 = 11 cuts of both (45 s), the PNG = a frame every 2.5 s
$st="pa15:btl_ray01+btl_ray02_1_start"; $ex="crates\mgrr-game\examples"
.\target\release\mgrr.exe --stage $st --boss-hp 0.01 --input-script "$ex\pa15_ray_fight.input" --record re\p14\cap_a2.mp4 --seconds 50
.\target\release\mgrr.exe --stage $st --boss-start stream --subtitle-at "999:5" --input-script "$ex\pa15_ray_roof.input" --record re\p14\cap_c2.mp4 --seconds 23
$segs=@(@(0,0.5,7.5),@(0,13.0,15.5),@(0,18.0,23.0),@(0,24.0,26.0),@(0,30.0,33.0),@(0,37.5,41.5),@(0,42.0,43.0),@(0,45.0,47.5),@(1,1.5,6.0),@(1,6.5,12.5),@(1,14.0,21.5))
$f=''; $cat=''; $i=0; foreach($s in $segs){ $f+="[$($s[0]):v]trim=$($s[1]):$($s[2]),setpts=PTS-STARTPTS[v$i];[$($s[0]):a]atrim=$($s[1]):$($s[2]),asetpts=PTS-STARTPTS[a$i];"; $cat+="[v$i][a$i]"; $i++ }; $f+="${cat}concat=n=$($i):v=1:a=1[v][a]"
ffmpeg -i re\p14\cap_a2.mp4 -i re\p14\cap_c2.mp4 -filter_complex $f -map "[v]" -map "[a]" -c:v libx264 -crf 20 -pix_fmt yuv420p -c:a aac -b:a 192k progress\2026-10-05_14_ray.mp4
ffmpeg -ss 1.0 -i progress\2026-10-05_14_ray.mp4 -vf "fps=1/2.5,scale=480:-1,tile=6x3:padding=4:color=black" -frames:v 1 progress\2026-10-05_14_ray.png
# Feedback fix pass (14f): A = ninja run (footstep sparks, gear-up, jump landing, slide stops,
# lean), B = prologue fight (perfect parry -> stun, Blade Mode marker, cut through the datsu
# target -> spine, Zandatsu in hand + crush), C = B in the Custom Body; RAY marker frame from
# run C of 14; the mp4 = A 0.7-9.0 + B / C 4.0-13.5 with drawtext labels; PNG = 3x3 labelled
# frames / crops (ffmpeg xstack; frame times 6.6 / 7.45 / 8.0 s of B, 1.05 / 3.1 / 5.65 s of A)
$ex="crates\mgrr-game\examples"; $t="re\p14f\cap"
.\target\release\mgrr.exe --stage pa10 --enemies none --input-script "$ex\pa10_14f_run.input" --record "$t\A.mp4" --seconds 9
.\target\release\mgrr.exe --stage pa10 --input-script "$ex\pa10_14f_fight.input" --record "$t\B.mp4" --seconds 13.6
.\target\release\mgrr.exe --stage pa10 --costume 0 --blade-rules cells --hud-style black --input-script "$ex\pa10_14f_fight.input" --record "$t\C.mp4" --seconds 13.6
.\target\release\mgrr.exe --stage pa15:btl_ray01+btl_ray02_1_start --boss-start stream --input-script "$ex\pa15_ray_roof.input" --record "$t\ray.mp4" --seconds 16 --width 1280 --height 720
# Radio (14r): A = pa10 start (pa10_000, HINT_ATK, HINT_ITEM from the triggers), B = from road_start
# (the limo call with Boris's face, then WALL2 from area 4), C = the RAY fight (pa15_000, RAY's hints,
# "Split it wide open!"); the mp4 = 7 cuts (37 s), the PNG = 3x3 frames
$A="re\radio\cap\segA.mp4"; $B="re\radio\cap\segB.mp4"; $C="re\radio\cap\runC.mp4"
.\target\release\mgrr.exe --stage pa10 --input-script crates\mgrr-game\examples\pa10_enemies.input --record $A --seconds 21
.\target\release\mgrr.exe --stage pa10:road_start --input-script crates\mgrr-game\examples\pa10_radio_road.input --record $B --seconds 15
.\target\release\mgrr.exe --stage $st --boss-hp 0.01 --input-script "$ex\pa15_ray_fight.input" --record $C --seconds 50
$segs=@(@(0,0.6,3.4),@(0,9.9,20.4),@(1,0.0,14.2),@(2,0.0,3.6),@(2,10.4,12.4),@(2,17.5,19.3),@(2,37.9,40.2))
# ... same trim / atrim / concat filter as the RAY capture, inputs $A $B $C → progress\2026-10-05_radio.mp4
ffmpeg -ss 1.6 -i $A -ss 11.5 -i $A -ss 16.5 -i $A -ss 1.0 -i $B -ss 5.4 -i $B -ss 10.3 -i $B -ss 1.5 -i $C -ss 11.2 -i $C -ss 39.0 -i $C -filter_complex "[0:v]scale=640:360[a];[1:v]scale=640:360[b];[2:v]scale=640:360[c];[3:v]scale=640:360[d];[4:v]scale=640:360[e];[5:v]scale=640:360[f];[6:v]scale=640:360[g];[7:v]scale=640:360[h];[8:v]scale=640:360[i];[a][b][c][d][e][f][g][h][i]xstack=inputs=9:layout=0_0|w0_0|w0+w1_0|0_h0|w0_h0|w0+w1_h0|0_h0+h1|w0_h0+h1|w0+w1_h0+h1[v]" -map "[v]" -frames:v 1 progress\2026-10-05_radio.png
```
**Audio in recordings**: stage `--record` renders the sound engine offline in lockstep
with the frames (800 samples per 60 Hz frame) to `audio.wav` in the frame folder and
muxes it with `-c:a aac -b:a 192k`. Check it with
`ffmpeg -i x.mp4 -af volumedetect -vn -f null -` (not silent, max below 0 dB) and
`showwavespic` for a picture of the track.

To eyeball an mp4, tile frames with ffmpeg (`-vf "select='eq(n\,245)+eq(n\,256)',tile=2x1"`)
and Read the PNG.
