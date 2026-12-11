# ROME VI (Rage Online Modding Engine VI): CNF Roleplay port

Private Windows compatibility-host source for ROME VI. This snapshot
contains the current CND host port, including the external-framework attachment,
launcher requirement, native keyboard/mouse handling and isolated Roleplay storage.
It contains no title executable, game assets, player saves, caches or credentials.
The upstream project's attribution and license are retained in
[the upstream README](docs/UPSTREAM-README.md) and [LICENSE](LICENSE).

This is a development source snapshot, not a declaration that all multiplayer
features are finished. The external client framework, game adapter, Lua runtime,
launcher and dedicated server are separately built components. Native phone
handset rendering and complete shared traffic/ownership handover remain unfinished.

## Build and test

Use Windows x64, the installed Rust toolchain named in `rust-toolchain.toml`,
the Windows SDK/DXC and C++ build tools. Close the game before compiling.

```powershell
cargo test --release --locked -p larp-hle --lib
cargo build --release --locked -p larp --features diagnostics,romevi-required
```

The executable is `target/release/larp.exe`. Runtime packaging names this
launcher-required executable `bin/larp-multiplayer.exe`; the working CLI name
does not determine its security or compatibility features. Launch through the
matching ROME VI launcher, which supplies the authenticated session and framework.
`packaging/bin/launch.ps1` records the runtime launch policy, not a complete
standalone game installation. Existing personal bindings and cache stay in the
runtime folder. F10/native preferences use a separate persistent local folder;
Roleplay progression is prepared in a fresh server-world namespace.

The host regression suite passed 125 tests with two optional tests ignored on
2026-12-07. The new persistent preference path also passed a two-run filesystem
test. Private in-game testing then verified retained 2560x1440/DLSS/Quality
settings after restart and server-confirmed Roleplay entry. The owner confirmed
the tested game worked. The guarded custom-resolution fix retains the native
render-pool overuse trap while allowing unused fixed pool capacity at lower sizes.

## Releases

Each push to `main` builds the game client and publishes it on the ROME VI portal's
Downloads page (`.github/workflows/release.yml`) under the next version: `major.minor` from
`Cargo.toml`, the patch after the last `v*` tag. The package is
`bin/larp-multiplayer.exe` (with `romevi-required`), `bin/launch.ps1`, the Agility SDK runtime
in `bin/D3D12/`, and the in-game framework built from romevi-server's `main`
(`framework/romevi-client.dll`, `framework/romevi-lua.dll`); `VERSION.txt` names both commits.
Patch notes are written from every commit by Claude Haiku 5.5, signed in by Workload Identity
Federation (no stored key; the IDs are in the workflow). Secrets: `PORTAL_RELEASE_TOKEN`,
`ROMEVI_SERVER_DEPLOY_KEY` (read-only deploy key of romevi-server).

## Update the base

Read [UPDATING-BASE.md](docs/UPDATING-BASE.md) before replacing the host.
An arbitrary unmodified upstream `larp.exe` does not provide the required
ROME VI hooks. Keep those integrations when merging a new base, then test the
matching host/framework pair before publishing a signed runtime update.

The exported source hashes are in [SOURCE-SNAPSHOT.json](docs/SOURCE-SNAPSHOT.json).
They identify input source files, including the original README now kept under
`docs/`; they are not executable signatures or evidence of complete gameplay QA.
