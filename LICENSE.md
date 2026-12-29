# ROME VI game runtime: license

This repository is a port of VODKA (by skuza and contributors), a fork of larp, with ROME VI's
host integration added. Copyright (c) their authors and, for the changes, 2026 ROME VI and the
ROME VI contributors: see `NOTICE.md`.

## 1. License

Every path in this repository is free software: you can redistribute it and/or modify it
under the terms of the GNU General Public License as published by the Free Software
Foundation, either version 3 of the License, or (at your option) any later version
(`LICENSE`), with the additional terms in `ADDITIONAL-TERMS.md` for the changes made by the
ROME VI contributors.

It is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even
the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.

The complete source of every published build is in this repository at the tag of that build;
each package's `SOURCE.txt` names the commits it was built from, and the ROME VI portal's
Licenses page (https://portal.romevi.net/licenses) says where to get them.

## 2. Vendored libraries under their own licenses

| Path | License |
|---|---|
| `crates/larp-gpu/d3d12ma/` | MIT (`crates/larp-gpu/d3d12ma/LICENSE.txt`) |
| `crates/larp-gpu/src/nis/` | MIT (`crates/larp-gpu/src/nis/LICENSE.txt`) |
| `crates/larp-overlay/assets/*.ttf` | SIL OFL 1.1 (`crates/larp-overlay/assets/OFL.txt`) |
| `third-party/libdeflate-1.27/` | MIT (`third-party/libdeflate-1.27/COPYING`) |
| `third-party/opus-1.5.2/` | BSD-3-Clause (`third-party/opus-1.5.2/COPYING`) |

## 3. Not in this repository

The ROME VI framework that this runtime can load (`ROMEVI_CLIENT_DLL`) is a separate work with
its own license; it is reached only through the interface in
`crates/larp-hle/src/romevi_host/abi.rs`. The graphics runtimes fetched at install (Direct3D
12 Agility SDK, DLSS, Streamline, FidelityFX, XeSS, SDL3 and others) keep their vendors'
licenses, saved beside them. No game files are included.

## 4. Names

"ROME VI" and the ROME VI logos are not licensed by the above. "VODKA" and "larp" are their
authors' names.

Each source file names its license in its first lines (`SPDX-License-Identifier`), except VODKA's
shader translator (`crates/larp-shader/`, `crates/larp-gpu/src/shader_cache.rs`), kept byte for byte
and under the same license;
`scripts/license-map.toml` is this map in the form the check in CI reads.
