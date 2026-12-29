# Copyright (c) 2026 ROME VI and the ROME VI contributors.
# SPDX-License-Identifier: GPL-3.0-or-later

# Starts ROME VI's game client (bin\larp-multiplayer.exe, the VODKA runtime built with
# `romevi-required`) in its window and waits for it to end. The ROME VI launcher starts it with
# its session in the environment (ROMEVI_LAUNCHER_PIPE, ROMEVI_LAUNCHER_SECRET, ROMEVI_SERVER,
# ROMEVI_SERVER_WORLD); without the launcher the program refuses to start. -SeriesS makes the
# game see an Xbox Series S, -Intro keeps the game's intro video. -Multiplayer is accepted for
# older launchers: online free-roam is the default mode.
#
# -SinglePlayer starts the plain game instead (the launcher's developer mode, "Launch
# single-player"): the same runtime, options, settings, keys and shader cache, but no ROME VI
# framework (framework\romevi-client.dll is not loaded and need not be there), no server and no
# free-roam: the game's own menu and story. Its saves are the game's own, in data\, which online
# runs never write. The launcher still starts it with its private pipe (ROMEVI_LAUNCHER_PIPE,
# ROMEVI_LAUNCHER_SECRET), and ROMEVI_SINGLE_PLAYER=1 tells the runtime to start without the
# framework; every other ROMEVI_ variable is taken out.
#
# The game's folder is read from game-dir.txt, the options that take effect at a start from
# options.ini (below), both in the package's folder, at each launch. The game's own settings,
# which can change while it runs, are in preferences\7952987A\settings.ini, and the mouse and
# keyboard keys in bindings.ini: the game reads both and applies a change at once where it can.
# The online saves (data-online\), the single-player saves (data\), the persistent preferences
# (preferences\, the game's settings, shared by both) and the log
# (logs\play.log, written anew at each launch) stay there too. The shader and pipeline cache is
# the folder the launcher names in ROMEVI_CACHE_DIR, one for each of its channels and shared by
# that channel's builds (every part of it is keyed by the runtime that wrote it, so a new build
# reuses what still fits and redoes the rest); without it, the package's own cache\.
#
# -PrepareShaders translates the game's shaders into the shader cache with the same environment
# as a launch, and with -Pipelines also builds their pipelines (bin\prepare-shaders.ps1 starts
# this); its progress lines (PROGRESS done/total) go to the output. -Check reads options.ini and
# prints the environment (the launcher's secret only as set), the framework DLL and the arguments
# the game would start with, without starting it.
# -WriteFeatures <file> writes what this package offers the launcher (features.json) and stops.
param(
    [switch]$Intro,
    [switch]$SeriesS,
    [switch]$Multiplayer,
    [switch]$SinglePlayer,
    [switch]$PrepareShaders,
    [switch]$Pipelines,
    [ValidateRange(0, 256)][int]$Jobs = 0,
    [switch]$Check,
    [string]$WriteFeatures
)
$ErrorActionPreference = 'Stop'
$bin = $PSScriptRoot
$here = Split-Path -Parent $bin

# options.ini: `key = value` lines, `;` or `#` starts a comment. A key left out, or `default`,
# leaves the game's own behaviour (`default_is` names it where it is one of the values). Each key
# takes the values listed, a number in the range given, or (overlay_theme) a theme; any other key
# or value stops the launch with the reason.
$switch = @('default', 'off', 'on')
$options = [ordered]@{
    resolution           = @{ values = @('default', '3840x2400', '3840x2160', '2560x1600', '2560x1440', '1920x1200', '1920x1080', '1680x1050', '1664x936', '1280x800', '1280x720') }
    ultrawide            = @{ values = $switch; default_is = 'off' }
    vsync                = @{ values = $switch; default_is = 'off' }
    tearing              = @{ values = $switch; default_is = 'on' }
    hide_pipeline_banner = @{ values = $switch; default_is = 'off' }
    intro                = @{ values = @('default', 'skip', 'play'); default_is = 'skip' }
    game_language        = @{ values = @('default', 'auto', 'en-US', 'fr-FR', 'de-DE', 'it-IT', 'es-ES', 'es-MX', 'pt-BR', 'pt-PT', 'ru-RU', 'pl-PL', 'ko-KR', 'zh-CN', 'zh-TW'); default_is = 'auto' }
    dlss_preset          = @{ values = @('default', 'M', 'L', 'K', 'J'); default_is = 'K' }
    async_compute        = @{ values = $switch; default_is = 'on' }
    lazy_pipelines       = @{ values = $switch; default_is = 'off' }
    gpu_crash_details    = @{ values = $switch; default_is = 'off' }
    rendering_threads    = @{ values = @('default', '5', '6', '7', '8'); default_is = '8' }
    mip_bias             = @{ values = @('default', 'auto', 'auto-soft', 'off'); default_is = 'auto'; number = [ordered]@{ min = -4; max = 4; decimals = 2 } }
    stream_budget        = @{ values = @('default'); number = [ordered]@{ min = 1; max = 9999999; unit = 'MB' } }
    card_budget          = @{ values = @('default'); number = [ordered]@{ min = 1; max = 9999999; unit = 'MB' } }
    texture_cache_mb     = @{ values = @('default'); number = [ordered]@{ min = 1; max = 9999999; unit = 'MiB' } }
    dstorage_cache_gb    = @{ values = @('default'); number = [ordered]@{ min = 0; max = 9999; unit = 'GB' } }
    ds_input             = @{ values = @('default', 'auto', 'native', 'sdl'); default_is = 'auto' }
    ds_triggers          = @{ values = $switch; default_is = 'on' }
    ds_trigger_strength  = @{ values = @('default', 'strong', 'medium', 'weak', 'off'); default_is = 'strong' }
    ds_lightbar          = @{ values = @('default', 'dynamic', 'off', 'blue', 'red', 'amber', 'magenta', 'white'); default_is = 'dynamic' }
    ds_haptics           = @{ values = $switch; default_is = 'on' }
    overlay_theme        = @{ values = @('default'); theme = [ordered]@{
            presets = @('ember', 'obsidian', 'paper', 'zinc', 'chalk', 'ink')
            colours = @('bg', 'bg-elevated', 'surface', 'surface-hover', 'border', 'border-strong', 'fg', 'fg-muted', 'fg-subtle', 'accent', 'ok', 'warn', 'danger')
        }
    }
}

# What the package offers the launcher: the settings changed while the game runs, the options
# above, shader preparation, the runtimes list, that the shader cache is the folder the
# launcher names in ROMEVI_CACHE_DIR, and the plain game without the framework (-SinglePlayer).
if ($WriteFeatures) {
    $features = [ordered]@{
        format                 = 1
        settings_live          = $true
        status_file            = 'preferences/7952987A/settings.status.json'
        frame_rate_in_settings = $true
        perf_overlay           = @('off', 'simple', 'advanced')
        bindings_live          = $true
        menu_keys              = $false
        prepare_shaders        = $true
        prepare_shaders_script = 'bin/prepare-shaders.ps1'
        runtimes               = 'bin/runtimes.json'
        cache_from_launcher    = $true
        single_player          = $true
        options                = $options
    }
    $json = $features | ConvertTo-Json -Depth 6
    [IO.File]::WriteAllText($WriteFeatures, $json + "`n", (New-Object Text.UTF8Encoding $false))
    return
}

# A value of option `key` as the list writes it, or an error naming what it takes.
function Read-Option([string]$key, [string]$value) {
    # Indexed, not dotted: a hashtable's own Values and Count would win over keys of those names.
    $o = $options[$key]
    $listed = @($o['values'] | Where-Object { $_ -eq $value })
    if ($listed.Count) { return [string]$listed[0] }
    $takes = $o['values'] -join ', '
    $n = $o['number']
    if ($n) {
        $pattern = if ($n['decimals']) { '^-?[0-9]{1,7}(\.[0-9]{1,' + $n['decimals'] + '})?$' } else { '^[0-9]{1,7}$' }
        if ($value -match $pattern) {
            $v = [double]::Parse($value, [Globalization.CultureInfo]::InvariantCulture)
            if ($v -ge $n['min'] -and $v -le $n['max']) { return $value }
        }
        $takes += ", or a number from $($n['min']) to $($n['max'])$(if ($n['unit']) { " ($($n['unit']))" })"
    }
    $theme = $o['theme']
    if ($theme) {
        $parts = @($value -split ',' | ForEach-Object { $_.Trim() } | Where-Object { $_ })
        $good = $parts.Count -gt 0
        foreach ($part in $parts) {
            $name, $colour = $part -split '=', 2
            $ok = ($name -eq 'preset' -and $theme['presets'] -contains $colour) -or
                ($theme['colours'] -contains $name -and $colour -match '^[0-9a-fA-F]{6}$')
            if (-not $ok) { $good = $false }
        }
        if ($good) { return ($parts -join ',').ToLowerInvariant() }
        $takes += ', or a theme as preset=<name>,<colour>=<rrggbb>,...'
    }
    throw "${ini}: $key is $takes; not $value"
}

# DLSS no longer has these presets: an options.ini that still names one gets the default.
$retiredDlssPresets = 'A', 'B', 'C', 'D', 'E'

$ini = Join-Path $here 'options.ini'
$opt = @{}
foreach ($k in $options.Keys) { $opt[$k] = 'default' }
# frame_rate was an option here before it moved into settings.ini (where it changes while the game
# runs): still accepted, and used once below.
$oldFrameRate = $null
if (Test-Path $ini) {
    foreach ($line in Get-Content $ini) {
        $t = ($line -replace '[;#].*$', '').Trim()
        if (-not $t) { continue }
        $k, $v = $t -split '=', 2
        $k = $k.Trim().ToLowerInvariant()
        if ($null -eq $v) { throw "${ini}: not an option: $line" }
        $v = $v.Trim()
        if ($k -eq 'frame_rate') { $oldFrameRate = $v; continue }
        if ($k -eq 'dlss_preset' -and $retiredDlssPresets -contains $v) { $v = 'default' }
        if (-not $options.Contains($k)) { throw "${ini}: not an option: $line" }
        $opt[$k] = Read-Option $k $v
    }
}

$gameFile = Join-Path $here 'game-dir.txt'
if (-not (Test-Path $gameFile)) { throw 'no game-dir.txt: choose the game folder in the ROME VI launcher first' }
$gameDir = (Get-Content $gameFile -TotalCount 1).Trim()
$title = Join-Path $gameDir 'game_scarlett_master.exe'
if (-not (Test-Path $title)) { throw "no game at ${title}: choose the game folder again" }

$program = Join-Path $bin 'larp-multiplayer.exe'
if (-not (Test-Path -LiteralPath $program)) { throw "no game client at $program" }
if ($SinglePlayer -and $Multiplayer) { throw '-SinglePlayer and -Multiplayer: choose one' }
# Online needs the framework; single player starts without it.
$online = -not ($PrepareShaders -or $SinglePlayer)
if ($online) {
    if (-not $env:ROMEVI_CLIENT_DLL) { $env:ROMEVI_CLIENT_DLL = Join-Path $here 'framework\romevi-client.dll' }
    if (-not (Test-Path -LiteralPath $env:ROMEVI_CLIENT_DLL)) { throw 'The ROME VI client DLL (framework\romevi-client.dll) is missing.' }
}

# The frame-rate cap moved from options.ini (fixed for the whole run) into settings.ini. Once per
# package, a settings.ini that leaves it at `default` gets the cap this package used to fix: the
# old options.ini value, else 60. A new settings.ini is written with 60 by the game.
$preferences = Join-Path $here 'preferences'
$settingsFile = Join-Path $preferences '7952987A\settings.ini'
$moved = Join-Path $preferences 'frame-rate-in-settings'
if (-not $Check -and -not (Test-Path -LiteralPath $moved)) {
    $rate = if ($oldFrameRate -in '20', '30', '40', '60') { $oldFrameRate } else { '60' }
    if (Test-Path -LiteralPath $settingsFile) {
        $text = [IO.File]::ReadAllText($settingsFile)
        $new = [regex]::Replace($text, '(?im)^[ \t]*frame_rate[ \t]*=[ \t]*default[ \t]*(?=\r?$)', "frame_rate = $rate")
        if ($new -ne $text) {
            $part = "$settingsFile.part"
            [IO.File]::WriteAllText($part, $new, (New-Object Text.UTF8Encoding $false))
            Move-Item -LiteralPath $part -Destination $settingsFile -Force
            Write-Host "settings.ini: frame_rate = $rate (the cap options.ini used to fix)"
        }
    }
    New-Item -ItemType Directory -Force $preferences | Out-Null
    New-Item -ItemType File -Force $moved | Out-Null
}

# Only these switches: none taken over from the shell this is started in.
Get-ChildItem env:LARP_* | ForEach-Object { Remove-Item "env:$($_.Name)" }
$env:LARP_LOG = 'info'
# The launcher's folder for this build's channel, else the package's own (a start by hand).
$cache = "$env:ROMEVI_CACHE_DIR".Trim()
if (-not $cache) { $cache = Join-Path $here 'cache' }
elseif (-not [IO.Path]::IsPathRooted($cache)) { $cache = Join-Path $here $cache }
$env:LARP_CACHE_DIR = $cache
# The saves: online runs' in data-online\ (each run a fresh folder under it), the game's own
# single-player saves in data\.
$env:LARP_DATA_DIR = Join-Path $here $(if ($SinglePlayer -and -not $PrepareShaders) { 'data' } else { 'data-online' })
# The runtimes beside the program (scripts\get-runtimes.ps1 fetched them for the package).
$env:LARP_DLSS_PATH = Join-Path $bin 'dlss'
$env:LARP_FSR_PATH = Join-Path $bin 'fsr'
$env:LARP_XESS_PATH = Join-Path $bin 'xess'
$env:LARP_STREAMLINE_DIR = Join-Path $bin 'streamline'
$env:LARP_SHADER_REPLACE = Join-Path $bin 'shader-replace'
# Mouse and keyboard keys: written with the defaults the first time.
$env:LARP_MNK_BINDINGS = Join-Path $here 'bindings.ini'

# options.ini: each option the player set, as the runtime's variable.
if ($opt.resolution -ne 'default') { $env:LARP_RESOLUTION = $opt.resolution }
if ($opt.ultrawide -eq 'on') { $env:LARP_ULTRAWIDE = '1' }
if ($opt.vsync -eq 'on') { $env:LARP_VSYNC = '1' }
if ($opt.tearing -eq 'off') { $env:LARP_NO_TEARING = '1' }
if ($opt.hide_pipeline_banner -eq 'on') { $env:LARP_HIDE_PIPELINE_BANNER = '1' }
if ($opt.game_language -notin 'default', 'auto') { $env:LARP_GAME_LANGUAGE = $opt.game_language }
if ($opt.dlss_preset -ne 'default') { $env:LARP_DLSS_PRESET = $opt.dlss_preset }
if ($opt.async_compute -eq 'off') { $env:LARP_ASYNC_COMPUTE = '0' }
if ($opt.lazy_pipelines -eq 'on') { $env:LARP_LAZY_PIPELINES = '1' }
if ($opt.gpu_crash_details -eq 'on') { $env:LARP_D3D12_DRED = '1' }
if ($opt.rendering_threads -ne 'default') { $env:LARP_SUBRENDER_WORKERS = $opt.rendering_threads }
if ($opt.mip_bias -ne 'default') { $env:LARP_MIP_BIAS = $opt.mip_bias }
if ($opt.texture_cache_mb -ne 'default') { $env:LARP_KEPT_MIPS_MB = $opt.texture_cache_mb }
if ($opt.dstorage_cache_gb -ne 'default') { $env:LARP_DSTORAGE_CACHE_GB = $opt.dstorage_cache_gb }
# PlayStation pads: read natively over HID, or through SDL3; auto tries SDL3, then HID.
if ($opt.ds_input -eq 'native') { $env:LARP_DUALSENSE = 'native'; $env:LARP_DS_SDL = '0' }
if ($opt.ds_input -eq 'sdl') { $env:LARP_DUALSENSE = 'auto'; $env:LARP_DS_SDL = '1' }
if ($opt.ds_triggers -eq 'off') { $env:LARP_DS_TRIGGERS = '0' }
if ($opt.ds_trigger_strength -ne 'default') { $env:LARP_DS_TRIGGER_STRENGTH = $opt.ds_trigger_strength }
if ($opt.ds_lightbar -notin 'default', 'dynamic') { $env:LARP_DS_LIGHTBAR = $opt.ds_lightbar }
if ($opt.ds_haptics -eq 'off') { $env:LARP_DS_HAPTICS = '0' }
if ($opt.overlay_theme -ne 'default') { $env:LARP_OVERLAY_THEME = $opt.overlay_theme -replace ',', ';' }

if ($SinglePlayer -and -not $PrepareShaders) {
    # The plain game: of the ROMEVI_ variables only the launcher's pipe and its secret stay (the
    # runtime starts only from the launcher), with the switch that says no framework is wanted.
    Get-ChildItem env:ROMEVI_* | Where-Object { $_.Name -notin 'ROMEVI_LAUNCHER_PIPE', 'ROMEVI_LAUNCHER_SECRET' } |
        ForEach-Object { Remove-Item "env:$($_.Name)" }
    $env:ROMEVI_SINGLE_PLAYER = '1'
} elseif (-not $PrepareShaders) {
    # Online: a stray single-player switch from the shell never reaches the game.
    Remove-Item env:ROMEVI_SINGLE_PLAYER -ErrorAction SilentlyContinue
    $env:ROMEVI_ENABLED = '1'
    $env:ROMEVI_GAME_MODE = 'free-roam'
    if (-not $env:ROMEVI_HOME) { $env:ROMEVI_HOME = Join-Path $here 'framework\home' }
}
if (-not $PrepareShaders) {
    # Local preferences (the game's settings, settings.ini) are the same for single player and
    # online, and persist across fresh online runs; online saves do not.
    $env:ROMEVI_PREFERENCES_DIR = $preferences
    $env:ROMEVI_PREFERENCE_CONTAINERS = '7952987A:SettingsProfileSettings'
    if (-not $SinglePlayer) {
        # What the player agreed to on Rockstar's page of terms, so that it does not come again at every
        # online start: 190, 191, 200 and 1200. The game writes 1120 to 1124 online, the same each time.
        # With any other number in it the container is not kept, so nothing of a story or a session is.
        $env:ROMEVI_PREFERENCE_CONTAINERS += ';7952987A:Player=190,191,200,1200,1120,1121,1122,1123,1124'
    }
    $offline = Join-Path $here 'data'
    if (Test-Path -LiteralPath $offline) { $env:ROMEVI_PREFERENCE_SOURCE = $offline }
}

if ($PrepareShaders) {
    $args_ = @('prepare-shaders', $gameDir)
    if ($Pipelines) { $args_ += '--pipelines' }
    if ($Jobs -gt 0) { $args_ += @('--jobs', "$Jobs") }
} else {
    $args_ = @('run', "`"$title`"", '--execute')
    if ($SeriesS) { $args_ += @('--console', 'series-s') }
    if ($opt.stream_budget -ne 'default') { $args_ += @('--stream-budget', $opt.stream_budget) }
    if ($opt.card_budget -ne 'default') { $args_ += @('--card-budget', $opt.card_budget) }
    $args_ += '--'
    if (-not ($Intro -or $opt.intro -eq 'play')) { $args_ += '-skipToIIS' }
}

if ($Check) {
    Get-ChildItem env:LARP_* | Sort-Object Name | ForEach-Object { Write-Output "$($_.Name)=$($_.Value)" }
    # The launcher's secret is never printed, only that it is there.
    Get-ChildItem env:ROMEVI_* | Sort-Object Name | ForEach-Object {
        Write-Output "$($_.Name)=$(if ($_.Name -eq 'ROMEVI_LAUNCHER_SECRET') { '(set)' } else { $_.Value })"
    }
    Write-Output "framework: $(if ($online) { $env:ROMEVI_CLIENT_DLL } else { 'none' })"
    Write-Output "args: $($args_ -join ' ')"
    exit 0
}

$logs = Join-Path $here 'logs'
New-Item -ItemType Directory -Force $env:LARP_CACHE_DIR, $env:LARP_DATA_DIR, $logs | Out-Null
Set-Location $here
if ($PrepareShaders) {
    Write-Host "game: $gameDir, preparing its shaders$(if ($Pipelines) { ' and pipelines' }) into $env:LARP_CACHE_DIR"
    & $program @args_
    exit $LASTEXITCODE
}
$log = Join-Path $logs 'play.log'
Write-Host "game: $title, as an Xbox Series $(if ($SeriesS) { 'S' } else { 'X' })$(if ($SinglePlayer) { ', single player (no framework), saves in data\' })"
$set = @($options.Keys | Where-Object { $opt[$_] -ne 'default' } | ForEach-Object { "$_=$($opt[$_])" })
Write-Host "options.ini: $(if ($set.Count) { $set -join ', ' } else { 'nothing set' })"
Write-Host "log:  $log"
$p = Start-Process -FilePath $program -ArgumentList $args_ -NoNewWindow -PassThru `
    -RedirectStandardOutput $log -RedirectStandardError "$log.err"
$null = $p.Handle
$p.WaitForExit()
Get-Content "$log.err" | Add-Content $log
Remove-Item -LiteralPath "$log.err"
Write-Host "exit $($p.ExitCode)"
exit $p.ExitCode
