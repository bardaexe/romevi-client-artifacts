# ROME VI game runtime: notices and credits

Copyright (c) 2026 ROME VI and the ROME VI contributors, for ROME VI's changes. The runtime
itself is the work of the VODKA, larp and earlier authors credited below.

ROME VI (Runtime Online Modding Engine VI) is not affiliated with, approved or endorsed by the
publisher of the game it works with. All game names and marks belong to their owners.

This file is shipped inside every game client package.

## License of this component

Every path in this repository is under the GNU General Public License, version 3 or later
(`LICENSE`, the map in `LICENSE.md`, and `ADDITIONAL-TERMS.md` for ROME VI's changes), except
the vendored libraries listed below, which keep their own licenses. The complete source of
every published build is in this repository at the tag of that build; the package's
`SOURCE.txt` names the commits.

## Where this runtime comes from

This repository is a port of **VODKA** by skuza and contributors
(https://github.com/skuza-oss/vodka), version 0.9.2 (commit `330ec30`), later versions as
merged, with ROME VI's host integration added. VODKA is a fork of **larp** (CNF build). VODKA's
own README is kept in `docs/UPSTREAM-README.md`.

| Project and authors | What is used | License |
|---|---|---|
| **VODKA** by skuza and contributors, https://github.com/skuza-oss/vodka | The code base this runtime is a port of | GPL-3.0-or-later |
| **larp** (CNF build) and its contributors, and upstream **larpcity/larp** (LarpCity) | VODKA's own base, and the improvements VODKA and ROME VI ported from upstream (for example the mods folder, `apps/larp/src/mods.rs`; USB haptics; the pipeline manifest, `crates/larp-gpu/src/pipeline/manifest.rs`; the fence wait) | GPL-3.0-or-later |
| **AutumnSoftwares** | The first import of the host port into this repository (7 December 2026) | GPL-3.0-or-later |
| The projects whose code VODKA took, as its credits below say: **VIctory**, **Darner**, **Community Enhanced larp**, **VI-Ultrawide**, **OceanDrive**, **GIMZZY**, **DropItLikeItsHot**, **MiniXS**, **Boxon**; and **Universal MFG-Unlocker**, downloaded on demand | As VODKA's credits say | As each says |
| **VIda** and **ZiZc3's VI-Patch** (https://github.com/ZiZc3/VI-Patch), by way of Darner | The post-processing strips (depth of field, vignette, dark edges): `crates/larp-shader/src/emit/postfx.rs`, `crates/larp-game/src/hooks.rs` | As Darner carries them (GPL-3.0-or-later) |
| **Darner / bandaid** | HDR output: `crates/larp-gpu/src/hdr.rs`; the hot-guard of `crates/larp-gpu/src/watch.rs` | GPL-3.0-or-later |
| **larp-weather-fix** by sov87, https://github.com/sov87/larp-weather-fix | Commit `4a675df`: the weather fix, `apps/larp/src/weather.rs` and its hooks in `crates/larp-game/src/hooks.rs` | GPL-3.0-or-later |
| **SAS CNF LARP LAUNCHER** 1.4.2 by SASKOMANDO (commit `3c3ed03`), by way of larpcity/larp #3362 | A title hook fix: `apps/larp/src/hooks.rs`, `crates/larp-game/src/hooks.rs` | GPL-3.0 |
| **jaxe** by MrEikka | XeSS frame generation: `crates/larp-gpu/src/xefg.rs`, from `crates/jaxe-gpu/src/xefg.rs` | GPL-3.0 |
| **DropItLikeItsHot** (DILIH) by RicerBoy | Culling first, `crates/larp-gpu/src/cullfirst.rs`, and the filled texture levels, `crates/larp-gpu/src/texevents.rs` | GPL-3.0-or-later |
| **VI-Ultrawide** by outcome, https://github.com/outcome/VI-Ultrawide | Version 0.1.9 (commit `2368fc4`), built in as `crates/larp-ultrawide/` | MIT, Copyright (c) 2026 PicaroDL (notice below) |
| **ROME VI and the ROME VI contributors** | The host integration and the changes listed below | GPL-3.0-or-later |

## VODKA's credits

Copied unchanged from VODKA's README (`docs/UPSTREAM-README.md`, "License and credits"):

VODKA is licensed under **GPL-3.0-or-later**. Third-party source retains its upstream notices. Publish each binary release alongside equivalent access to the complete corresponding source for that exact build at no additional charge, including its build scripts, shader sources, and launcher sources when applicable. See [LICENSE](LICENSE) and [GPLv3 section 6](https://www.gnu.org/licenses/gpl-3.0.html#section6).

- **VIctory**, by Marvisak and contributors, provides the original Xbox Series compatibility layer. [VIctory](https://github.com/Marvisak/VIctory).
- **XCL**, by ivall and contributors, served as a reference for title behavior. The resulting fixes were written in VIctory's code. [XCL](https://github.com/ivall/xcl).
- **[@frizzynero](https://github.com/nerofrizzy)** (GitHub nerofrizzy) contributed the ideas and implementation behind the shader cache write fallback and opt-in sun-shadow tile packing adapted from [Whiskey v0.1.1](https://github.com/nerofrizzy/Whiskey/releases/tag/v0.1.1).
- **[oVolkra](https://github.com/skuza-oss/vodka/pull/991)** corrected the layout of 3D texture mip levels across depth blocks in VODKA and [LarpCity](https://github.com/larpcity/larp/pull/4123).
- **[wh0am-i](https://github.com/skuza-oss/vodka/pull/1314)** contributed the design for retaining warm pipeline lists across configurations.
- **[borxR](https://github.com/skuza-oss/vodka/pull/1324)** contributed save read size checks.
- **[YCX81](https://github.com/skuza-oss/vodka/pull/1327)** contributed launcher diagnostics for fatal missing imports.
- **[CreativeNa](https://github.com/skuza-oss/vodka/issues/1323)** reported a compiler compatibility problem in two replacement shaders.
- **[VGLALALA](https://github.com/VGLALALA/vodka-rdna/pull/63)** identified five pixel shaders for the optional Radeon discard workaround.
- **[joshdude/PengVIn](https://git.gtahub.st/joshdude/PengVIn)** (GPL-3.0-or-later) provided the basis for Linux PCIe and Resizable BAR diagnostics, log search that ignores ANSI escape sequences, and the sharded texture layout cache.
- **[larp-more-better](https://github.com/larp-more-better/larp-more-better)** (GPL-3.0-or-later): **EmanuelErnesto** provided single-pass mip-0 detiling and direct plain-file DirectStorage reads (larp-more-better PR #219). VODKA also adapted v0.6.3's small-buffer packing, streaming category floors and graphics presets (the latter also from recompdev/tequila v0.3.0, `49973e7`). Later ports include resource cleanup, frame timing and descriptor waits from v0.8.0.
- **[larpalpatin/LarpCeption](https://github.com/larpalpatin/LarpCeption)** v2 (REA's `super4-gpu-only`, `35bfab6`, GPL-3.0-or-later) originated dynamic LPT scheduling with ready-phase hoisting, the lighting splits and the phase 11 scene/water/SSR split. VODKA adapted this work via **[cuddlyblanket/larp-frontier](https://git.gtahub.st/cuddlyblanket/larp-frontier)** and larp-more-better. See [Frontier's credits](https://git.gtahub.st/cuddlyblanket/larp-frontier/src/commit/2d1a38811dfb9806b04db75a51a4eaf5ba389fcc/CREDITS.md).
- **[mythical](https://git.gtahub.st/cuddlyblanket/larp-frontier/commit/96e6ddc141e05df91d8282e8d45e2327834d3d66)** wrote the screen-space reflection ray pre-pass and idle LDS read rules in larpcity/larp #4059 (GPL-3.0-or-later). VODKA adapted the rules in `whole.rs` and `idle_lds_reads.rs` via Frontier, SousaTrashBin/larp (`959b4f0`) and [VGLALALA/vodka-rdna #39](https://github.com/VGLALALA/vodka-rdna/pull/39).
- **[MrEikka/jaxe](https://git.gtahub.st/MrEikka/jaxe)** provided the XeSS frame generation port's source (`crates/jaxe-gpu/src/xefg.rs`, GPL-3.0), cube range checks via ByBogdy and half-float rounding and tests (`735b23a27d`, ported by @notgoodatstocks in #4879).
- **[ka1qux/Clancy](https://github.com/ka1qux/clancy-larp)** provided the translation manifest framework, per-profile output digests and script frame layout. **LinkoArts** contributed the entity search recovery used by the script guard.
- **[megafist-dragon](https://github.com/skuza-oss/vodka/pull/468)** contributed local shadow rules via recompdev/tequila. [Frontier credits affluentlizard](https://git.gtahub.st/cuddlyblanket/larp-frontier/commit/d46b4937e5addbca2390cfe41917d8e7376a2a9c) for its related plain-visibility shadow atlas fix. VODKA packs visibility and class together and uses the filter normalization from [Zedjones](https://github.com/skuza-oss/vodka/pull/4057).
- **[iws322112](https://github.com/larpcity/larp/pull/183)** contributed the facial animation shader adapted via lucasreis1 and vodka-rdna #51.
- **[geektechniquestudios](https://github.com/larpcity/larp/pull/2998)** developed the fog tile bounds fix, ported to VODKA by **[rinsrevenge](https://github.com/skuza-oss/vodka/pull/404)**.
- **Darner**, by TrustNo1 and contributors, provided mouse and keyboard bindings, 1:1 mouse look, map and menu hooks, and post-processing shader/hook strips (`depth_of_field`, `vignette`, `aim_vignette`, `dark_edges`, originally by way of VIda and ZiZc3's VI-Patch) ported from `v2026.12.04.01`. Darner also provided the benchmark baseline. [Darner](https://git.gtahub.st/TrustNo1/Darner).
- **larp (CNF build)** and its contributors provided the direct source base for this fork. Upstream author [roystonfernz21](https://github.com/roystonfernz21).
- **Community Enhanced larp** (`gamingwithhomie/larp`) and its contributors provided several ported correctness, stability, performance, and screen-effect toggles (save recovery, indirect-record validation, BC7 dictionary decoding, GPU buffer sync/readback, `Wait32BitValueX` mask, Chapter 1 hang fix, upload deduplication, VRAM/RT/query optimizations, and PR #591 screen-effect wiring). [gamingwithhomie/larp](https://github.com/gamingwithhomie/larp).
- **VI-Ultrawide**, by outcome, provides ultrawide and any-resolution support with a scaled HUD (v0.1.9, built in as `crates/larp-ultrawide`). [outcome/VI-Ultrawide](https://github.com/outcome/VI-Ultrawide).
- **Universal MFG-Unlocker** (`dashdogy/MFG-Unlocker`), downloaded on demand with pinned SHA-256 verification by the launcher and `scripts/get-runtimes.ps1`, unlocks native Streamline DLSS Frame Generation on RTX 20/30/40 GPUs. [dashdogy/MFG-Unlocker](https://github.com/dashdogy/MFG-Unlocker).
- **OceanDrive**, by SpaYco and contributors (GPL-3.0), provided async depth-tested geometry / depth-only / shadow / quad-mask PSO compilation, slow PSO stall diagnostics, Series S native TAAU upscaler fallback, and automatic NVIDIA shader-heap profile setup. [OceanDrive](https://oceanport.site/SpaYco/OceanDrive).
- **Upstream `larpcity/larp`** contributors (GPL-3.0-or-later) provided dozens of ported CPU/GPU/DXR/shader/correctness improvements integrated across `v0.3.0`–`v0.4.0` (including `#930`, `#1017`, `#1092`, `#1127`, `#1140`, `#1400`, `#1403`, `#1418`, `#1432`, `#1436`, `#1437`, `#1444`, `#1447`, `#1459`, `#1465`, `#1477`, `#1526`, `#1549`, `#1585`, `#1640`, `#1679`, `#1684`, `#1700`, `#1712`, `#1713`, `#1716`, `#1717`, `#1719`, `#1735`, `#1755`, `#1769`, `#1774`, `#1818`, `#1820`, `#1837`, `#1860`, `#1864`, `#1874`, `#1965`, `#2458`, `#3096`, `#3121`, `#3145`, `#3251`, `#3531`). [larpcity/larp](https://github.com/larpcity/larp).
- **GIMZZY** (`GimzzyLarpSrcV3.0.0`, GPL-3.0-or-later) provided the audio crackling fix suite (MMCSS `"Pro Audio"` + `THREAD_PRIORITY_TIME_CRITICAL`, x86_64 MXCSR FTZ+DAZ denormal flushing, 60 ms XMA decoded-ahead lead buffer, pooled XMA/Opus buffers, non-blocking refill, 50 ms dry-hold), RAM/VRAM leak & settle-hitch cures (`drivercache` NVIDIA DXCache working-set trimmer, `sweepfree`, `cardwait`, placed-view shape ring & descriptor normalization), GPU overlap/RT improvements (`sendprep`, `placeline`, `LARP_RT_FAST_TRACE`), and `larp-shader` passes (`meshexact`, `interphigh`, `f16native`).
- **[Chris346logo/dualsense-ps5-parity](https://github.com/Chris346logo/dualsense-ps5-parity)** 1.3 (GPL-3.0-or-later) provided the DualSense haptics, controller speaker, engine haptics, rumble and trigger work.
- **twinsticks** integrated and extended it for VODKA: Bluetooth haptics, touchpad, light bar, button remapping, prompts that follow the device in use and the low-memory reservation.
- **lobomfz** documented the light bar's effect target and the haptics mix group (VIctory-xmem #273). **vingt-2/dualsense-companion** (MIT), **egormanga/SAxense** and **Nielk1's TriggerEffectGenerator** informed the Bluetooth audio and trigger formats.
- **DropItLikeItsHot** (DILIH, `RicerBoy/DropItLikeItsHot`, GPL-3.0-or-later) provided `LARP_FILLED_LEVELS` (`#764`) and `DILIH_CULL_FIRST` (`cullwatch`), ported as `cullfirst` (`LARP_CULL_FIRST`) to wait for depth-pyramid and culling pipelines.
- **MiniXS** (`Androtim/MiniXS`, GPL-3.0-or-later) and **Boxon** (`CaullenOmdahl/Boxon`, GPL-3.0-or-later) provided the `descriptor::remake` / `with_host_or_pending` fixes (`#469`/`#471`) and 64-way address-striped `watch.rs` + 4 KiB dirty tracking + 2 MiB `cold_skip` + hybrid `frame.rs` spin-sleep + dynamic MMCSS `"Games"` worker boost (`MiniXS #482`).

## Vendored libraries

| Library | Where | License |
|---|---|---|
| D3D12 Memory Allocator, Copyright (c) 2019-2026 Advanced Micro Devices, Inc. | `crates/larp-gpu/d3d12ma/` | MIT (`LICENSE.txt`, `NOTICES.txt` beside it; shipped in `licenses/`) |
| libdeflate 1.27, Copyright 2016 Eric Biggers, Copyright 2024 Google LLC | `third-party/libdeflate-1.27/` | MIT (`COPYING`) |
| Opus 1.5.2, Copyright 2001-2023 Xiph.Org, Skype Limited, Octasic and others | `third-party/opus-1.5.2/` | BSD-3-Clause (`COPYING`) |
| NVIDIA Image Scaling (NIS), Copyright (c) NVIDIA Corporation | `crates/larp-gpu/src/nis/` | MIT (`LICENSE.txt` beside it; shipped in `licenses/`) |
| The Archivo fonts of the overlay | `crates/larp-overlay/assets/` | SIL Open Font License 1.1 (`OFL.txt` beside them; shipped in `licenses/`) |
| VI-Ultrawide v0.1.9 by outcome | `crates/larp-ultrawide/` | MIT, Copyright (c) 2026 PicaroDL (notice below); `CREDITS.txt` kept and shipped |
| The Rust libraries in `Cargo.lock` | Built into the program | Their own licenses: `THIRD-PARTY-LICENSES` in each package (generated at build time by `cargo about`) |

Not in this repository, downloaded at install by `scripts/get-runtimes.ps1` with pinned
hashes, each with its license file beside it: Direct3D 12 Agility SDK, DLSS, Streamline,
FidelityFX, XeSS, SDL3 (Zlib), Universal MFG-Unlocker (MIT), and for older NVIDIA cards
dlssg_for_sm86 by sdli1995 (https://github.com/sdli1995/dlssg_for_sm86, published without a
license file).

## ROME VI's changes

Each changed file says so in its first lines ("Changed by the ROME VI contributors, 2026"); the
files ROME VI added carry its copyright line. What each change does is in `README.md` ("What
ROME VI adds to VODKA") and `docs/UPDATING-BASE.md`.

Files of VODKA changed by ROME VI:

- `apps/larp/src/hooks.rs`
- `apps/larp/src/mods.rs`
- `apps/larp/src/rain.rs`
- `apps/larp/src/run.rs`
- `apps/larp/src/weather.rs`
- `crates/larp-game/src/settings.rs`
- `crates/larp-gpu/src/dlssfg.rs`
- `crates/larp-gpu/src/draw.rs`
- `crates/larp-gpu/src/host.rs`
- `crates/larp-gpu/src/lib.rs`
- `crates/larp-gpu/src/overlay.rs`
- `crates/larp-gpu/src/overlay/advisor.rs`
- `crates/larp-gpu/src/overlay/copy.rs`
- `crates/larp-gpu/src/overlay/places.rs`
- `crates/larp-gpu/src/pipeline.rs`
- `crates/larp-gpu/src/pipeline/blobs.rs`
- `crates/larp-gpu/src/pipeline/host.rs`
- `crates/larp-gpu/src/pipeline/make.rs`
- `crates/larp-gpu/tests/v072_cache_compat.rs`
- `crates/larp-hle/src/lib.rs`
- `crates/larp-hle/src/modules/d3d12x.rs`
- `crates/larp-hle/src/modules/gameinput.rs`
- `crates/larp-hle/src/modules/gameinput/mnk.rs`
- `crates/larp-hle/src/modules/xgamesave.rs`
- `crates/larp-hle/src/modules/xgamesave/async_tests.rs`
- `crates/larp-hle/src/modules/xgamesave/layout.rs`
- `crates/larp-hle/src/modules/xgamesave/order.rs`
- `crates/larp-hle/src/modules/xgamesave/read_tests.rs`
- `crates/larp-hle/src/mouselook.rs`
- `crates/larp-hle/src/native_actions.rs`
- `crates/larp-hle/src/runtime.rs`
- `crates/larp-hle/src/settings.rs`
- `crates/larp-hle/src/settings/file.rs`
- `crates/larp-hle/src/settings/menu.rs`
- `crates/larp-hle/src/settings/menu/mouse.rs`
- `crates/larp-hle/src/settings/menu/tests.rs`
- `crates/larp-loader/src/callhook.rs`
- `crates/larp-loader/src/crash.rs`
- `crates/larp-loader/src/lib.rs`
- `crates/larp-loader/src/stacks.rs`
- `crates/larp-overlay/src/theme.rs`
- `scripts/get-runtimes.ps1`

The files under `crates/larp-shader/` and `crates/larp-gpu/src/shader_cache.rs` are VODKA's, byte for byte
(`docs/UPDATING-BASE.md`, Shader translation table). They carry no line of ours, not even the license's.
From VODKA's launcher only two data files are taken: `crates/larp-gpu/src/overlay/vram-model.json` and
`crates/larp-overlay/assets/theme.css`.

Files added by ROME VI (and, for the first host port, AutumnSoftwares):

- `crates/larp-gpu/src/overlay/bitmap.rs`
- `crates/larp-gpu/src/overlay/external.rs`
- `crates/larp-gpu/src/pipeline/held.rs`
- `crates/larp-gpu/src/pipeline/in_crash.rs`
- `crates/larp-gpu/src/present_hook.rs`
- `crates/larp-hle/src/modules/xgamesave/preferences.rs`
- `crates/larp-hle/src/modules/xgamesave/preferences/numbers.rs`
- `crates/larp-hle/src/modules/xgamesave/preferences/policy.rs`
- `crates/larp-hle/src/romevi_host.rs`
- `crates/larp-hle/src/romevi_host/abi.rs`
- `crates/larp-hle/src/romevi_host/input_hook.rs`
- `crates/larp-hle/src/romevi_host/storage.rs`
- `crates/larp-hle/src/romevi_host/storage/preferences.rs`
- `crates/larp-hle/src/romevi_host/ui.rs`
- `crates/larp-hle/src/romevi_host/ui/bitmap.rs`
- `crates/larp-hle/src/romevi_host/ui/keyboard.rs`
- `crates/larp-hle/src/settings/watch.rs`
- `crates/larp-loader/src/crash_detail.rs`
- `crates/larp-loader/src/stall.rs`
- `crates/larp-loader/tests/crash_report.rs`
- `packaging/bin/launch.ps1`
- `packaging/bin/prepare-shaders.ps1`
- `scripts/check-licenses.py`
- `scripts/github-release.py`
- `scripts/last-tag.sh`
- `scripts/next-build.py`
- `scripts/package-local.ps1`
- `scripts/part.py`
- `scripts/publish-to-portal.py`
- `scripts/release-notes.py`
- `scripts/test-launch.ps1`
- `scripts/test_github_release.py`
- `scripts/test_next_build.py`
- `scripts/test_part.py`
- `scripts/test_publish_to_portal.py`

## License texts

The GPL is in `LICENSE`. The vendored libraries' texts are beside them (`LICENSE.md`) and in
each package's `licenses/` folder.

### MIT: VI-Ultrawide

> MIT License
>
> Copyright (c) 2026 PicaroDL
>
> Permission is hereby granted, free of charge, to any person obtaining a copy
> of this software and associated documentation files (the "Software"), to deal
> in the Software without restriction, including without limitation the rights
> to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
> copies of the Software, and to permit persons to whom the Software is
> furnished to do so, subject to the following conditions:
>
> The above copyright notice and this permission notice shall be included in all
> copies or substantial portions of the Software.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
> IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
> FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
> AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
> LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
> OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
> SOFTWARE.
