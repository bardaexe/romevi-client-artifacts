# Carrying ROME VI onto a new VODKA release

This runtime is VODKA (skuza-oss/vodka) with ROME VI's host integration on
top. The current base is **VODKA 0.5.5, commit `8c65543`**. Both VODKA and
the earlier ROME VI runtime descend from the CNF larp import
(`ce75e9b`, "base: upstream cnf src_3"); a file ROME VI changed lightly can
be carried with a three-way merge from that base, and the input layer, where
VODKA differs most, by purpose.

ROME VI keeps multiplayer and Lua out of the runtime: they are the external
framework (`romevi-client.dll`, built from romevi-server). The runtime only
offers the seam below.

## The seam

| Area | Where | Keep and check |
| --- | --- | --- |
| Launcher requirement | `apps/larp/src/run.rs`, `apps/larp/Cargo.toml` (`romevi-required`) | With the feature, `run --execute` (`launcher_started`) refuses to start without `ROMEVI_LAUNCHER_PIPE` and `ROMEVI_LAUNCHER_SECRET`, and then either `ROMEVI_ENABLED=1` (online: the framework then checks the live launcher session itself) or `ROMEVI_SINGLE_PLAYER=1` without `ROMEVI_ENABLED` or `ROMEVI_GAME_MODE` (the launcher's developer-mode single player, `launch.ps1 -SinglePlayer`: no framework, the saves in `data\`). |
| Attachment | `crates/larp-hle/src/romevi_host.rs`, `romevi_host/abi.rs`, called from `run.rs` after the last hook and before the title's threads | `HostV1` stays 96 bytes, `Regs` 72 and in the order of `larp_loader::callhook::Regs`; `HOST_VERSION` 1. Exports: `romevi_attach_host_v1`, `romevi_storage_context_v1`, `romevi_ui_v1`, `romevi_ui_bitmap_v1`, and the optional hooks `romevi_input_v1` and `romevi_present_v1`. The DLL is never unloaded. |
| Code hooks | `crates/larp-loader/src/callhook.rs` | `hook_entry`, `redirect_call` and ROME VI's `replace_call` (with its test); the host bounds every address to the mapped image and accepts registrations only during attachment. |
| Native UI state | `romevi_host.rs` `native_ui` | Bit 0 a title menu, pause, the map, or F10's or the framework's UI with the mouse; bit 1 the map; bit 2 the weapon/radio wheel. Read from VODKA's `mouselook` (`menu_or_paused`, `map_active`, `radial_wheel_active`). |
| UI and input | `romevi_host/ui/`, `modules/gameinput.rs` (`menu_input`), `modules/gameinput/mnk.rs` (`menu_open`, `pointer_taken`, `keys_taken`, `pointer_only`, `sample`, `window_message`), `mouselook.rs` (`ui_mode`) | The framework is asked first in each poll; while it has the keys the title and F10 get none, while it has the mouse the look, the title's menus' mouse and the bindings get none, the arrow shows and the wheel is the framework's. While it has the mouse alone (`pointer_only`), the bindings of the keys, the native actions of the keys (`menu_open` is the keyboard's) and the pad go on as on the title's menus: the cursor is free as with F6, and a button held when it lets go does nothing until let go (`SWALLOWED`). Wherever VODKA pauses the game's input for F10, the framework's capture must pause it too. |
| Overlay | `crates/larp-gpu/src/overlay.rs`, `overlay/bitmap.rs` | `show_bitmap`, `show_status_bitmap` (the bottom right `Status` place), `hide_status`, `ui_dpi`, `middle_row_at`; a bitmap goes through the same upload and copy as a text panel. |
| Present hook | `crates/larp-gpu/src/present_hook.rs`, the two presents (`host.rs` `Host::present`, `dlssfg.rs` `Presenting::show`) | Feature-neutral: the layer knows nothing of what the framework draws. Once a frame, on both present paths (frame generation's too), after the title's picture and planes and before the layer's panel, the back buffer is made a render target and `romevi_present_v1(const Present*)` is called: `size`, `version` 1, the `ID3D12Device`, the open `ID3D12GraphicsCommandList`, the back buffer (leave it in `RENDER_TARGET`), its `DXGI_FORMAT`, width, height, `color` (0 SDR, 1 HDR10 PQ), `paper_white` (nits) and `keep(context, object)`, which holds a D3D12 object until the list has run (retired like the panel's buffer). `Present` is 72 bytes. Without the export nothing changes (no extra barrier). The framework uses it for its web pages (romevi-server `crates/romevi-client/src/compose.rs`). |
| Input hook | `romevi_host/input_hook.rs`, `modules/gameinput.rs` (`menu_input`) | `romevi_input_v1(const Input*) -> u32` is asked before `romevi_ui_v1` in each poll with the keys, the mouse, the wheel and the DPI (`Input` 80 bytes, `version` 1; `flags` bit 0 F10 open, bit 1 not in front), and after its first 56 bytes the joined pad (`Pad`, 24 bytes: `gameinput.rs`'s button bits, the sticks). The answer's bit 0 joins `capturing`, bit 1 `pointer_capturing`, as the framework's own UI's do; bits 8 to 15 are the cursor's shape while it has the mouse (`cursor`, shown by `mnk.rs` `window_message`); other bits are ignored. |
| Streamed assets drive | `apps/larp/src/run.rs` (`mount_streamed_assets`, `assets_folder`), `crates/larp-hle/src/modules/files.rs` (`mount_at`) | Online (`ROMEVI_ENABLED=1`) the folder `ROMEVI_ASSETS_DIR` names when it is absolute, else `<ROMEVI_HOME>/assets/mount`, is made and mounted as `R:` after `G:` and `T:`, and `ROMEVI_ASSETS_DRIVE=R:` is set before the framework attaches; the framework gives the title its streamed files as `R:\<hash>\<name>`. Entry hooks may change argument registers (`Regs`), which the thunk restores before the routine runs (`an_entry_hook_can_change_an_argument`). |
| Online saves | `romevi_host/storage.rs` | `ROMEVI_GAME_MODE=free-roam` with `ROMEVI_SERVER_WORLD` (32 hex) gives each run a fresh `online/<world>/runs/<run>` data folder before any save provider starts; the derived cache is shared. There is no other online mode; developer single player sets no mode and keeps the data folder it is given (`data\`). |
| Preferences | `modules/xgamesave/preferences/`, `modules/xgamesave.rs`, `runtime.rs` (`settings_file`) | Only the containers `ROMEVI_PREFERENCE_CONTAINERS` names (and F10's `settings.ini`) live in `ROMEVI_PREFERENCES_DIR`, across runs; progress stays in the run's saves. A container followed by `=` and numbers (what the player agreed to on the page of terms, online only) is kept only while it holds nothing but those (`preferences/numbers.rs`); with none kept yet it is taken from the single-player saves. |
| Settings from the launcher | `crates/larp-hle/src/settings.rs` (`apply`, `change`, `reload`, `poll`, `status_text`), `settings/watch.rs`, `settings/file.rs` (`default_text`), `crates/larp-hle/Cargo.toml` and `apps/larp/Cargo.toml` (`layer-menu`), `modules/gameinput.rs` (`settings_menu_input`, `perf_key`), `larp-gpu` `overlay/perf.rs` (`set`) | The launcher writes `settings.ini` and `bindings.ini`; the runtime watches both and applies a change while the title runs, and writes `settings.status.json` beside `settings.ini`. VODKA's F10 menu (`settings/menu.rs`) and F9 stay in the source behind the `layer-menu` feature, which ROME VI's builds leave off: carry VODKA's menu changes into `menu.rs`, but keep its apply path in `settings.rs` (`apply`), and keep F9 and F10 going on to the title and the framework. `perf_overlay` is ROME VI's option for the panel's size. `bindings.ini`'s watch (`modules/gameinput/mnk.rs` `watch_bindings`, `BindingWatch`, `save_edit`) is VODKA's later one, carried onto ROME VI's single-lock store: on a base that has it, take VODKA's. |
| Online-only switches | `apps/larp/src/mods.rs` (`load_mods`), `weather.rs` (`install`), `hooks.rs` (`population`) | Under `romevi-required` each returns at once: no third-party native mods, no local weather schedule, the title's own crowd and traffic density. |
| Pipeline lifetime | `crates/larp-gpu/src/draw.rs` (`State::give_pipeline`, `bound_hold`, `kept_on`, `let_go_bound`, `flush_kept`, `KeptUnk`, `unflushed`), `pipeline/held.rs`, `pipeline/host.rs` (`HostPipeline::on_lists` and its `Drop`), `host.rs` (`Deferred::kept`, `HostList::keep`, `keep_batch`) | Whatever the new base changes in `State::bind`: the pipeline is held before `SetPipelineState` and until the next one is given, the host list's pipeline is lost to other work, or the list ends; that hold then goes to the list's holds unless they have it. Holds buffered for a list are never dropped when the state goes on to another list: they are retired and said (`draw: holds of a list that was not flushed`). A host pipeline a list was given is retired, not released on the spot, and said if a list still holds it (`pipeline: released while a list still has it bound`). If the base closes this itself, compare and keep the stronger. |
| Stall sampler | `crates/larp-loader/src/stall.rs` (new), `stacks.rs` (`every_stack`, `stacks_text`), `crash.rs` (`append_to_log`), `larp-gpu` `pipeline.rs` and `pipeline/make.rs` (`watchdog_feeds`), `larp-hle` `modules/d3d12x.rs` (its re-export), started in `apps/larp/src/run.rs` after `stacks_at_stall` | A file of its own beside VODKA's, so a base update carries it unchanged: it only reads the watchdog heartbeat (`hooks.rs` `watchdog_heartbeat`) and the feeder's count. Once a second, the title advanced when the heartbeat moved by more than the feeds since the last look (plus one uncounted feed); 10 s and 25 s without that, `crashes.log` gets `larp: stall N s without progress`, a `larp: stall frames:` line (the launcher reads both) and every thread's stack, same stacks once with their count. Keep: the feeder adds to the heartbeat and counts every feed in `FEEDS`; `stacks.rs` still splits the walk (`every_stack`) from the printing; the crash log is the file `log_crashes_to` names. |
| Frame rate line | `crates/larp-gpu/src/host.rs` (the report's `tracing::info!`) | The launcher reads the session's frame rate from the log: the line must keep the target `larp_gpu::host` and begin `<n> fps, <n> ms/frame`, as VODKA writes it. What follows is not read. |
| Package | `.github/workflows/release.yml`, `packaging/bin/launch.ps1`, `packaging/bin/prepare-shaders.ps1`, `scripts/get-runtimes.ps1`, `scripts/test-launch.ps1` | No VODKA launcher (`launcher/`), updater, `build-release.ps1` or `publish-mirror.ps1`. Runtimes from `get-runtimes.ps1` with pinned hashes; MFG and DLSSINT8 left out, DLSSRR listed in `runtimes.json` as optional. `launch.ps1`'s option table maps `options.ini` to VODKA's `LARP_*` variables: check each against the new base's names and values, and that `features.json` (`-WriteFeatures`) still describes them. |

## Steps

1. Import the new VODKA commit on a branch, without `launcher/`, its
   workflows, `scripts/build-release.ps1` and `scripts/publish-mirror.ps1`,
   and keep ROME VI's `.github/workflows/release.yml`, `packaging/`,
   `scripts/next-build.py` (and its test), `last-tag.sh`, `publish-to-portal.py`,
   `release-notes.py`, `.gitattributes` and this file. Keep VODKA's LICENSE,
   CHANGELOG and README (as `docs/UPSTREAM-README.md`). Export with
   `git -c core.autocrlf=false archive` so the files stay LF.
   Fetching from a VODKA clone brings its `v*` tags: delete them, or the
   patch notes of a channel's first build start from them.
2. Carry each row of the seam. `git merge-file` against the previous base
   does the small files; for the input layer, find VODKA's F10 checks
   (`MENU_OPEN`, `f10_open`, `menu_open`, `ui_mode`) and give the framework's
   capture the same effect.
3. Check that the supported game build is still
   `b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93`
   (Series X 1.0.2.1), the build the framework's game adapter
   (`romevi-game/src/image.rs`) targets.
4. Test and build:
   ```powershell
   cargo test --release --locked -p larp-hle -p larp-loader --lib
   cargo build --release --locked -p larp --features romevi-required
   ```
   and in romevi-server `cargo test --locked -p romevi-client -p romevi-script-plugin`.
5. In the game, with the framework and a server: launcher start and exit,
   joining the world, the framework's menus (keyboard, mouse, wheel,
   dismissal, focus loss), F10 beside them, the map and the weapon wheel,
   preferences kept across two runs, fresh saves per run, and two clients
   seeing each other.

Lua resources and the dedicated server need no change for a base update that
keeps the host ABI. The network protocol is 10.
