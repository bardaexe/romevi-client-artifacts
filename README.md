# ROME VI game client runtime (VODKA port)

ROME VI (Runtime Online Modding Engine VI) is a multiplayer mod: players join a
dedicated server's free-roam world, and what happens there comes from the
resources the server owner adds. This repository is the Windows game runtime
the ROME VI launcher starts. It is a port of
[VODKA](https://github.com/skuza-oss/vodka) 0.9.2 (by skuza, a fork of `larp`),
with ROME VI's host integration added. VODKA's own README, with its
attribution and credits, is kept in [docs/UPSTREAM-README.md](docs/UPSTREAM-README.md).

It contains no title executable, game assets, player saves, caches or
credentials. Supply your own copy of the Xbox Series title (build 1.0.2.1).

## Requirements

- **An NVIDIA GeForce RTX card.** AMD Radeon cards from the RX 6000 series on
  are experimental in VODKA: they may crash, show missing textures or fail to
  start. Intel cards are not supported.
- Windows 10 or 11 x64, an x86-64-v3 CPU with AVX2, and a Direct3D 12 driver
  with Shader Model 6.6 and Resource Binding Tier 3. Hardware ray tracing
  needs DXR.
- The ROME VI launcher. The program refuses to start without its session.

## What ROME VI adds to VODKA

| Area | Where |
| --- | --- |
| Launcher requirement: the `romevi-required` build starts only with the launcher's session (`ROMEVI_LAUNCHER_PIPE`, `ROMEVI_LAUNCHER_SECRET`), online with the framework (`ROMEVI_ENABLED=1`) or, for developers, as the plain game without it (`ROMEVI_SINGLE_PLAYER=1`, `launch.ps1 -SinglePlayer`, saves in `data\`) | `apps/larp/src/run.rs` (`launcher_started`), `packaging/bin/launch.ps1` |
| The external framework (`romevi-client.dll`) attached through the versioned host ABI before the title starts: bounded reads, entry hooks, call redirects and call replacement inside the verified image | `crates/larp-hle/src/romevi_host.rs`, `romevi_host/abi.rs`, `crates/larp-loader/src/callhook.rs` (`replace_call`) |
| The framework's UI: text panels and bitmaps drawn by the overlay, keyboard, pointer and wheel routed to it, the game's input paused while it has them | `romevi_host/ui/`, `crates/larp-gpu/src/overlay/external.rs` and `overlay/bitmap.rs`, `modules/gameinput.rs`, `modules/gameinput/mnk.rs`, `mouselook.rs` |
| A fresh save namespace for each online run, per server world; the shader cache stays shared | `romevi_host/storage.rs` |
| The game's settings (`settings.ini`) kept across online runs, apart from saves | `modules/xgamesave/preferences/`, `modules/xgamesave.rs`, `runtime.rs` |
| The game's settings changed from the launcher while the game runs: `settings.ini` watched and applied live, `settings.status.json` written beside it; the keys of VODKA's F10 menu, performance panel and alerts left out (cargo feature `layer-menu`, off), so F7, F9, F10 and F11 reach the game and the framework | `crates/larp-hle/src/settings.rs` (`reload`, `apply`, `status_text`), `settings/watch.rs`, `modules/gameinput.rs` |
| The mouse and keyboard keys changed from the launcher while the game runs: `bindings.ini` watched, in-game edits merged with the file on disk | `modules/gameinput/mnk.rs` (`watch_bindings`, `save_edit`) |

Online (the `romevi-required` build), what would make one player's world
differ from another's, or run unvetted native code in the game, is off:
third-party `mods\` DLLs and ASIs, the weather schedule fix
(`LARP_WEATHER_FIX`), the rain fix (`LARP_RAIN_FIX`) and the crowd and traffic density sliders. VODKA's
built-in ultrawide support stays.

## Build and test

Use Windows x64 with the Rust toolchain in `rust-toolchain.toml` (MSVC
target), Visual Studio Build Tools with the C++ x64 workload, and the
Windows SDK (its DXC compiles the replacement shaders).

If rustup's default host is GNU (`rustup show` says `windows-gnu`), the pinned
version resolves to its GNU build and linking fails (`undefined reference to
IID_IUnknown` in D3D12MemAlloc). Use the MSVC build for this folder:
`rustup override set 1.98.1-x86_64-pc-windows-msvc` (the version in
`rust-toolchain.toml`). `scripts/package-local.ps1` always builds with MSVC.

```powershell
cargo test --release --locked -p larp-hle -p larp-loader --lib
cargo build --release --locked -p larp --features romevi-required
```

The program is `target/release/vodka.exe`; the package names it
`bin/larp-multiplayer.exe`. The shaders are compiled into
`target/shader-replace` below the checkout.

## Package

`.github/workflows/release.yml` builds the package when it is run by hand on `main` (Release) or `dev` (Dev)
and publishes it on the ROME VI portal's Downloads page:

- `bin/larp-multiplayer.exe`, `bin/launch.ps1` (how the launcher starts it,
  with the start options of `options.ini`), `bin/prepare-shaders.ps1`
  (shader preparation before a launch) and `bin/shader-replace/`;
- `bin/features.json` (what the package offers the launcher: the live
  settings, the performance overlay's sizes, the options of `options.ini`
  with their values, and that the shader cache is the folder the launcher
  names in `ROMEVI_CACHE_DIR`, one for each channel, else the package's own
  `cache\`, and that `launch.ps1 -SinglePlayer` starts the plain game for
  the launcher's developer mode) and `bin/runtimes.json` (each runtime file with its
  version, hash, source and signer, required or optional);
- the runtimes `scripts/get-runtimes.ps1` downloads from their publishers
  and checks against pinned SHA-256 hashes and signers: the Direct3D 12
  Agility SDK, DLSS, Streamline, FidelityFX, XeSS and SDL3;
- `framework/romevi-client.dll`, `framework/romevi-lua.dll` and
  `framework/nui/` (`romevi-nui.exe`, the browser engine, Servo, that draws
  the pages of a server's resources over the game, with the GStreamer
  libraries and plugins that play their sound and video, and their
  licences), built from romevi-server. GStreamer comes from its own
  packages, checked against pinned SHA-256 hashes by romevi-server's
  `scripts/Get-GStreamer.ps1`; only open codecs are shipped, and AAC sound
  is decoded by Windows;
- the licenses and credits: `LICENSE` (the GNU General Public License),
  `LICENSE.md`, `ADDITIONAL-TERMS.md`, `NOTICE.md`, `SOURCE.txt` (the
  runtime and framework commits of the build), `licenses/` (the vendored
  libraries' notices and a `THIRD-PARTY-LICENSES` file for each program),
  and `framework/LICENSE`, `framework/NOTICE.md` and `framework/LICENSES/`
  for the framework.

VODKA's launcher and updater are not built or shipped, and nothing in the
package contacts VODKA's update servers. The ROME VI launcher installs and
updates the client.

`scripts/test-launch.ps1` tests `launch.ps1` with a pretend package: each
option of `options.ini`, the rejected keys and values, `features.json`, the
shader cache folder, `-SinglePlayer` (no framework, no online variables,
the saves in `data\`) and the one-time move of the frame-rate cap into
`settings.ini`.

### Testing a change without a release

`scripts/package-local.ps1` builds the same package on this PC, in
`package/` (ignored by git), from this checkout and a romevi-server checkout
beside it (`-Server <folder>` for another). The runtimes are downloaded the
first time only; `-SkipGame` or `-SkipFramework` rebuilds one half. In the
ROME VI launcher, with Developer mode on, **Builds › Add your own build**
and choose that folder: the launcher plays it where it is, so build again and
press Play again. Nothing is uploaded, and the launcher never changes the
folder's program files.

Carrying ROME VI onto a newer VODKA: [docs/UPDATING-BASE.md](docs/UPDATING-BASE.md).

A run that failed is gone on with by "Re-run failed jobs" or by a new run of the same commit: what is
built and tested of that very commit already is taken from the earlier run (`scripts/part.py`), and only
the rest is done. Nothing is published before the tests of its commits passed, on Dev either.

A build that went out on Release also becomes a GitHub release on the tag `v<version>`
(`scripts/github-release.py`): the portal's notes, its `romevi-game-windows.zip` and `SHA256SUMS.txt`. When that
job fails, the portal's release stands: "Re-run failed jobs" makes the GitHub release, and running it again
is safe. Dev builds get none.

## License

The game runtime is free software under the GNU General Public License,
version 3 or later, as VODKA and larp are: see [LICENSE](LICENSE) (the
license text), [LICENSE.md](LICENSE.md) (which paths it covers; the vendored
libraries keep their own licenses) and [ADDITIONAL-TERMS.md](ADDITIONAL-TERMS.md)
(credits kept, changed versions marked, no rights in the ROME VI name for
ROME VI's own changes). Each binary release is published with the complete
source of that build: the package's `SOURCE.txt` names the runtime and
framework commits, tagged in their repositories.

## Credits

[NOTICE.md](NOTICE.md) credits VODKA, larp and every project VODKA credits
(copied whole from [docs/UPSTREAM-README.md](docs/UPSTREAM-README.md)), the
vendored libraries, and lists the files ROME VI changed. Each package also
has a `THIRD-PARTY-LICENSES` file for the Rust libraries it is built with.
Contributions are welcome under the same license: see
[CONTRIBUTING.md](CONTRIBUTING.md).

## Trademarks

"ROME VI" and the ROME VI logos are not licensed by the GNU General Public
License or any other license here. ROME VI is not affiliated with, approved
or endorsed by the publisher of the game it works with.
