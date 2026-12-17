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

"""Merge multiple Sphinx HTML output directories.

This script merges Sphinx HTML documentation from multiple modules into a single
output directory. It copies the main module's HTML as-is, then copies every
transitively required module's *own* (unmerged) HTML into a subdirectory at the
module's label path (<repo>/<package>/<name>) -- flat, one copy per module
regardless of how many dependency paths reach it. sphinx_module.bzl is responsible for passing --dep as the
transitive closure (SphinxModuleInfo.transitive_modules), with each --dep
pointing at that module's own_html_dir rather than its (possibly
further-merged) html_dir -- this script has no way to tell the two apart and
would duplicate a diamond dependency if handed the latter.

Sites that load the score_theme search script get a Pagefind index of the
merged pages in _pagefind/.

Usage:
    sphinx_html_merge.py --output OUTPUT_DIR --main MAIN_HTML_DIR [--dep PATH:DIR ...]
"""

import argparse
import base64
import contextlib
import functools
import json
import logging
import re
import shutil
import subprocess
import sys
import threading
import time
from pathlib import Path

import pagefind_bin
from tool_logging import add_log_level_argument, configure_logging

SEARCH_SCRIPT = Path("_static") / "js" / "score_search.js"
SEARCH_INDEX_DIR = "_pagefind"
# Per message to Pagefind; the largest one, WriteFiles, takes seconds.
PAGEFIND_TIMEOUT = 300
# Messages the writer may send ahead of the replies; bounds the queue inside the service.
PAGEFIND_WINDOW = 16
# Heading permalinks ("#") and fallbacks of embedded diagrams (graphviz source) are no content.
SEARCH_EXCLUDE_SELECTORS = [".headerlink", "object"]

# Element BODIES whose contents must never be touched by the link-rewriting
# regexes below: literal code samples (<pre>, <code>) and script bodies can
# legitimately contain the text `href="..."` / `src="..."` (e.g. an example
# snippet showing how to write a link) without it being an actual
# navigational attribute. Only the body (group 3) is protected — the opening
# tag itself (group 1) is left live, since a real `<script src="...">` has
# its src attribute *in the tag*, not the body, and must still be rewritten.
_PROTECTED_BLOCK_PATTERN = re.compile(
    r"(<(pre|code|script)\b[^>]*>)(.*?)(</\2>)",
    re.IGNORECASE | re.DOTALL,
)
_PROTECTED_PLACEHOLDER = "\x00PROTECTED_BLOCK_{}\x00"
_PROTECTED_PLACEHOLDER_PATTERN = re.compile("\x00PROTECTED_BLOCK_(\\d+)\x00")


def _protect_blocks(content):
    """Replace <pre>/<code>/<script> BODIES with placeholders.

    The opening/closing tags are left in place so link-rewriting regexes can
    still rewrite a real `<script src="...">` / `<code src="...">` attribute;
    only the body text between the tags is hidden. Returns
    (content_with_placeholders, blocks) so _restore_blocks() can put the
    original, untouched body content back afterwards.
    """
    blocks = []

    def _stash(match):
        blocks.append(match.group(3))
        return match.group(1) + _PROTECTED_PLACEHOLDER.format(len(blocks) - 1) + match.group(4)

    return _PROTECTED_BLOCK_PATTERN.sub(_stash, content), blocks


def _restore_blocks(content, blocks):
    """Put the bodies stashed by _protect_blocks() back in one pass; restored text is not scanned again."""

    def _restore(match):
        index = int(match.group(1))
        return blocks[index] if index < len(blocks) else match.group(0)

    return _PROTECTED_PLACEHOLDER_PATTERN.sub(_restore, content)


# Sphinx build-cache artifacts that must never reach the published site.
# .doctrees holds pickled BuildEnvironment state (absolute execroot paths,
# per-doc mtimes) — copying it is both wasted space and a hermeticity leak.
BUILD_ARTIFACT_DIRS = {".doctrees"}


_STATIC_PATTERN = re.compile(r'((?:href|src)=")(\.\./)*(_static|_sphinx_design_static)/', re.IGNORECASE)


def _rewrite_links(content, parent_prefix, module_pattern):
    """Prefix sibling-module and shared static links with ``parent_prefix``."""
    # Shield <pre>/<code>/<script> bodies before running the link-rewriting
    # regexes, so example text or JS string literals that happen to contain
    # `href="..."` / `src="..."` is never mistaken for a real attribute.
    content, protected_blocks = _protect_blocks(content)
    if module_pattern is not None:
        content = module_pattern.sub(lambda match: f"{match.group(1)}{parent_prefix}{match.group(2)}/", content)
    content = _STATIC_PATTERN.sub(lambda match: f"{match.group(1)}{parent_prefix}{match.group(3)}/", content)
    return _restore_blocks(content, protected_blocks)


def _sibling_module_pattern(sibling_modules):
    """Match links into sibling modules, or ``None`` if there are none."""
    if not sibling_modules:
        return None
    return re.compile(
        r'((?:href|src)=")(' + "|".join(re.escape(mod) for mod in sibling_modules) + r")/",
        re.IGNORECASE,
    )


def _is_skipped_dir(name, is_dependency):
    """Never publish Sphinx's own build cache; dependencies use the merged site's shared _static/."""
    return name in BUILD_ARTIFACT_DIRS or (is_dependency and name in ("_static", "_sphinx_design_static"))


def _copy_html_file(src_file, dst_file, parent_prefix, module_pattern):
    """Copy an HTML page with rewritten links; fall back to a plain copy if that fails."""
    try:
        content = _rewrite_links(src_file.read_text(encoding="utf-8"), parent_prefix, module_pattern)
        dst_file.parent.mkdir(parents=True, exist_ok=True)
        dst_file.write_text(content, encoding="utf-8")
    except (OSError, UnicodeDecodeError) as e:
        logging.warning("Failed to process %s: %s", src_file, e)
        shutil.copy2(src_file, dst_file)


def copy_html_files(src_dir, dst_dir, is_dependency=False, sibling_modules=None, module_depth=0):
    """Copy HTML and related files from src to dst, with optional link fixing.

    Args:
        src_dir: Source HTML directory
        dst_dir: Destination directory
        is_dependency: Whether src_dir is a dependency module's HTML being placed
                     into a subdirectory of the merged site (as opposed to the
                     main module, which is copied as-is at the site root).
                     Dependencies have their own _static/_sphinx_design_static
                     dropped (the merged site uses one shared _static/ at the
                     root) and their internal links rewritten for the new
                     nesting depth.
        sibling_modules: Set of other module paths to rewrite intra-site
                        links for (e.g. href="<repo>/<package>/<name>/..." needs a
                        "../" prefix added for the new nesting depth). Only meaningful when
                        is_dependency is True. src_dir is always a module's own,
                        unmerged HTML now (never another module's already-merged
                        tree), so there is nothing nested under it to skip.
        module_depth: Number of path segments of the module directory below the
                      site root (e.g. 3 for <repo>/<package>/<name>; 0 for the
                      main module). Only meaningful when is_dependency is True.
    """
    src_path = Path(src_dir)
    dst_path = Path(dst_dir)

    if not src_path.exists():
        logging.warning("Source directory does not exist: %s", src_dir)
        return

    dst_path.mkdir(parents=True, exist_ok=True)

    module_pattern = _sibling_module_pattern(sibling_modules)

    def process_file(src_file, dst_file, relative_path):
        """Read, optionally modify, and write a file."""
        if src_file.suffix == ".html" and is_dependency:
            # Both rewrites must agree on how many directory levels this page
            # now sits below the merged site root, so compute the prefix once.
            depth = len(relative_path.parents) - 1
            _copy_html_file(src_file, dst_file, "../" * (depth + module_depth), module_pattern)
        else:
            # Regular copy for non-HTML files
            dst_file.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(src_file, dst_file)

    def copy_tree(src, dst, rel_path):
        """Recursively copy directory tree with processing."""
        for item in src.iterdir():
            rel_item = rel_path / item.name
            dst_item = dst / item.name

            if item.is_file():
                process_file(item, dst_item, rel_item)
            elif item.is_dir() and not _is_skipped_dir(item.name, is_dependency):
                dst_item.mkdir(parents=True, exist_ok=True)
                copy_tree(item, dst_item, rel_item)

    # Start copying from root
    copy_tree(src_path, dst_path, Path("."))


def merge_html_dirs(output_dir, main_html_dir, dependencies, extra_static=None):
    """Merge HTML directories.

    Args:
        output_dir: Target output directory
        main_html_dir: Main module's HTML directory to copy as-is
        dependencies: List of (path, html_dir) tuples for dependency modules; path
                      is the module's directory below output_dir
        extra_static: List of (src_file, dest_subpath) tuples for extra files to
                      place in output/_static/.  These are copied AFTER the main
                      HTML so they overwrite any theme-provided files if needed.
    """
    output_path = Path(output_dir)

    # First, copy the main HTML directory
    logging.info("Copying main HTML from %s to %s", main_html_dir, output_dir)
    copy_html_files(main_html_dir, output_dir, is_dependency=False)

    # Copy any extra static files into output/_static/
    for src_file, dest_subpath in extra_static or []:
        dst = output_path / "_static" / dest_subpath
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(src_file, dst)
        logging.info("Copied extra static %s → _static/%s", src_file, dest_subpath)

    # Collect all dependency paths for intra-site link rewriting.
    dep_paths = [path for path, _ in dependencies]

    # Then copy each dependency into a subdirectory with link fixing
    for dep_path, dep_html_dir in dependencies:
        dep_output = output_path / dep_path
        logging.info("Copying dependency %s from %s to %s", dep_path, dep_html_dir, dep_output)
        # Other modules in this merge, to rewrite intra-site links for.
        sibling_modules = set(p for p in dep_paths if p != dep_path)
        copy_html_files(
            dep_html_dir,
            dep_output,
            is_dependency=True,
            sibling_modules=sibling_modules,
            module_depth=len(Path(dep_path).parts),
        )


class _PagefindService:
    """Client of ``pagefind --service``: base64 encoded JSON messages, each terminated by a comma."""

    def __init__(self, executable, cwd, timeout=PAGEFIND_TIMEOUT):
        self._timeout = timeout
        self._process = subprocess.Popen(
            [str(executable), "--service"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, cwd=cwd
        )
        if self._process.stdin is None or self._process.stdout is None:
            self._process.kill()
            self._process.wait()
            raise RuntimeError("Pagefind service has no stdin/stdout pipe")
        self._stdin = self._process.stdin
        self._stdout = self._process.stdout
        self._message_id = 0
        self._buffer = bytearray()

    def send(self, **payload):
        return self.send_all([lambda: payload])[0]

    def send_all(self, requests):
        """Send the messages built by the callables *requests* and return the replies in order.

        The service answers one message at a time, so a thread writes the messages, at most ``PAGEFIND_WINDOW``
        ahead of the replies, while this one reads them. The timeout applies to each reply.
        """
        ids = list(range(self._message_id + 1, self._message_id + 1 + len(requests)))
        self._message_id = ids[-1] if ids else self._message_id
        descriptions = {}
        write_errors = []
        timed_out = threading.Event()
        stop = threading.Event()
        window = threading.Semaphore(PAGEFIND_WINDOW)
        last_reply = [time.monotonic()]

        def describe(message_id):
            return descriptions.get(message_id, "a request")

        def expire():
            timed_out.set()
            self._process.kill()

        def watch():
            wait = self._timeout
            while not stop.wait(wait):
                wait = last_reply[0] + self._timeout - time.monotonic()
                if wait <= 0:
                    expire()
                    return

        def write():
            for message_id, build in zip(ids, requests):
                window.acquire()
                if stop.is_set():
                    return
                try:
                    payload = build()
                    descriptions[message_id] = " ".join(filter(None, [payload["type"], payload.get("file_path")]))
                    request = json.dumps({"message_id": message_id, "payload": payload})
                    data = base64.b64encode(request.encode("utf-8")) + b","
                except Exception as error:
                    write_errors.append(error)
                    self._process.kill()
                    return
                try:
                    self._stdin.write(data)
                    self._stdin.flush()
                except (BrokenPipeError, ValueError):
                    return  # the service died or was killed; the reader reports it

        writer = threading.Thread(target=write, daemon=True)
        watchdog = threading.Thread(target=watch, daemon=True)
        writer.start()
        watchdog.start()
        results = {}
        try:
            while len(results) < len(ids):
                pending = ids[len(results)]
                reply = json.loads(base64.b64decode(self._receive(timed_out, lambda: describe(pending))))
                last_reply[0] = time.monotonic()
                window.release()
                message_id, result = reply["message_id"], reply["payload"]
                if result["type"] == "Error":
                    raise RuntimeError(f"Pagefind failed on {describe(message_id or pending)}: {result['message']}")
                results[message_id] = result
        except BaseException as error:
            stop.set()
            window.release()
            self._process.kill()
            writer.join()
            if write_errors:
                raise write_errors[0] from error
            raise
        finally:
            stop.set()
        writer.join()
        return [results[message_id] for message_id in ids]

    def _receive(self, timed_out, describe_pending):
        """Return the next comma terminated message, read through a buffer."""
        while (end := self._buffer.find(b",")) < 0:
            chunk = self._stdout.read1(65536)
            if not chunk:
                if timed_out.is_set():
                    raise RuntimeError(f"Pagefind did not answer {describe_pending()} within {self._timeout}s")
                raise RuntimeError(f"Pagefind exited with {self._process.wait()} on {describe_pending()}")
            self._buffer += chunk
        message = bytes(self._buffer[:end])
        del self._buffer[: end + 1]
        return message

    def close(self):
        with contextlib.suppress(BrokenPipeError):
            self._stdin.close()
        self._stdout.close()
        try:
            self._process.wait(timeout=30)
        except subprocess.TimeoutExpired:
            self._process.kill()
            self._process.wait()


def build_search_index(output_dir, pagefind=None, timeout=PAGEFIND_TIMEOUT):
    """Index the merged site with Pagefind if its pages load the score_theme search.

    Pages are added in path order: the index of ``pagefind --site`` follows the directory order of the filesystem.
    Each merge indexes the whole result, so a module that is merged into another site is indexed twice.
    """
    output_path = Path(output_dir).resolve()
    if not (output_path / SEARCH_SCRIPT).is_file():
        logging.info("No %s; skipping the search index", SEARCH_SCRIPT)
        return
    pages = sorted(
        page.relative_to(output_path).as_posix()
        for page in output_path.rglob("*.html")
        if SEARCH_INDEX_DIR not in page.relative_to(output_path).parts
    )
    service = _PagefindService(pagefind or pagefind_bin.get_executable(), output_path, timeout)
    try:
        index_id = service.send(type="NewIndex", config={"exclude_selectors": SEARCH_EXCLUDE_SELECTORS})["index_id"]

        def add_file(page):
            content = (output_path / page).read_text(encoding="utf-8")
            return {"type": "AddFile", "index_id": index_id, "file_path": page, "url": None, "file_contents": content}

        service.send_all([functools.partial(add_file, page) for page in pages])
        service.send(type="WriteFiles", index_id=index_id, output_path=str(output_path / SEARCH_INDEX_DIR))
    finally:
        service.close()
    if not (output_path / SEARCH_INDEX_DIR / "pagefind-entry.json").is_file():
        raise RuntimeError(f"Pagefind produced no search index in {output_path / SEARCH_INDEX_DIR}")


def main():
    """Merge the HTML directories given on the command line and index the result."""
    parser = argparse.ArgumentParser(description="Merge Sphinx HTML documentation directories")
    parser.add_argument("--output", required=True, help="Output directory for merged HTML")
    parser.add_argument("--main", required=True, help="Main HTML directory to copy")
    parser.add_argument(
        "--dep",
        action="append",
        default=[],
        metavar="PATH:DIR",
        help=(
            "Dependency HTML directory in format PATH:DIR; "
            "PATH is the module's directory below the output (<repo>/<package>/<name>)"
        ),
    )
    parser.add_argument(
        "--extra-static",
        action="append",
        default=[],
        metavar="SRC:SUBPATH",
        help="Extra file to place in output/_static/.  Format: SRC_FILE:DEST_SUBPATH",
    )
    add_log_level_argument(parser)

    args = parser.parse_args()
    configure_logging(args.log_level)

    # Parse dependencies
    dependencies = []
    for dep_spec in args.dep:
        if ":" not in dep_spec:
            logging.error("Invalid dependency format '%s', expected PATH:DIR", dep_spec)
            return 1

        dep_path, html_dir = dep_spec.split(":", 1)
        dependencies.append((dep_path, html_dir))

    # Parse extra static files
    extra_static = []
    for spec in args.extra_static:
        if ":" not in spec:
            logging.error("Invalid --extra-static format '%s', expected SRC:SUBPATH", spec)
            return 1
        src, subpath = spec.split(":", 1)
        extra_static.append((src, subpath))

    # Merge the HTML directories
    merge_html_dirs(args.output, args.main, dependencies, extra_static=extra_static)
    build_search_index(args.output)

    logging.info("Successfully merged HTML into %s", args.output)
    return 0


if __name__ == "__main__":
    sys.exit(main())
