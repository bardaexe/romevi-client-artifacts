# Starts ROME VI's game client (bin\larp-multiplayer.exe, the VODKA runtime built with
# `romevi-required`) in its window and waits for it to end. The ROME VI launcher starts it with
# its session in the environment (ROMEVI_LAUNCHER_PIPE, ROMEVI_LAUNCHER_SECRET, ROMEVI_SERVER,
# ROMEVI_SERVER_WORLD); without the launcher the program refuses to start. -SeriesS makes the
# game see an Xbox Series S, -Intro keeps the game's intro video. -Multiplayer is accepted for
# older launchers: online free-roam is the only mode.
#
# The game's folder is read from game-dir.txt, the frame-rate cap and the stream budget from
# options.ini, both in the package's folder, at each launch. The shader cache (cache\), the
# online saves (data-online\), the persistent preferences (preferences\), the mouse and
# keyboard keys (bindings.ini) and the log (logs\play.log, written anew at each launch) stay
# there too.
param([switch]$Intro, [switch]$SeriesS, [switch]$Multiplayer)
$ErrorActionPreference = 'Stop'
$bin = $PSScriptRoot
$here = Split-Path -Parent $bin

$gameFile = Join-Path $here 'game-dir.txt'
if (-not (Test-Path $gameFile)) { throw 'no game-dir.txt: choose the game folder in the ROME VI launcher first' }
$gameDir = (Get-Content $gameFile -TotalCount 1).Trim()
$title = Join-Path $gameDir 'game_scarlett_master.exe'
if (-not (Test-Path $title)) { throw "no game at ${title}: choose the game folder again" }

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

$program = Join-Path $bin 'larp-multiplayer.exe'
if (-not (Test-Path -LiteralPath $program)) { throw "no game client at $program" }
if (-not $env:ROMEVI_CLIENT_DLL) { $env:ROMEVI_CLIENT_DLL = Join-Path $here 'framework\romevi-client.dll' }
if (-not (Test-Path -LiteralPath $env:ROMEVI_CLIENT_DLL)) { throw 'The ROME VI client DLL (framework\romevi-client.dll) is missing.' }

# Only these switches: none taken over from the shell this is started in.
Get-ChildItem env:LARP_* | ForEach-Object { Remove-Item "env:$($_.Name)" }
$env:LARP_LOG = 'info'
$env:LARP_CACHE_DIR = Join-Path $here 'cache'
$env:LARP_DATA_DIR = Join-Path $here 'data-online'
$env:LARP_FRAME_RATE = $opt['frame_rate']
# The runtimes beside the program (scripts\get-runtimes.ps1 fetched them for the package).
$env:LARP_DLSS_PATH = Join-Path $bin 'dlss'
$env:LARP_FSR_PATH = Join-Path $bin 'fsr'
$env:LARP_XESS_PATH = Join-Path $bin 'xess'
$env:LARP_STREAMLINE_DIR = Join-Path $bin 'streamline'
$env:LARP_SHADER_REPLACE = Join-Path $bin 'shader-replace'
# Mouse and keyboard keys: written with the defaults the first time.
$env:LARP_MNK_BINDINGS = Join-Path $here 'bindings.ini'

$env:ROMEVI_ENABLED = '1'
$env:ROMEVI_GAME_MODE = 'free-roam'
if (-not $env:ROMEVI_HOME) { $env:ROMEVI_HOME = Join-Path $here 'framework\home' }
# Local preferences (the game's settings and F10's) persist across fresh online runs; saves do not.
$env:ROMEVI_PREFERENCES_DIR = Join-Path $here 'preferences'
$env:ROMEVI_PREFERENCE_CONTAINERS = '7952987A:SettingsProfileSettings'
$offline = Join-Path $here 'data'
if (Test-Path -LiteralPath $offline) { $env:ROMEVI_PREFERENCE_SOURCE = $offline }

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
$p = Start-Process -FilePath $program -ArgumentList $args_ -NoNewWindow -PassThru `
    -RedirectStandardOutput $log -RedirectStandardError "$log.err"
$null = $p.Handle
$p.WaitForExit()
Get-Content "$log.err" | Add-Content $log
Remove-Item -LiteralPath "$log.err"
Write-Host "exit $($p.ExitCode)"
exit $p.ExitCode
