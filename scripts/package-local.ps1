# Copyright (c) 2026 ROME VI and the ROME VI contributors.
# SPDX-License-Identifier: GPL-3.0-or-later

<#
.SYNOPSIS
Builds the game client and the framework on this PC and puts them together as a package, the way
the Client release workflow does, for the ROME VI launcher's custom build (Developer mode › Add
your own build). The launcher plays the package where it is: build again, press Play again.

.DESCRIPTION
The package (default: package\ in this repository) holds what a channel build's ZIP holds:
bin\larp-multiplayer.exe (this repository's runtime, built with romevi-required), bin\launch.ps1,
bin\prepare-shaders.ps1, bin\features.json, bin\runtimes.json, bin\shader-replace, the runtimes
from get-runtimes.ps1 (downloaded the first time only), and
framework\romevi-client.dll, framework\romevi-lua.dll and framework\nui\ (romevi-nui.exe, the
browser engine that draws the pages of a server's resources, NUI, with the GStreamer libraries
and plugins that play their sound and video) from a romevi-server checkout. GStreamer comes
from the checkout's scripts\Get-GStreamer.ps1 (downloaded and checked the first time only).
Nothing else in the package is touched: its game settings (preferences\), cache, saves, logs and
options.ini stay between runs. Close the game first: a running one holds its files.

.PARAMETER Out
The package folder. Default: package\ in this repository (ignored by git).

.PARAMETER Server
The romevi-server checkout the framework is built from. Default: ..\romevi-server beside this
repository, else romevi-server\ inside it (where CI checks it out).

.PARAMETER SkipGame
Keep the package's game client as it is; build only the framework.

.PARAMETER SkipFramework
Keep the package's framework as it is; build only the game client.

.PARAMETER SkipNui
Do not build romevi-nui.exe (the first build takes about half an hour; later ones are quick).
The package keeps the one it has; without one the game runs, and resources' pages are not shown.

.PARAMETER NoMedia
Build romevi-nui.exe without sound and video (no GStreamer): pages play no <audio> or <video>.

.PARAMETER Runtimes
Download the runtimes again, though the package has them.

.PARAMETER Mod
Also make the mod package, package-mod\ in this repository: ROME VI for other game
runtimes, from the framework in the package. It holds mods\romevi.dll, the one file for a
runtime's mods folder, and home\versions\<version>\, what goes into ROME VI's home. The
romevi.dll of a local mod package takes only versions signed with this PC's own key
(target\mod-local-key.txt, made the first time); releases are signed by the portal.

.EXAMPLE
.\scripts\package-local.ps1
.\scripts\package-local.ps1 -SkipGame -Mod   # the framework and the mod package
.\scripts\package-local.ps1 -SkipGame        # a framework change only
#>
param(
    [string]$Out = (Join-Path $PSScriptRoot '..\package'),
    [string]$Server,
    [switch]$SkipGame,
    [switch]$SkipFramework,
    [switch]$SkipNui,
    [switch]$NoMedia,
    [switch]$Runtimes,
    [switch]$Mod
)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
# The same runtimes as the release (RUNTIMES in .github/workflows/release.yml).
$components = 'D3D12', 'DLSS', 'Streamline', 'FSR', 'XeSS', 'SDL3'
# Listed as optional installs in bin\runtimes.json (OPTIONAL_RUNTIMES in release.yml).
$optional = 'DLSSRR'

if (-not $Server) {
    $Server = @((Join-Path $repo '..\romevi-server'), (Join-Path $repo 'romevi-server')) |
        Where-Object { Test-Path (Join-Path $_ 'Cargo.toml') } | Select-Object -First 1
}
if ((-not $SkipFramework -or $Mod) -and -not ($Server -and (Test-Path (Join-Path $Server 'Cargo.toml')))) {
    throw 'No romevi-server checkout found: pass -Server <folder>, or -SkipFramework.'
}

# Where cargo puts a workspace's release build: CARGO_TARGET_DIR when it is set.
function Get-Release([string]$workspace) {
    $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $workspace 'target' }
    Join-Path $target 'release'
}

# The workspace's pinned Rust (rust-toolchain.toml), always for MSVC as on CI: on a PC whose
# default host is GNU (MinGW), rustup would pick the GNU build of that version, which cannot link
# the game client (D3D12MemAlloc: undefined reference to IID_IUnknown).
function Get-Toolchain([string]$workspace) {
    $file = Join-Path $workspace 'rust-toolchain.toml'
    $channel = if (Test-Path $file) { [regex]::Match((Get-Content -Raw $file), 'channel\s*=\s*"([^"]+)"').Groups[1].Value }
    if (-not $channel) { $channel = 'stable' }
    "$channel-x86_64-pc-windows-msvc"
}

function Invoke-Cargo([string]$where, [string[]]$arguments) {
    $toolchain = Get-Toolchain $where
    Push-Location $where
    try {
        & cargo "+$toolchain" @arguments
        if ($LASTEXITCODE -ne 0) {
            throw "cargo $($arguments -join ' ') failed in $where (Rust $toolchain; install it with: rustup toolchain install $toolchain)"
        }
    } finally { Pop-Location }
}

if (-not $SkipGame) {
    Write-Host 'Building the game client (larp, romevi-required)...'
    Invoke-Cargo $repo @('build', '--release', '-p', 'larp', '--features', 'romevi-required')
}
if (-not $SkipFramework) {
    Write-Host "Building the framework in $Server..."
    Invoke-Cargo $Server @('build', '--release', '--locked', '-p', 'romevi-client', '-p', 'romevi-script-plugin')
    # The pages (NUI): a program of its own beside the game, with the Servo engine inside.
    $nui = (-not $SkipNui) -and (Test-Path (Join-Path $Server 'crates\romevi-nui'))
    # Sound and video in pages: GStreamer, fetched by the checkout's own script, which also sets
    # what cargo needs to find it (PKG_CONFIG, PATH) in this session.
    $media = $nui -and (-not $NoMedia) -and (Test-Path (Join-Path $Server 'scripts\Get-GStreamer.ps1'))
    $nuiRuntime = Join-Path $Server 'target\nui-runtime'
    if ($media) {
        Write-Host 'Fetching GStreamer (sound and video in pages)...'
        if (Test-Path $nuiRuntime) { Remove-Item -Recurse -Force $nuiRuntime }
        & (Join-Path $Server 'scripts\Get-GStreamer.ps1') -Runtime $nuiRuntime
    }
    if ($nui) {
        Write-Host 'Building the NUI host (romevi-nui, Servo; the first build takes about half an hour)...'
        $features = if ($media) { 'media' } else { 'engine' }
        Invoke-Cargo $Server @('build', '--release', '--locked', '-p', 'romevi-nui', '--features', $features)
    }
}

$bin = Join-Path $Out 'bin'
$framework = Join-Path $Out 'framework'
New-Item -ItemType Directory -Force $bin, $framework | Out-Null
$Out = (Resolve-Path $Out).Path

if (-not $SkipGame) {
    # apps/larp's program is vodka.exe; the launcher starts larp-multiplayer.exe.
    Copy-Item (Join-Path (Get-Release $repo) 'vodka.exe') (Join-Path $bin 'larp-multiplayer.exe') -Force
    Copy-Item (Join-Path $repo 'packaging\bin\launch.ps1'), (Join-Path $repo 'packaging\bin\prepare-shaders.ps1') $bin -Force
    # What the package offers the launcher (launch.ps1 writes it, with Windows PowerShell as the launcher runs it).
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $bin 'launch.ps1') -WriteFeatures (Join-Path $bin 'features.json')
    if ($LASTEXITCODE -ne 0) { throw 'launch.ps1 -WriteFeatures failed' }
    # build.rs compiles the replacement shaders below the checkout, not CARGO_TARGET_DIR.
    $shaders = Join-Path $repo 'target\shader-replace'
    if (-not (Test-Path $shaders)) { throw 'No replacement shaders were built (target\shader-replace).' }
    $placed = Join-Path $bin 'shader-replace'
    if (Test-Path $placed) { Remove-Item -Recurse -Force $placed }
    Copy-Item -Recurse $shaders $placed
    # Retired replacements (RETIRED in crates/larp-gpu/src/retired_shaders.rs) are not shipped.
    $source = Get-Content -Raw (Join-Path $repo 'crates\larp-gpu\src\retired_shaders.rs')
    $retired = [regex]::Match($source, '(?s)const RETIRED.*?\];').Value
    foreach ($name in [regex]::Matches($retired, '"([0-9a-f]{16}\.[a-z]+)"') | ForEach-Object { $_.Groups[1].Value }) {
        Get-ChildItem -Path $placed -Filter "$name.*" -ErrorAction SilentlyContinue | Remove-Item -Force
    }
}
if (-not $SkipFramework) {
    $release = Get-Release $Server
    Copy-Item (Join-Path $release 'romevi_client.dll') (Join-Path $framework 'romevi-client.dll') -Force
    Copy-Item (Join-Path $release 'romevi_script_plugin.dll') (Join-Path $framework 'romevi-lua.dll') -Force
    if ($nui) {
        # framework\nui\: the program with what it loads. An older package's framework\romevi-nui.exe goes.
        $nuiFolder = Join-Path $framework 'nui'
        if (Test-Path $nuiFolder) { Remove-Item -Recurse -Force $nuiFolder }
        New-Item -ItemType Directory -Force $nuiFolder | Out-Null
        if ($media) { Copy-Item -Recurse -Force (Join-Path $nuiRuntime '*') $nuiFolder }
        Copy-Item (Join-Path $release 'romevi-nui.exe') $nuiFolder -Force
        # The small program the launcher starts the overlay by; a framework from before it has none.
        $starter = Join-Path $release 'romevi-nui-start.exe'
        if (Test-Path $starter) { Copy-Item $starter $nuiFolder -Force }
        Remove-Item -Force (Join-Path $framework 'romevi-nui.exe') -ErrorAction SilentlyContinue
    }
}

# The runtimes the program loads, downloaded once (checked against pinned hashes and signers).
if ($Runtimes -or -not (Test-Path (Join-Path $bin 'dlss'))) {
    Write-Host 'Fetching the runtimes...'
    & (Join-Path $PSScriptRoot 'get-runtimes.ps1') -Destination $bin -Components $components
}
& (Join-Path $PSScriptRoot 'get-runtimes.ps1') -Manifest (Join-Path $bin 'runtimes.json') -Components $components -Optional $optional

foreach ($file in 'bin\larp-multiplayer.exe', 'bin\launch.ps1', 'framework\romevi-client.dll', 'framework\romevi-lua.dll') {
    if (-not (Test-Path (Join-Path $Out $file))) { throw "The package has no $file yet: run once without -Skip switches." }
}

# The mod package: the same framework, signed with this PC's own key, and the one file that finds it.
if ($Mod) {
    Write-Host 'Building the mod package...'
    $modOut = Join-Path $repo 'package-mod'
    $keyFile = Join-Path $repo 'target\mod-local-key.txt'
    New-Item -ItemType Directory -Force (Split-Path $keyFile) | Out-Null
    Invoke-Cargo $Server @('build', '--release', '--locked', '-p', 'romevi-mod', '--example', 'sign')
    $sign = Join-Path (Get-Release $Server) 'examples\sign.exe'
    $public = & $sign key $keyFile
    if ($LASTEXITCODE -ne 0) { throw 'The mod package has no key to sign with.' }
    $env:ROMEVI_MOD_KEY = $public
    try { Invoke-Cargo $Server @('build', '--release', '--locked', '-p', 'romevi-mod') }
    finally { Remove-Item env:ROMEVI_MOD_KEY }

    if (Test-Path $modOut) { Remove-Item -Recurse -Force $modOut }
    # Each local package is newer than the one before.
    $modVersion = Get-Date -Format '0.0.yyyyMMddHHmmss'
    $versionFolder = Join-Path $modOut "home\versions\$modVersion"
    New-Item -ItemType Directory -Force $versionFolder, (Join-Path $modOut 'mods') | Out-Null
    # framework\home is the client package's own log and settings: not a part of a version.
    New-Item -ItemType Directory -Force (Join-Path $versionFolder 'framework') | Out-Null
    Get-ChildItem $framework | Where-Object { $_.Name -ne 'home' } |
        Copy-Item -Recurse -Destination (Join-Path $versionFolder 'framework')
    Copy-Item (Join-Path (Get-Release $Server) 'romevi.dll') (Join-Path $modOut 'mods')
    & $sign manifest $keyFile $versionFolder $modVersion
    if ($LASTEXITCODE -ne 0) { throw 'The mod package could not be signed.' }
    Write-Host "Mod package ready: $modOut"
}

Write-Host ''
if (-not (Test-Path (Join-Path $framework 'nui\romevi-nui.exe')) -and -not (Test-Path (Join-Path $framework 'romevi-nui.exe'))) {
    Write-Host 'Note: the package has no framework\nui\romevi-nui.exe; the pages (NUI) of resources will not be shown.'
}
Write-Host "Package ready: $Out"
Write-Host 'In the ROME VI launcher (Developer mode): Builds › Add your own build › choose this folder, then Play.'
