#!/usr/bin/env python3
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
"""Finalizes the GitHub Pages publish tree: the ``stable`` alias and ``switcher.json``."""

import argparse
import json
import re
import shutil
import sys
from pathlib import Path

RELEASE = re.compile(r"v\d+(\.\d+)*$")


def _version_key(name: str) -> tuple[int, ...]:
    return tuple(int(part) for part in re.findall(r"\d+", name))


def _version_dirs(publish: Path) -> list[str]:
    """Names of all ``v*`` version directories, newest first."""
    names = [d.name for d in publish.iterdir() if d.is_dir() and d.name.startswith("v")]
    return sorted(names, key=_version_key, reverse=True)


def newest_release(publish: Path) -> str | None:
    """Newest final release (``vX.Y.Z``); pre-release tags never become ``stable``."""
    return next((n for n in _version_dirs(publish) if RELEASE.fullmatch(n)), None)


def write_stable(publish: Path) -> None:
    """Copy the newest release to ``stable``."""
    newest = newest_release(publish)
    if newest is None:
        return
    stable = publish / "stable"
    shutil.rmtree(stable, ignore_errors=True)
    shutil.copytree(publish / newest, stable)


def switcher_entries(publish: Path, repo_url: str) -> list[dict]:
    """Version switcher entries; only versions that exist in the tree are listed."""

    def entry(name: str, **extra) -> dict:
        return {"name": name, "version": name, "url": f"{repo_url}/{name}/", **extra}

    entries = []
    if (publish / "latest").is_dir():
        entries.append(entry("latest"))
    if (publish / "stable").is_dir():
        entries.append(entry("stable", preferred=True))
    entries += [entry(name) for name in _version_dirs(publish)]
    return entries


def main(argv: list[str] | None = None) -> int:
    """Write the stable alias and switcher.json into the publish directory."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--publish-dir", type=Path, required=True)
    parser.add_argument("--repo-url", required=True)
    args = parser.parse_args(argv)

    write_stable(args.publish_dir)
    entries = switcher_entries(args.publish_dir, args.repo_url.rstrip("/"))
    (args.publish_dir / "switcher.json").write_text(json.dumps(entries, indent=2) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
