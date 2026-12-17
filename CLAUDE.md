# ROME VI game runtime: notes for Claude Code

@AGENTS.md

AGENTS.md above is the whole guide. In short:

- Work on `dev`. Never merge or push `dev` into `alpha`, `beta` or `main`: the owner promotes
  releases. Push only when the owner asks (every channel push builds a release).
- Before you say it works: `cargo fmt`, `cargo test --release --locked -p larp-hle -p larp-loader
  --lib`, the `romevi-required` build and `python scripts/check-licenses.py`. Report the real
  result lines.
- The host ABI matches romevi-server's `romevi-abi`: change both sides together.
- Everything here is GPL-3.0-or-later; keep VODKA's and larp's notices.
