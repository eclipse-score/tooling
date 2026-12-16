# *******************************************************************************
# Copyright (c) 2026 Contributors to the Eclipse Foundation
#
# See the NOTICE file(s) distributed with this work for additional
# information regarding copyright ownership.
#
# This program and the accompanying materials are made available under the
# terms of the Apache License Version 2.0 which is available at
# https://www.apache.org/licenses/LICENSE-2.0
#
# SPDX-License-Identifier: Apache-2.0
# *******************************************************************************
"""Tests for GoogleTest instance grouping."""

# ruff: noqa: D101, D102

import unittest
from operator import itemgetter

from lobster_rst_report.gtest_instances import fold, instance_name


class InstanceNameTest(unittest.TestCase):
    def test_recognizes_value_and_default_typed_instances(self):
        for uid, name in (
            ("Small/Pool:Spec/0", "Small/Pool:Spec/*"),
            ("Small/Pool:Spec/First", "Small/Pool:Spec/*"),
            ("Pool/0:Spec", "Pool/*:Spec"),
            ("Prefix/Pool/0:Spec", "Prefix/Pool/*:Spec"),
            ("Pool/Int:Spec", None),
            ("Pool:Spec", None),
            ("Pool/0", None),
        ):
            with self.subTest(uid=uid):
                self.assertEqual(instance_name(uid), name)


class FoldTest(unittest.TestCase):
    def test_folds_identical_instances_in_first_member_order(self):
        small_first = ("Small/Pool:Spec/1", "same verification")
        small_second = ("Small/Pool:Spec/0", "same verification")
        large_first = ("Large/Pool:Spec/0", "same verification")
        large_second = ("Large/Pool:Spec/1", "same verification")
        plain = ("Pool:Spec", "same verification")
        items = [small_first, plain, large_first, small_second, large_second]

        groups = fold(items, uid=itemgetter(0), fingerprint=itemgetter(1))

        self.assertEqual([group.name for group in groups], ["Small/Pool:Spec/*", "Pool:Spec", "Large/Pool:Spec/*"])
        self.assertEqual([group.representative for group in groups], [small_first, plain, large_first])
        self.assertEqual(
            [group.members for group in groups], [(small_first, small_second), (plain,), (large_first, large_second)]
        )

    def test_mixed_evidence_keeps_every_instance_separate_and_ordered(self):
        items = [
            ("Small/Pool:Spec/0", "same verification"),
            ("Pool/0:Spec", "same verification"),
            ("Small/Pool:Spec/1", "different verification"),
            ("Small/Pool:Spec/2", "same verification"),
        ]

        groups = fold(items, uid=itemgetter(0), fingerprint=itemgetter(1))

        self.assertEqual([group.name for group in groups], [name for name, _ in items])
        self.assertEqual([group.members for group in groups], [(item,) for item in items])


if __name__ == "__main__":
    unittest.main()
