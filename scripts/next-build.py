#!/usr/bin/env python3
# Copyright (c) 2026 ROME VI and the ROME VI contributors.
# SPDX-License-Identifier: GPL-3.0-or-later

"""Picks a build's version, X.Y.Z, with one count per product across every channel, because a
build goes to Dev first and then on to Release.

    python scripts/next-build.py --series <major.minor> [--as-given] <product> <channel> <source> [platform...] >> "$GITHUB_OUTPUT"

<source> is what the build is made from, its commits: this repository's commit first, then any
other joined by `+` (the game client: `<client commit>+<framework commit>`). The portal lists
every release of the product (GET /api/v1/releases, with PORTAL_RELEASE_TOKEN; Dev included).
Only releases whose version reads X.Y.Z count as builds:

- A build already made from this exact source keeps its version (a rerun).
- Else, when this commit was built for an earlier channel (dev before release), the build is
  promoted: it keeps that version and that build's whole source, so the same commits are built
  again. With --as-given only a build of this exact source is promoted: the caller chose the
  other commits.
- A promoted build never goes below what this channel has: when the channel already has a higher
  version (a release made from other commits meanwhile), it gets the next version instead.
- Else the next version in the series: <series>.<highest patch in the series + 1>, or
  <series>.0 when the series has none yet. A series below a published version is refused.

Prints `version`, `source`, `have` (the given platforms that already have this version on this
channel: nothing to publish for them) and `previous` (this repository's commit of the channel's
build before, for the patch notes; empty when there is none). Without a channel (a pull request)
nothing is published: it prints version 0.0.0 and reads nothing. Talks to PORTAL_API_ORIGIN
(default https://api.romevi.net). Standard library only.
"""

import json
import os
import sys
import urllib.error
import urllib.parse
import urllib.request

ORDER = ["dev", "release"]


def parse(version):
    """X.Y.Z as three integers (digits only, no leading zeros), or None for anything else."""
    parts = (version or "").split(".")
    if len(parts) != 3 or not all(part.isdigit() and (part == "0" or not part.startswith("0")) for part in parts):
        return None
    return tuple(int(part) for part in parts)


def series_of(text):
    """MAJOR.MINOR as two integers; exits on anything else."""
    parts = (text or "").split(".")
    if len(parts) != 2 or not all(part.isdigit() and (part == "0" or not part.startswith("0")) for part in parts):
        sys.exit(f"next-build: the series must read MAJOR.MINOR (such as 0.1), not {text!r}")
    return tuple(int(part) for part in parts)


def next_version(builds, series):
    """The next version in `series` after every build, or an exit when a build is past the series."""
    versions = [parse(r["version"]) for r in builds]
    ahead = [r["version"] for r, version in zip(builds, versions) if version[:2] > series]
    if ahead:
        sys.exit(f"next-build: version {ahead[0]} is published, above the series {series[0]}.{series[1]}; raise the series")
    patches = [version[2] for version in versions if version[:2] == series]
    patch = max(patches) + 1 if patches else 0
    return f"{series[0]}.{series[1]}.{patch}"


def commit(source):
    return (source or "").split("+", 1)[0]


def pick(releases, channel, source, platforms=(), series=(0, 1), as_given=False):
    """`releases`: the portal's list, newest first. Returns (version, source, have, previous)."""
    builds = [r for r in releases if parse(r.get("version", "")) is not None]
    same = [r for r in builds if r.get("source") == source]
    stage = ORDER.index(channel) if channel in ORDER else len(ORDER)
    earlier = [
        r
        for r in builds
        if r.get("source")
        and commit(r["source"]) == commit(source)
        and r.get("channel") in ORDER
        and ORDER.index(r["channel"]) < stage
    ]
    published = [r for r in same if r.get("channel") == channel]
    promoted = (same or ([] if as_given else earlier))[:1]
    newest_here = max((parse(r["version"]) for r in builds if r.get("channel") == channel), default=(-1, 0, 0))
    if promoted:
        source = promoted[0]["source"]
    if published:
        version = published[0]["version"]
    elif promoted and parse(promoted[0]["version"]) > newest_here:
        version = promoted[0]["version"]
    else:
        version = next_version(builds, series)
    have = sorted({r.get("platform") for r in releases if r.get("channel") == channel and r.get("version") == version} & set(platforms))
    previous = next(
        (commit(r["source"]) for r in releases if r.get("channel") == channel and r.get("source") and commit(r["source"]) != commit(source)),
        "",
    )
    return version, source, have, previous


def listed(product):
    token = os.environ.get("PORTAL_RELEASE_TOKEN", "").strip()
    if not token:
        sys.exit("next-build: PORTAL_RELEASE_TOKEN is not set; a published build needs the portal's versions")
    api = os.environ.get("PORTAL_API_ORIGIN", "https://api.romevi.net").strip().rstrip("/")
    url = f"{api}/api/v1/releases?{urllib.parse.urlencode({'product': product})}"
    request = urllib.request.Request(url, headers={"Authorization": f"Bearer {token}", "User-Agent": "romevi-release"})
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            return json.load(response)
    except (urllib.error.URLError, ValueError) as error:
        sys.exit(f"next-build: the portal's releases could not be read ({error}); not guessing a version")


def main(argv):
    arguments = list(argv)
    if "--series" not in arguments or arguments.index("--series") + 1 >= len(arguments):
        sys.exit(__doc__)
    series_at = arguments.index("--series")
    series = series_of(arguments[series_at + 1])
    del arguments[series_at : series_at + 2]
    as_given = "--as-given" in arguments
    arguments = [argument for argument in arguments if argument != "--as-given"]
    if len(arguments) < 3:
        sys.exit(__doc__)
    product, channel, source, platforms = arguments[0], arguments[1], arguments[2], arguments[3:]
    if channel:
        version, source, have, previous = pick(listed(product), channel, source, platforms, series, as_given)
    else:
        version, have, previous = "0.0.0", [], ""
    print(f"version={version}")
    print(f"source={source}")
    print(f"have={' '.join(have)}")
    print(f"previous={previous}")
    print(f"next-build: {product} {version} ({channel or 'not published'}) from {source}", file=sys.stderr)


if __name__ == "__main__":
    main(sys.argv[1:])
