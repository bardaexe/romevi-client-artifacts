# Working on the ROME VI game runtime: a guide for contributors and coding agents

This file is for everyone who changes this repository, people and AI coding agents alike. This is
the Windows game runtime the ROME VI launcher starts: a port of VODKA (itself a fork of larp) with
ROME VI's host integration added. [CONTRIBUTING.md](CONTRIBUTING.md) has the license terms;
[docs/UPDATING-BASE.md](docs/UPDATING-BASE.md) lists the seam between the runtime and the ROME VI
framework.

**Agents:** read this file and CONTRIBUTING.md before your first edit. If a request conflicts
with a hard rule, the rule wins: stop and say so in your answer.

## What is here

| Path | What |
|---|---|
| `apps/larp/` | The program (`vodka.exe`, packaged as `bin/larp-multiplayer.exe`); `src/run.rs` holds the launcher requirement (feature `romevi-required`) |
| `crates/larp-hle/` | The title's system services; `src/romevi_host.rs` and `romevi_host/` (the ABI, UI, storage, input and present hooks) attach the framework |
| `crates/larp-loader/` | Loading the title; `src/callhook.rs` the code hooks (`replace_call` is ROME VI's) |
| `crates/larp-gpu/` | Direct3D 12, the overlay and present paths; `d3d12ma/` is vendored |
| `crates/larp-*` (others) | Formats, shaders, pipeline, game data, deflate, opus, ultrawide, tracing |
| `shaders/` | Replacement shaders (compiled with the Windows SDK's DXC) |
| `packaging/bin/` | `launch.ps1`, `prepare-shaders.ps1` and what the package ships beside the program |
| `scripts/` | `check-licenses.py`, `package-local.ps1`, `test-launch.ps1`, `get-runtimes.ps1`, release scripts |
| `third-party/` | Vendored libraries under their own licenses |
| `package/` | A local package build (ignored by git) |

## Hard rules

1. **No game content, no secrets, no personal data.** No title executable, game files, dumps,
   decoded game scripts, saves, caches, keys, account files, names, emails or home-folder paths
   in commits, logs or tests. Look at `git diff --staged` before every commit.
2. **Everything here is GPL-3.0-or-later** (`LICENSE.md`). Code you bring in must allow that.
   Keep every copyright, license and credit line, VODKA's and larp's included. A file you change
   says so in its first lines ("Changed by the ROME VI contributors, 2026") and is listed in
   `NOTICE.md`; a new file starts with its copyright and SPDX lines
   (`python scripts/check-licenses.py --fix`). The vendored libraries are not edited here.
3. **Never promote `dev`.** Work happens on `dev`. Merging or pushing `dev` into `main` is a
   release, and only the owner does it.
4. **The seam is a contract.** The host ABI (`romevi_host/abi.rs`: struct sizes, field order,
   `HOST_VERSION`, the exported names) must match the framework built from romevi-server
   (`crates/romevi-abi`). Change both sides together, never one.
5. **Never translate GTA V hashes or names** to this game's.
6. **Don't touch the workflows, the runtime pins in `get-runtimes.ps1` or the release scripts**
   unless the owner asked for exactly that change.

## How code is written here

- Keep ROME VI's changes to VODKA's files small and in one place, so the port can be carried onto
  a newer VODKA (UPDATING-BASE.md). New behaviour goes into ROME VI's own files where it can.
- Small files and functions, one responsibility each, sections spaced apart; unrelated parts
  don't reach into each other.
- **No magic numbers** in code you write: a number whose meaning isn't obvious becomes a named
  constant with a doc comment (for offsets, hashes and addresses, also where it comes from).
- **No cryptic short names**: never bind a path or value to a short name to save typing.
- **Tests never depend on timing.** Name what you checked in the game, and what you did not.

## Build, test, check

Windows x64, the Rust version in `rust-toolchain.toml` (MSVC target: `rustup override set
1.98.1-x86_64-pc-windows-msvc` here if your default is GNU), Visual Studio Build Tools with the
C++ x64 workload and the Windows SDK.

```powershell
cargo fmt                                                    # whole crates
cargo test --release --locked -p larp-hle -p larp-loader --lib
cargo build --release --locked -p larp --features romevi-required
python scripts/check-licenses.py
```

- `scripts/test-launch.ps1` tests `launch.ps1` with a pretend package.
- `scripts/package-local.ps1` builds the whole package (runtime and framework from a romevi-server
  checkout beside this one) into `package/`. Add that folder in the launcher (Developer mode,
  **Builds › Add your own build**) to test without a release.

## Git

- Work on `dev`. Use a branch (and a worktree) only for a multi-phase plan or for agents working
  in parallel.
- Commit everything you change, in focused commits whose message says what and why. Outside
  contributors sign off (CONTRIBUTING.md).
- **Push only when the owner asks.** A push publishes nothing:
  a client release is `.github/workflows/release.yml` run by hand on `dev` or `main`, with the
  romevi-server commit the framework is built from (`framework`).

## Patch notes

Players and server owners read the patch notes of every release, and the notes come from the
commit messages (`scripts/release-notes.py` gathers them). Every commit's message ends, before
its trailers, with its own notes:

```
Patch notes:
- Fixed: Other players' grenades, launchers and stun guns no longer show bullets.
- Under the hood: The server package keeps a resource's empty folders.
```

- One line per change, each starting with its group: **New** (something players or server
  owners could not do before), **Improved** (something that works better), **Fixed** (something
  that was broken) or **Under the hood** (build, tests, tooling, code cleanup and other internal
  work).
- Plain English for players and server owners: what changed for them, not how. No file or
  function names, commit hashes, links or internal code names. Each line is a full sentence.
- Cover every change, however small or internal: internal work goes under Under the hood. A
  commit without notes is listed by its subject under Under the hood, so write them.
- `Patch notes: none` only on a commit that changes nothing a release ships, such as one that
  only starts or skips a CI run. Commits that change no file are left out on their own.
- Commits that make one change together may carry the same line: a release lists it once. A
  merge commit carries no notes: the commits it brings in do.

## For AI agents

- Read the files you change and the tests beside them first. Search for every caller before you
  change a signature.
- Don't guess offsets, addresses or game behaviour. If the code or the docs don't say it, write
  that it needs checking in the game.
- Run the checks yourself and report their real result lines. Say what you could not run.
- Keep the diff to what was asked; put other ideas in your report, not in the code.
- Open design questions go to the owner first. Once the owner has decided, Opus 5.6
  researches, writes the plan and carries it out right after, with no second approval. While
  working, don't stop to ask what you can decide sensibly: decide, and list the decisions in your
  report.
- Subagents: as many as help, one per coherent piece of work, never one per file. Agents working
  in parallel each get their own worktree, branch and `CARGO_TARGET_DIR`; the coordinating agent
  merges.
- Keep parallel builds few and cap their jobs (`-j`): the machine is shared.
- An agent that only runs tests or checks and reports the result uses a light model (Sonnet, low
  effort); judging a failure and fixing it stays with Opus.
- Check long-running subagents regularly; resume work a usage limit stopped once it resets.
- Stop only processes you started (never a game the player runs). Never read or print secrets.
- No time estimates in plans or reports.
- **Plans, research notes and work logs are temporary.** When the work one describes is finished
  and merged, delete it in the same work; move what still holds into the lasting docs first.
  Never leave a finished plan behind, and never keep one "for history": git has it.
