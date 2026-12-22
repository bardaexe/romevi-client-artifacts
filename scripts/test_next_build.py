# Copyright (c) 2026 ROME VI and the ROME VI contributors.
# SPDX-License-Identifier: GPL-3.0-or-later

"""Tests for next-build.py: python -m unittest discover -s scripts -p "test_*.py"."""

import importlib.util
import pathlib
import unittest

spec = importlib.util.spec_from_file_location("next_build", pathlib.Path(__file__).with_name("next-build.py"))
nb = importlib.util.module_from_spec(spec)
spec.loader.exec_module(nb)

SERIES = (0, 1)


def rel(channel, version, source=None, platform="windows"):
    return {"channel": channel, "platform": platform, "version": version, "source": source}


def pick(listed, channel, source, platforms=(), series=SERIES, as_given=False):
    return nb.pick(listed, channel, source, platforms, series, as_given)


class Pick(unittest.TestCase):
    def test_the_first_build_of_a_series_is_0(self):
        self.assertEqual(pick([], "dev", "a+s"), ("0.1.0", "a+s", [], ""))
        # A new series starts at .0 beside an older one.
        listed = [rel("release", "0.1.40", "x+s")]
        self.assertEqual(pick(listed, "dev", "a+s", series=(0, 2))[0], "0.2.0")

    def test_one_count_across_the_channels_and_old_release_versions_count(self):
        self.assertEqual(pick([rel("release", "0.1.18")], "dev", "a+s")[0], "0.1.19")
        listed = [rel("dev", "0.1.27", "x+s"), rel("dev", "0.1.29", "y+s"), rel("release", "0.1.25", "z+s")]
        self.assertEqual(pick(listed, "dev", "n+s")[0], "0.1.30")
        self.assertEqual(pick(listed, "release", "n+s")[0], "0.1.30")

    def test_a_promoted_build_keeps_its_version_and_its_framework(self):
        listed = [rel("dev", "0.1.32", "c2+s9"), rel("dev", "0.1.31", "c1+s1")]
        # c1 goes on to Release while the framework has moved to s9: still 0.1.31, built from s1.
        self.assertEqual(pick(listed, "release", "c1+s9"), ("0.1.31", "c1+s1", [], ""))
        # Not backwards: a Release commit reaching Dev later is a new build there.
        listed = [rel("release", "0.1.4", "r+s")]
        self.assertEqual(pick(listed, "dev", "r+s2")[0], "0.1.5")

    def test_a_rerun_keeps_the_version_and_skips_platforms_already_published(self):
        listed = [rel("release", "0.1.3", "abc", "windows"), rel("release", "0.1.2", "old", "windows")]
        self.assertEqual(pick(listed, "release", "abc", ["windows", "linux"]), ("0.1.3", "abc", ["windows"], "old"))

    def test_a_framework_given_by_hand_is_not_swapped_for_an_earlier_one(self):
        listed = [rel("dev", "0.1.31", "c1+s1"), rel("release", "0.1.30", "old+s")]
        self.assertEqual(pick(listed, "release", "c1+tested", as_given=True)[:2], ("0.1.32", "c1+tested"))
        # The same runtime and framework as on Dev: the build goes on with its version.
        self.assertEqual(pick(listed, "release", "c1+s1", as_given=True)[:2], ("0.1.31", "c1+s1"))

    def test_a_promoted_build_below_the_channels_newest_gets_the_next_version(self):
        listed = [rel("release", "0.1.33", "c1+tested"), rel("dev", "0.1.32", "c2+s2"), rel("release", "0.1.30", "old+s")]
        self.assertEqual(pick(listed, "release", "c2+s9")[:2], ("0.1.34", "c2+s2"))
        # A rerun of what this channel has keeps its version all the same.
        self.assertEqual(pick(listed, "release", "old+s", ["windows"])[:3], ("0.1.30", "old+s", ["windows"]))

    def test_dev_rebuilds_with_a_newer_framework_get_a_new_version(self):
        listed = [rel("dev", "0.1.4", "c+s1")]
        self.assertEqual(pick(listed, "dev", "c+s2")[:2], ("0.1.5", "c+s2"))

    def test_previous_is_the_channels_build_before_this_commit(self):
        listed = [rel("release", "0.1.6", "r6+s"), rel("dev", "0.1.8", "d8+s"), rel("release", "0.1.3", "r3+s")]
        self.assertEqual(pick(listed, "release", "new+s")[3], "r6")
        self.assertEqual(pick(listed, "release", "r6+s")[3], "r3")

    def test_a_plain_number_release_is_neither_counted_nor_promoted(self):
        listed = [rel("dev", "40", "c+s"), rel("release", "0.1.18", "old+s")]
        self.assertEqual(pick(listed, "release", "c+s")[:2], ("0.1.19", "c+s"))
        self.assertEqual(pick(listed, "dev", "c+s")[0], "0.1.19")

    def test_a_series_below_a_published_version_is_refused(self):
        with self.assertRaises(SystemExit):
            pick([rel("dev", "0.2.0", "x+s")], "dev", "n+s")

    def test_versions_are_read_strictly(self):
        for version in ["0.1.18", "0.0.0", "10.20.30"]:
            self.assertIsNotNone(nb.parse(version))
        for version in ["13", "0.1", "0.1.018", "0.1.x", "0.1.2.3", "v0.1.2", ""]:
            self.assertIsNone(nb.parse(version))


if __name__ == "__main__":
    unittest.main()
