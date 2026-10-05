# Builds the game (release) from the current checkout and publishes mgrr.exe as a
# private GitHub prerelease on AlexWalker234/MGRR-rs. The zip holds only our
# executable: the game's files are read from the player's own Steam install.
#   powershell -File tools\publish-build.ps1 [-Notes "what changed"]
param([string]$Notes = "")
$ErrorActionPreference = "Stop"
$env:Path = [Environment]::GetEnvironmentVariable('Path', 'User') + ";$env:Path"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
cargo build -j 8 --release -p mgrr-game
if ($LASTEXITCODE -ne 0) { throw "build failed" }
$commit = (git rev-parse --short HEAD).Trim()
$tag = "build-" + (Get-Date -Format "yyyy-MM-dd-HHmm")
$out = Join-Path $root "target\publish"
New-Item -ItemType Directory -Force $out | Out-Null
$zip = Join-Path $out "MGRR-rs-$tag.zip"
Compress-Archive -Force -Path (Join-Path $root "target\release\mgrr.exe") -DestinationPath $zip -CompressionLevel Optimal
$body = @"
Work-in-progress build of the MGRR-rs Rust port (main at $commit). Windows x64.

$Notes

Needs METAL GEAR RISING: REVENGEANCE installed through Steam on the same PC: the port reads the game's files from your install at runtime and contains no game files. If the game isn't in the default Steam library, set the environment variable MGRR_GAME_DIR to the game folder.

Unzip and run mgrr.exe. Controls: WASD move, mouse camera, left/right mouse light/strong attack, Ctrl ninja run, Space jump, Shift (hold) Blade Mode, F1 free camera, Esc pause, Enter (pad Back) skip a cutscene.
"@
gh release create $tag $zip --repo AlexWalker234/MGRR-rs --prerelease --title "MGRR-rs WIP build ($tag, $commit)" --notes $body
