# ROME VI game runtime: license

This repository is a port of VODKA (by skuza and contributors), a fork of larp, with ROME VI's
host integration added. Copyright (c) their authors and, for the changes, 2026 ROME VI and the
ROME VI contributors: see `NOTICE.md`.

## 1. License

Every path in this repository is free software: you can redistribute it and/or modify it
under the terms of the GNU General Public License as published by the Free Software
Foundation, either version 3 of the License, or (at your option) any later version
(`LICENSE`).

It is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even
the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.

The complete source of every published build is in this repository at the tag of that build;
each package's `SOURCE.txt` names the commits it was built from, and the ROME VI portal's
Licenses page (https://portal.romevi.net/licenses) says where to get them.

## 2. Vendored libraries under their own licenses

| Path | License |
|---|---|
| `crates/larp-gpu/d3d12ma/` | MIT (`crates/larp-gpu/d3d12ma/LICENSE.txt`) |
| `third-party/libdeflate-1.27/` | MIT (`third-party/libdeflate-1.27/COPYING`) |
| `third-party/opus-1.5.2/` | BSD-3-Clause (`third-party/opus-1.5.2/COPYING`) |

Code taken from MIT-licensed projects and built into GPL files keeps its MIT notice, which the
GPL allows: VI-Ultrawide (`crates/larp-ultrawide/`, Copyright (c) 2026 PicaroDL) and the others
that `NOTICE.md` lists with their notices.

## 3. Not in this repository

The ROME VI framework that this runtime can load (`ROMEVI_CLIENT_DLL`) is built from the
romevi-server repository, under the GNU General Public License, version 3 or later, too; it is
reached through the interface in `crates/larp-hle/src/romevi_host/abi.rs`. The graphics runtimes fetched at install (Direct3D
12 Agility SDK, DLSS, Streamline, FidelityFX, XeSS, SDL3 and others) keep their vendors'
licenses, saved beside them. No game files are included.

## 4. Names

The names "ROME VI" and "Rage Online Modding Engine VI" and the ROME VI logos are not licensed
by the above: see `TRADEMARKS.md`. "VODKA", "larp" and the names of the other projects credited
in `NOTICE.md` are their authors' names.

Each source file names its license in its first lines (`SPDX-License-Identifier`);
`scripts/license-map.toml` is this map in the form the check in CI reads.
