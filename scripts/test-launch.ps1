# Copyright (c) 2026 ROME VI and the ROME VI contributors.
# SPDX-License-Identifier: GPL-3.0-or-later

<#
.SYNOPSIS
Tests packaging\bin\launch.ps1 without the game: what each options.ini key sets, that an unknown
key or value stops the launch, the features.json it writes, the shader cache folder (the
launcher's ROMEVI_CACHE_DIR, else the package's cache\), -SinglePlayer (no framework and no online
variables, the saves in data\), and the one-time move of the frame-rate cap into settings.ini.

.DESCRIPTION
Builds a pretend package in a temporary folder (empty game and framework files; hostname.exe as
the program for -PrepareShaders) and runs launch.ps1 there with Windows PowerShell, as the
launcher does. Throws on the first failure; prints `launch.ps1: all checks passed` otherwise.
#>
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$root = Join-Path ([IO.Path]::GetTempPath()) ('romevi-launch-test-' + [guid]::NewGuid().ToString('N'))
$pkg = Join-Path $root 'package'
$game = Join-Path $root 'game'
$bin = Join-Path $pkg 'bin'
New-Item -ItemType Directory -Force $bin, $game, (Join-Path $pkg 'framework') | Out-Null
Copy-Item (Join-Path $repo 'packaging\bin\launch.ps1'), (Join-Path $repo 'packaging\bin\prepare-shaders.ps1') $bin
Copy-Item (Join-Path $env:SystemRoot 'System32\hostname.exe') (Join-Path $bin 'larp-multiplayer.exe')
New-Item -ItemType File (Join-Path $game 'game_scarlett_master.exe'), (Join-Path $pkg 'framework\romevi-client.dll') | Out-Null
Set-Content (Join-Path $pkg 'game-dir.txt') $game
$ini = Join-Path $pkg 'options.ini'
$launch = Join-Path $bin 'launch.ps1'

function Fail([string]$why) { throw "launch.ps1: $why" }

# Runs launch.ps1 with `$arguments`; its output lines and exit code.
function Invoke-Launch([string[]]$arguments) {
    # Its errors come on stderr: kept as lines, not thrown here.
    $ErrorActionPreference = 'Continue'
    $out = & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launch @arguments 2>&1
    [pscustomobject]@{ Lines = @($out | ForEach-Object { "$_" }); Code = $LASTEXITCODE }
}

# The variables and arguments launch.ps1 -Check prints for `$options` (lines of options.ini).
function Get-Launch([string[]]$options) {
    Set-Content $ini $options
    $r = Invoke-Launch @('-Check')
    if ($r.Code -ne 0) { Fail "options.ini [$($options -join '; ')] failed: $($r.Lines -join ' ')" }
    $vars = @{}
    $arguments = ''
    foreach ($line in $r.Lines) {
        if ($line -like 'args: *') { $arguments = $line.Substring(6) }
        elseif ($line -match '^(LARP_[A-Z0-9_]+)=(.*)$') { $vars[$Matches[1]] = $Matches[2] }
    }
    [pscustomobject]@{ Vars = $vars; Args = $arguments }
}

function Assert-Throws([string[]]$options, [string]$says) {
    Set-Content $ini $options
    $r = Invoke-Launch @('-Check')
    if ($r.Code -eq 0) { Fail "options.ini [$($options -join '; ')] was taken" }
    if (($r.Lines -join ' ') -notlike "*$says*") { Fail "options.ini [$($options -join '; ')]: no '$says' in: $($r.Lines -join ' ')" }
}

try {
    # Nothing set: the fixed folders, no option's variable, the intro skipped.
    $base = Get-Launch @()
    foreach ($name in 'LARP_LOG', 'LARP_CACHE_DIR', 'LARP_DATA_DIR', 'LARP_DLSS_PATH', 'LARP_SHADER_REPLACE', 'LARP_MNK_BINDINGS') {
        if (-not $base.Vars.ContainsKey($name)) { Fail "$name is not set" }
    }
    if ($base.Vars.ContainsKey('LARP_FRAME_RATE')) { Fail 'LARP_FRAME_RATE is set: the cap is settings.ini''s now' }
    if ($base.Vars.Count -ne 9) { Fail "expected the 9 fixed variables, got $($base.Vars.Keys -join ', ')" }
    if ($base.Args -notlike 'run *--execute -- -skipToIIS') { Fail "arguments: $($base.Args)" }

    # The shader cache: the package's own cache\ when started by hand, else the launcher's folder
    # for the channel (ROMEVI_CACHE_DIR); a relative one is the package's.
    if ($base.Vars['LARP_CACHE_DIR'] -ne (Join-Path $pkg 'cache')) { Fail "LARP_CACHE_DIR by hand is $($base.Vars['LARP_CACHE_DIR'])" }
    $shared = Join-Path $root 'shader-cache\dev'
    try {
        $env:ROMEVI_CACHE_DIR = $shared
        $got = Get-Launch @()
        if ($got.Vars['LARP_CACHE_DIR'] -ne $shared) { Fail "LARP_CACHE_DIR with ROMEVI_CACHE_DIR is $($got.Vars['LARP_CACHE_DIR'])" }
        $env:ROMEVI_CACHE_DIR = '  '
        if ((Get-Launch @()).Vars['LARP_CACHE_DIR'] -ne (Join-Path $pkg 'cache')) { Fail 'a blank ROMEVI_CACHE_DIR is not the package''s cache' }
        $env:ROMEVI_CACHE_DIR = 'elsewhere'
        if ((Get-Launch @()).Vars['LARP_CACHE_DIR'] -ne (Join-Path $pkg 'elsewhere')) { Fail 'a relative ROMEVI_CACHE_DIR is not inside the package' }
    } finally {
        Remove-Item env:ROMEVI_CACHE_DIR -ErrorAction SilentlyContinue
    }

    # Each key, as its variable or argument.
    $cases = @(
        @('resolution = 2560x1600', 'LARP_RESOLUTION', '2560x1600'),
        @('ultrawide = on', 'LARP_ULTRAWIDE', '1'),
        @('vsync = on', 'LARP_VSYNC', '1'),
        @('tearing = off', 'LARP_NO_TEARING', '1'),
        @('hide_pipeline_banner = on', 'LARP_HIDE_PIPELINE_BANNER', '1'),
        @('game_language = pt-br', 'LARP_GAME_LANGUAGE', 'pt-BR'),
        @('dlss_preset = m', 'LARP_DLSS_PRESET', 'M'),
        @('async_compute = off', 'LARP_ASYNC_COMPUTE', '0'),
        @('lazy_pipelines = on', 'LARP_LAZY_PIPELINES', '1'),
        @('gpu_crash_details = on', 'LARP_D3D12_DRED', '1'),
        @('rendering_threads = 6', 'LARP_SUBRENDER_WORKERS', '6'),
        @('mip_bias = -0.5', 'LARP_MIP_BIAS', '-0.5'),
        @('mip_bias = auto-soft', 'LARP_MIP_BIAS', 'auto-soft'),
        @('texture_cache_mb = 3000', 'LARP_KEPT_MIPS_MB', '3000'),
        @('dstorage_cache_gb = 0', 'LARP_DSTORAGE_CACHE_GB', '0'),
        @('ds_input = native', 'LARP_DUALSENSE', 'native'),
        @('ds_input = sdl', 'LARP_DS_SDL', '1'),
        @('ds_triggers = off', 'LARP_DS_TRIGGERS', '0'),
        @('ds_trigger_strength = weak', 'LARP_DS_TRIGGER_STRENGTH', 'weak'),
        @('ds_lightbar = amber', 'LARP_DS_LIGHTBAR', 'amber'),
        @('ds_haptics = off', 'LARP_DS_HAPTICS', '0'),
        @('overlay_theme = preset=obsidian, accent=F97316', 'LARP_OVERLAY_THEME', 'preset=obsidian;accent=f97316')
    )
    foreach ($c in $cases) {
        $got = Get-Launch @("; a comment", $c[0])
        if ($got.Vars[$c[1]] -cne $c[2]) { Fail "$($c[0]): $($c[1]) is '$($got.Vars[$c[1]])', not '$($c[2])'" }
    }
    # The default of every key sets nothing.
    foreach ($c in $cases) {
        $key = ($c[0] -split '=')[0].Trim()
        $got = Get-Launch @("$key = default")
        if ($got.Vars.Count -ne 9) { Fail "$key = default set $($got.Vars.Keys -join ', ')" }
    }
    foreach ($c in @(@('ultrawide = off', 'LARP_ULTRAWIDE'), @('tearing = on', 'LARP_NO_TEARING'), @('game_language = auto', 'LARP_GAME_LANGUAGE'), @('ds_lightbar = dynamic', 'LARP_DS_LIGHTBAR'))) {
        if ((Get-Launch @($c[0])).Vars.ContainsKey($c[1])) { Fail "$($c[0]) set $($c[1])" }
    }

    # A DLSS preset NVIDIA removed is the default, never a stopped launch.
    if ((Get-Launch @('dlss_preset = E')).Vars.ContainsKey('LARP_DLSS_PRESET')) { Fail 'dlss_preset = E set LARP_DLSS_PRESET' }

    # The arguments.
    $got = Get-Launch @('stream_budget = 2000', 'card_budget = 6000', 'intro = play')
    if ($got.Args -notlike '*--stream-budget 2000 --card-budget 6000 --') { Fail "arguments: $($got.Args)" }
    if ($got.Args -like '*-skipToIIS*') { Fail 'intro = play still skips the intro' }

    # -SinglePlayer: the plain game. No framework (none needed), none of the online variables (only
    # the launcher's pipe and secret, the secret never printed), the single-player saves in data\,
    # the same shader cache, options and arguments.
    Set-Content $ini 'vsync = on'
    $dll = Join-Path $pkg 'framework\romevi-client.dll'
    $secret = 'ab' * 32
    $online = @{ ROMEVI_LAUNCHER_PIPE = '\\.\pipe\romevi-test'; ROMEVI_LAUNCHER_SECRET = $secret; ROMEVI_SERVER = '127.0.0.1:30120'
        ROMEVI_TELEMETRY = '1'; ROMEVI_GAME_MODE = 'free-roam'; ROMEVI_SERVER_WORLD = 'a' * 32; ROMEVI_PAGES_STRICT_HANDLES = '1'
        ROMEVI_CACHE_DIR = $shared; ROMEVI_SINGLE_PLAYER = '1' }
    try {
        foreach ($k in $online.Keys) { Set-Item "env:$k" $online[$k] }
        Remove-Item -LiteralPath $dll
        $r = Invoke-Launch @('-Check', '-SinglePlayer')
        if ($r.Code -ne 0) { Fail "-SinglePlayer -Check failed: $($r.Lines -join ' ')" }
        $vars = @{}
        foreach ($line in $r.Lines) { if ($line -match '^((LARP|ROMEVI)_[A-Z0-9_]+)=(.*)$') { $vars[$Matches[1]] = $Matches[3] } }
        if ($vars['LARP_DATA_DIR'] -ne (Join-Path $pkg 'data')) { Fail "single player's LARP_DATA_DIR is $($vars['LARP_DATA_DIR'])" }
        if ($vars['LARP_CACHE_DIR'] -ne $shared) { Fail "single player's LARP_CACHE_DIR is $($vars['LARP_CACHE_DIR'])" }
        if ($vars['LARP_VSYNC'] -ne '1') { Fail 'single player does not take options.ini' }
        $romevi = @($vars.Keys | Where-Object { $_ -like 'ROMEVI_*' } | Sort-Object)
        $want = @('ROMEVI_LAUNCHER_PIPE', 'ROMEVI_LAUNCHER_SECRET', 'ROMEVI_PREFERENCE_CONTAINERS', 'ROMEVI_PREFERENCES_DIR', 'ROMEVI_SINGLE_PLAYER')
        if (($romevi -join ',') -ne ($want -join ',')) { Fail "single player's ROMEVI_ variables: $($romevi -join ', ')" }
        if ($vars['ROMEVI_PREFERENCE_CONTAINERS'] -like '*:Player*') { Fail 'single player shares the online container of the terms' }
        if ($vars['ROMEVI_SINGLE_PLAYER'] -ne '1' -or $vars['ROMEVI_LAUNCHER_SECRET'] -ne '(set)') { Fail 'single player''s switch or secret line' }
        if (($r.Lines -join ' ') -like "*$secret*") { Fail '-Check printed the launcher''s secret' }
        if ($r.Lines -notcontains 'framework: none') { Fail "single player names a framework: $($r.Lines -join ' ')" }
        if (($r.Lines | Where-Object { $_ -like 'args: *' }) -notlike 'args: run *--execute -- -skipToIIS') { Fail 'single player''s arguments' }
        # Online without the framework stops; with it, the online variables and no single-player switch.
        $r = Invoke-Launch @('-Check')
        if ($r.Code -eq 0 -or ($r.Lines -join ' ') -notlike '*client DLL*') { Fail 'online started without the framework' }
        $r = Invoke-Launch @('-Check', '-SinglePlayer', '-Multiplayer')
        if ($r.Code -eq 0) { Fail '-SinglePlayer with -Multiplayer was taken' }
        New-Item -ItemType File $dll | Out-Null
        $r = Invoke-Launch @('-Check')
        if ($r.Code -ne 0) { Fail "online -Check failed: $($r.Lines -join ' ')" }
        foreach ($line in 'ROMEVI_ENABLED=1', 'ROMEVI_GAME_MODE=free-roam', "LARP_DATA_DIR=$(Join-Path $pkg 'data-online')", "framework: $dll") {
            if ($r.Lines -notcontains $line) { Fail "online -Check lacks $line" }
        }
        if (-not @($r.Lines | Where-Object { $_ -like 'ROMEVI_PREFERENCE_CONTAINERS=*;7952987A:Player=190,191,200,1200,*' }).Count) { Fail 'online does not keep what the player agreed to' }
        if (@($r.Lines | Where-Object { $_ -like 'ROMEVI_SINGLE_PLAYER=*' }).Count) { Fail 'online keeps ROMEVI_SINGLE_PLAYER' }
    } finally {
        foreach ($k in $online.Keys) { Remove-Item "env:$k" -ErrorAction SilentlyContinue }
        if (-not (Test-Path -LiteralPath $dll)) { New-Item -ItemType File $dll | Out-Null }
    }

    # Unknown keys and values stop the launch, naming what is taken.
    Assert-Throws @('no_such_option = 1') 'not an option'
    Assert-Throws @('vsync') 'not an option'
    Assert-Throws @('vsync = maybe') 'vsync is default, off, on; not maybe'
    Assert-Throws @('resolution = 3440x1440') 'not 3440x1440'
    Assert-Throws @('stream_budget = 0') 'a number from 1 to 9999999 (MB)'
    Assert-Throws @('stream_budget = 12.5') 'not 12.5'
    Assert-Throws @('mip_bias = 9') 'a number from -4 to 4'
    Assert-Throws @('rendering_threads = 12') 'not 12'
    Assert-Throws @('overlay_theme = preset=neon') 'a theme'
    Assert-Throws @('overlay_theme = accent=#f97316') 'a theme'
    # The old frame-rate key is still taken (and moves into settings.ini once, below).
    $null = Get-Launch @('frame_rate = 30')

    # features.json: every option above is listed with its values, and each listed value is taken.
    $features = Join-Path $root 'features.json'
    $r = Invoke-Launch @('-WriteFeatures', $features)
    if ($r.Code -ne 0) { Fail "-WriteFeatures failed: $($r.Lines -join ' ')" }
    $f = Get-Content -Raw $features | ConvertFrom-Json
    if ($f.format -ne 1 -or -not $f.settings_live -or -not $f.bindings_live -or $f.menu_keys -or -not $f.prepare_shaders) { Fail 'features.json flags' }
    if (($f.perf_overlay -join ',') -ne 'off,simple,advanced') { Fail 'features.json perf_overlay' }
    if ($f.cache_from_launcher -ne $true) { Fail 'features.json cache_from_launcher' }
    if ($f.single_player -ne $true) { Fail 'features.json single_player' }
    $keys = @($f.options.PSObject.Properties.Name)
    foreach ($c in $cases) {
        $key = ($c[0] -split '=')[0].Trim()
        if ($keys -notcontains $key) { Fail "features.json lacks $key" }
    }
    foreach ($key in 'stream_budget', 'card_budget', 'intro') { if ($keys -notcontains $key) { Fail "features.json lacks $key" } }
    $most = ($keys | ForEach-Object { @($f.options.$_.values).Count } | Measure-Object -Maximum).Maximum
    for ($i = 0; $i -lt $most; $i++) {
        $lines = foreach ($key in $keys) { $values = @($f.options.$key.values); "$key = $($values[$i % $values.Count])" }
        $null = Get-Launch $lines
    }
    foreach ($key in $keys) {
        $o = $f.options.$key
        if ($o.default_is -and @($o.values) -notcontains $o.default_is) { Fail "$key's default_is is not one of its values" }
    }

    # The frame-rate cap moves into settings.ini once: options.ini's value, where the file says default.
    $settings = Join-Path $pkg 'preferences\7952987A\settings.ini'
    New-Item -ItemType Directory -Force (Split-Path $settings) | Out-Null
    $text = "; Frame-rate cap.`nframe_rate = default`ngamma = 20`n"
    [IO.File]::WriteAllText($settings, $text)
    Set-Content $ini 'frame_rate = 30'
    $r = Invoke-Launch @('-Check')
    if ([IO.File]::ReadAllText($settings) -cne $text) { Fail '-Check changed settings.ini' }
    $r = Invoke-Launch @('-PrepareShaders')
    $after = [IO.File]::ReadAllText($settings)
    if ($after -cne "; Frame-rate cap.`nframe_rate = 30`ngamma = 20`n") { Fail "settings.ini after the move: $after" }
    if (-not (Test-Path (Join-Path $pkg 'preferences\frame-rate-in-settings'))) { Fail 'no marker after the move' }
    # Once: a cap the player sets back to default stays default.
    [IO.File]::WriteAllText($settings, $text)
    $null = Invoke-Launch @('-PrepareShaders')
    if ([IO.File]::ReadAllText($settings) -cne $text) { Fail 'the cap moved twice' }

    # prepare-shaders.ps1: the same environment, the prepare-shaders command on the game's folder.
    Set-Content $ini 'vsync = on'
    $prepare = Join-Path $bin 'prepare-shaders.ps1'
    $ErrorActionPreference = 'Continue'
    $out = & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $prepare -Pipelines -Jobs 3 2>&1
    if (($out -join ' ') -notlike '*preparing its shaders and pipelines*') { Fail "prepare-shaders.ps1: $($out -join ' ')" }
    # It prepares into the launcher's folder when it names one, and makes it.
    $env:ROMEVI_CACHE_DIR = $shared
    try {
        $out = & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $prepare 2>&1
    } finally {
        Remove-Item env:ROMEVI_CACHE_DIR -ErrorAction SilentlyContinue
    }
    if (($out -join ' ') -notlike "*into $shared*") { Fail "prepare-shaders.ps1 with ROMEVI_CACHE_DIR: $($out -join ' ')" }
    if (-not (Test-Path -LiteralPath $shared -PathType Container)) { Fail "prepare-shaders.ps1 did not make $shared" }

    Write-Host 'launch.ps1: all checks passed'
} finally {
    Remove-Item -Recurse -Force $root -ErrorAction SilentlyContinue
}
# Every check passed (a failed one throws). The pretend program's own exit code is not this script's.
exit 0
