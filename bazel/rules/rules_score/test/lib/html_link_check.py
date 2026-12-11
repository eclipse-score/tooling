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
"""Checks that every relative link of a generated HTML tree resolves."""

import argparse
import fnmatch
import os
import sys
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import unquote, urlsplit


class _LinkCollector(HTMLParser):
    def __init__(self) -> None:
        super().__init__()
        self.links: list[str] = []

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        for name, value in attrs:
            # <object data> embeds the PlantUML SVGs.
            if value and (name in ("href", "src") or (tag == "object" and name == "data")):
                self.links.append(value)


def _relative_path(link: str) -> str | None:
    """Returns the path of a relative link without query and fragment, else None."""
    parts = urlsplit(link)
    if parts.scheme or parts.netloc or not parts.path or parts.path.startswith("/"):
        return None
    return parts.path


def _resolves(root: Path, page: Path, path: str) -> bool:
    """Returns whether `path` on `page` is a file below `root`, or a directory there with an index.html."""
    # Lexical, as in a browser: resolve() would follow the runfiles symlinks out of `root`.
    target = os.path.normpath(page.parent / unquote(path))
    if Path(os.path.relpath(target, root)).parts[:1] == (os.pardir,):
        return False
    if os.path.isdir(target):
        target = os.path.join(target, "index.html")
    return os.path.isfile(target)


def check(root: Path, forbidden: list[str]) -> tuple[int, list[str]]:
    """Returns the number of checked pages and one message per bad link."""
    # `_static` holds theme assets, including unrendered templates.
    pages = sorted(page for page in root.rglob("*.html") if "_static" not in page.relative_to(root).parts)
    errors = []
    for page in pages:
        collector = _LinkCollector()
        collector.feed(page.read_text(encoding="utf-8"))
        for link in dict.fromkeys(collector.links):
            path = _relative_path(link)
            if path is None:
                continue
            name = page.relative_to(root).as_posix()
            if any(fnmatch.fnmatch(path, pattern) for pattern in forbidden):
                errors.append(f"{name}: {link} (forbidden)")
            elif not _resolves(root, page, path):
                errors.append(f"{name}: {link}")
    return len(pages), errors


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("html_dir", type=Path)
    parser.add_argument("--forbid", action="append", default=[], help="glob that no relative link may match")
    options = parser.parse_args()

    pages, errors = check(options.html_dir, options.forbid)
    if not pages:
        print(f"no HTML pages below {options.html_dir}")
        return 1
    for error in errors:
        print(error)
    print(f"{pages} pages, {len(errors)} bad links")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
