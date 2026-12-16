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
"""Group GoogleTest instances for display without changing the underlying records."""

from collections.abc import Callable, Iterable
from dataclasses import dataclass
from typing import Generic, TypeVar

T = TypeVar("T")


@dataclass(frozen=True)
class Fold(Generic[T]):
    """Display name, first item, and all items represented by one entry."""

    name: str
    representative: T
    members: tuple[T, ...]


def instance_name(uid: str) -> str | None:
    """Return the name shared by the instances of a parameterized or typed test, or None for a plain test.

    gtest names an instance ``Prefix/Suite:Test/<param>`` (value-parameterized) or
    ``Suite/<index>:Test`` (typed); plain suite and test names cannot contain ``/``.
    """
    suite, separator, test = uid.partition(":")
    if not separator:
        return None
    suite_parts = suite.split("/")
    is_typed = len(suite_parts) > 1 and suite_parts[-1].isdigit()
    if is_typed:
        suite = "/".join([*suite_parts[:-1], "*"])
    if "/" in test:
        test = test.split("/", 1)[0] + "/*"
    elif not is_typed:
        return None
    return f"{suite}:{test}"


def fold(items: Iterable[T], uid: Callable[[T], str], fingerprint: Callable[[T], object]) -> list[Fold[T]]:
    """Fold families of two or more identical instances, in first-member order."""
    named_items = []
    families: dict[str, list[T]] = {}
    for item in items:
        name = uid(item)
        base = instance_name(name)
        named_items.append((name, base, item))
        if base is not None:
            families.setdefault(base, []).append(item)

    shared: dict[str, Fold[T]] = {}
    for base, members in families.items():
        if len(members) > 1:
            first = fingerprint(members[0])
            if all(fingerprint(member) == first for member in members[1:]):
                shared[base] = Fold(base, members[0], tuple(members))

    out: list[Fold[T]] = []
    emitted: set[str] = set()
    for name, base, item in named_items:
        if base is None or base not in shared:
            out.append(Fold(name, item, (item,)))
        elif base not in emitted:
            out.append(shared[base])
            emitted.add(base)
    return out
