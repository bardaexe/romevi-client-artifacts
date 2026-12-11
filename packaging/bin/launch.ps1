# Starts the game with the program in this folder, in its window, and waits for it to end. Started by
# series-x.cmd (the game sees an Xbox Series X) and series-s.cmd (which passes -SeriesS); both hand on
# -Intro, which keeps the game's intro video.
#
# The game's folder is read from game-dir.txt (configure.cmd writes it), the frame-rate cap and the
# stream budget from options.ini, both in the package's folder, at each launch. The shader cache, the
# game's saves and settings, and the log stay there too: cache\, data\, logs\play.log (written anew at
# each launch).
param([switch]$Intro, [switch]$SeriesS, [switch]$Multiplayer)
$ErrorActionPreference = 'Stop'
$bin = $PSScriptRoot
$here = Split-Path -Parent $bin

$gameFile = Join-Path $here 'game-dir.txt'
if (-not (Test-Path $gameFile)) { throw 'no game-dir.txt: run configure.cmd first' }
$gameDir = (Get-Content $gameFile -TotalCount 1).Trim()
$title = Join-Path $gameDir 'game_scarlett_master.exe'
if (-not (Test-Path $title)) { throw "no game at ${title}: run configure.cmd again" }

# options.ini: `key = value` lines, `;` starts a comment. A key left out keeps the value below.
$ini = Join-Path $here 'options.ini'
$opt = @{ frame_rate = '60'; stream_budget = 'default' }
if (Test-Path $ini) {
    foreach ($line in Get-Content $ini) {
        $t = ($line -replace '[;#].*$', '').Trim()
        if (-not $t) { continue }
        $k, $v = $t -split '=', 2 | ForEach-Object { $_.Trim().ToLowerInvariant() }
        if ($null -eq $v -or -not $opt.ContainsKey($k)) { throw "${ini}: not an option: $line" }
        $opt[$k] = $v
    }
}
if ($opt['frame_rate'] -notin '30', '40', '60') {
    throw "${ini}: frame_rate is 30, 40 or 60, not $($opt['frame_rate'])"
}
if ($opt['stream_budget'] -notmatch '^(default|[1-9][0-9]{0,6})$') {
    throw "${ini}: stream_budget is default or a number of MB (as 2000), not $($opt['stream_budget'])"
}

# Only these switches: none taken over from the shell this is started in.
Get-ChildItem env:LARP_* | ForEach-Object { Remove-Item "env:$($_.Name)" }
$env:LARP_CACHE_DIR = Join-Path $here 'cache'
$env:LARP_DATA_DIR = Join-Path $here 'data'
$env:LARP_FRAME_RATE = $opt['frame_rate']
$env:LARP_DLSS_PATH = Join-Path $bin 'dlss'
$env:LARP_FSR_PATH = Join-Path $bin 'fsr'

# Mouse and keyboard: the bindings copied from the earlier runner, and its input
# settings (romevi-settings.txt, ROMEVI_ names) under their LARP names. Its other
# settings do not apply here.
$env:LARP_MNK_BINDINGS = Join-Path $here 'bindings.ini'
$inputNames = @(
    'CONTROLS', 'MNK', 'NATIVE_MOUSE', 'MOUSE_ONLY_TRIGGERS', 'MOUSE_SENS', 'MOUSE_INVERT_Y',
    'WHEEL_SENS', 'WHEEL_SCROLL_INVERT', 'MAP_DRAG_SENS', 'MAP_DRAG_INVERT',
    'MENU_MOUSE', 'BINDINGS_ONLY', 'VEHICLE_AUTO_CENTER', 'KEY_STICK_MENU',
    'MOUSE_CAPTURE', 'MOUSE_STICK', 'MOUSE_FLOOR', 'MOUSE_WARP'
)
$inputSettings = Join-Path $here 'romevi-settings.txt'
if (Test-Path $inputSettings) {
    foreach ($line in Get-Content $inputSettings) {
        if ($line -match '^\s*ROMEVI_([A-Z0-9_]+)\s*=\s*(.*)$' -and $inputNames -contains $matches[1]) {
            Set-Item -Path "Env:LARP_$($matches[1])" -Value $matches[2].Trim()
        }
    }
}
if (-not $env:LARP_MNK) { $env:LARP_MNK = '1' }
if (-not $env:LARP_NATIVE_MOUSE) { $env:LARP_NATIVE_MOUSE = '1' }
if (-not $env:LARP_MOUSE_ONLY_TRIGGERS) { $env:LARP_MOUSE_ONLY_TRIGGERS = '1' }

$logs = Join-Path $here 'logs'
New-Item -ItemType Directory -Force $env:LARP_CACHE_DIR, $env:LARP_DATA_DIR, $logs | Out-Null
$log = Join-Path $logs 'play.log'
Set-Location $here
$args_ = @('run', "`"$title`"", '--execute')
if ($SeriesS) { $args_ += @('--console', 'series-s') }
if ($opt['stream_budget'] -ne 'default') { $args_ += @('--stream-budget', $opt['stream_budget']) }
$args_ += '--'
if (-not $Intro) { $args_ += '-skipToIIS' }
Write-Host "game: $title, as an Xbox Series $(if ($SeriesS) { 'S' } else { 'X' })"
Write-Host "options.ini: $($opt['frame_rate']) frames a second, stream budget $($opt['stream_budget'])"
Write-Host "log:  $log"
$program=Join-Path $bin 'larp-mnk.exe'
if ($Multiplayer) {
    $program=Join-Path $bin 'larp-multiplayer.exe'
    if (-not (Test-Path -LiteralPath $program)) { throw 'The CND multiplayer executable has not been built yet.' }
    if (-not $env:ROMEVI_CLIENT_DLL) { $env:ROMEVI_CLIENT_DLL=Join-Path $here 'framework\romevi-client.dll' }
    if (-not (Test-Path -LiteralPath $env:ROMEVI_CLIENT_DLL)) { throw 'The external ROME VI client DLL is missing.' }
    $env:ROMEVI_ENABLED='1'
    if (-not $env:ROMEVI_HOME) { $env:ROMEVI_HOME=Join-Path $here 'framework\home' }
    $roleplay=$env:ROMEVI_GAME_MODE -eq 'free-roam'
    $testData=Join-Path $here $(if ($roleplay) {'data-roleplay'} else {'data-multiplayer'})
    if (-not (Test-Path -LiteralPath $testData)) {
        $originalData=Join-Path $here 'data'
        if (-not $roleplay -and (Test-Path -LiteralPath $originalData)) {Copy-Item -LiteralPath $originalData -Destination $testData -Recurse}
        else {New-Item -ItemType Directory -Path $testData -Force | Out-Null}
    }
    $env:LARP_DATA_DIR=$testData
    # Local preferences persist across fresh Roleplay runs; Story slots do not.
    $env:ROMEVI_PREFERENCES_DIR=Join-Path $here 'preferences'
    $env:ROMEVI_PREFERENCE_SOURCE=Join-Path $here 'data-multiplayer'
    $env:ROMEVI_PREFERENCE_CONTAINERS='7952987A:SettingsProfileSettings'
}
$p = Start-Process -FilePath $program -ArgumentList $args_ -NoNewWindow -PassThru `
    -RedirectStandardOutput $log -RedirectStandardError "$log.err"
$null = $p.Handle
$p.WaitForExit()
Get-Content "$log.err" | Add-Content $log
Remove-Item -LiteralPath "$log.err"
Write-Host "exit $($p.ExitCode)"
exit $p.ExitCode
