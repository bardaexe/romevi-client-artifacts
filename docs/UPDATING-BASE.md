# Carrying ROME VI integrations into a new base

The host exposes a small external-framework boundary; multiplayer and Lua do not
need to be compiled into its ordinary game implementation. The current port
still requires these integration points when the upstream base changes:

| Area | Source | Preserve and verify |
| --- | --- | --- |
| Authenticated launch | `apps/larp/src/run.rs`, with the external framework's launcher-session verifier | Build with `romevi-required`; retain the startup requirement and matching framework verification of the live launcher session. |
| External attachment | `crates/larp-hle/src/romevi_host.rs` and `romevi_host/abi.rs` | Pass the mapped image identity and bounded host functions before starting title threads; keep ABI/layout guards and retained DLL lifetime. |
| UI and input | `romevi_host/ui/`, GPU menu bridge and game input routes | Render framework frames, route keyboard/pointer/wheel, and release capture after dismissal, failure and focus changes. |
| World storage | `romevi_host/storage.rs` and `storage/` | Establish a fresh online save namespace before saves/title threads start; retain the shared derived graphics cache. |
| Local preferences | `modules/xgamesave/preferences/`, `modules/xgamesave.rs`, `runtime.rs` | Route only launcher-allowlisted native containers and F10 settings to persistent local storage; keep mission progress out. |

The launcher supplies `ROMEVI_PREFERENCES_DIR`, an initial local preference
source and an explicit title/container allowlist. These are local launch policy,
not settings accepted from a multiplayer resource. The provider continues using
its normal versioned commits; selected preferences are written directly to the
persistent folder, so survival does not rely on a clean game shutdown.

## Update procedure

1. Import the new upstream source on a separate branch. Keep upstream attribution.
2. Resolve the host integration points above using their behavior and tests.
   Preserve existing ABI versions unless deliberately coordinating a new ABI.
3. Run the host tests and build with the launcher-required feature. Replacing
   only an executable name does not preserve the authentication boundary.
4. Test the actual supported game image with the matching external framework.
   A changed original title executable can invalidate native handler addresses
   and game layouts in the separate adapter, even when the host ABI is unchanged.
5. Test launcher launch/exit, single-player/online transitions, personal keys/F10
   persistence, map and console dismissal, loading audio, character entry and
   two-client synchronization. Keep unfinished native experiments disabled.
6. Publish a new immutable runtime package and signed update manifest. Keep
   rollback packages and retain local bindings, saves, preferences and cache.

Lua resources and the dedicated server generally do not need edits for a host
update that preserves their existing API/protocol. Protocol changes require a
coordinated server/client update. The current protocol is 10.

This guide documents the current seam; it does not promise that arbitrary future
upstream changes can be merged without code changes or runtime testing.
