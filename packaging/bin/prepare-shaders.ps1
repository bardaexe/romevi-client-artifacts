# Copyright (c) 2026 ROME VI and the ROME VI contributors.
# SPDX-License-Identifier: GPL-3.0-or-later

# Prepares ROME VI's game client's shaders before a launch: translates the game's shaders into the
# shader cache (its shaders\ folder; the cache is the launcher's folder for the build's channel,
# ROMEVI_CACHE_DIR, else the package's cache\), and with -Pipelines also builds their Direct3D 12
# pipelines, so the first minutes in the world do not wait for them. The ROME VI launcher runs it
# from a build's Shaders settings, or before Play when the player asks for that.
#
# It runs bin\larp-multiplayer.exe prepare-shaders through launch.ps1, with the same folders and
# options.ini switches as a launch, so what it prepares is what the game looks for. Progress goes
# to the output as `PROGRESS done/total` lines, and the last line says what was prepared. It does
# not need the launcher's session, and the game must not be running (it uses the same cache).
# -Jobs sets the worker threads (default: chosen from the processors and memory).
param(
    [switch]$Pipelines,
    [ValidateRange(0, 256)][int]$Jobs = 0
)
$ErrorActionPreference = 'Stop'
& (Join-Path $PSScriptRoot 'launch.ps1') -PrepareShaders -Pipelines:$Pipelines -Jobs $Jobs
exit $LASTEXITCODE
