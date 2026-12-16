# Contributing to ROME VI

Thank you for helping. Please read this page before opening a pull request.

## Which license applies to your contribution

| Where you contribute | License of that part | Agreement needed |
|---|---|---|
| Every path of this repository (the game runtime) | GPL-3.0-or-later | Sign-off only (below). Your contribution is licensed under GPL-3.0-or-later, like the rest |
| The vendored libraries (`crates/larp-gpu/d3d12ma/`, `third-party/`) | Their own licenses | Send changes to their upstream projects instead |

`LICENSE.md` is the exact list. Each source file names its license
in its first lines.

## Rules for every contribution

1. **Your own work only.** Do not paste code from other projects, from decompiled programs,
   from leaked sources or from the game. If you bring in code from another project, say so in
   the pull request, name its license, put the source in the file's first lines and add a row
   to `NOTICE.md`.
2. **Compatible licenses only.** Everything here is under the GNU General Public License,
   version 3 or later: code you bring in must allow that (GPL-3.0-compatible licenses such as
   MIT, BSD or Apache-2.0 do).
3. **No game content.** No files, pictures, sounds or text from the game.
4. **No secrets.** No keys, tokens, passwords, server configuration or personal data, in
   code, tests, logs or screenshots.
5. **Keep notices.** Do not remove or change copyright, license or credit lines. A new source
   file starts with the copyright and `SPDX-License-Identifier` lines of its path
   (`python scripts/check-licenses.py --fix` adds them).
6. **No magic numbers.** A number whose meaning is not obvious gets a named constant with a
   short comment saying what it is (for game offsets and hashes, also where it comes from).
   Obvious numbers (0, 1, a clear index, a loop step) can stay.
7. **No cryptic short names.** Names say what the thing is. Do not bind a long path or value to
   a short name to save typing (not `D = rust.machine.defines`); imports are fine, cryptic
   aliases are not.
8. **AI-assisted code** is welcome if you have read it, understand it, and can make the
   promises in the agreement for it.
9. **Security problems** are reported privately, not in a public issue: through "Report a
   vulnerability" on the repository's Security tab, or the support page of the ROME VI portal.
10. Tests pass (`cargo test --release --locked -p larp-hle -p larp-loader --lib`) and `python scripts/check-licenses.py` passes before review.

## Sign-off

Every commit carries a line `Signed-off-by: Your Name <email>` (`git commit -s`). With it you
state the Developer Certificate of Origin 1.1 (https://developercertificate.org): that you
wrote the change or have the right to submit it under the license of the part it changes.

No contributor agreement is asked here: contributions to this repository are made under the
GNU General Public License, version 3 or later, like the code they change. A file you add
starts with your copyright line or the project's (`Copyright (c) 2026 ROME VI and the ROME VI
contributors.`) and `SPDX-License-Identifier: GPL-3.0-or-later`.
