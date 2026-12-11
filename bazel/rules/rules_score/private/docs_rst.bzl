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
"""RST syntax of the pages rules_score generates.

All functions are pure. A *block* is a list of lines, and an empty block renders
nothing. `rst.page()` and the functions taking `blocks` separate them with one
blank line.
"""

load("//bazel/rules/rules_score/private:label_path.bzl", "label_display")

_INDENT = "   "

# Underline by heading level: page, section, subsection, included fragment.
_UNDERLINES = ["=", "-", "~", "^"]

def _text(s):
    """Returns `s` as plain inline text."""
    for char in ["\\", "*", "`", "_", "|"]:
        s = s.replace(char, "\\" + char)

    # A leading ".." would start a comment or directive.
    return "\\" + s if s.startswith("..") else s

def _literal(s):
    return "``{}``".format(s)

def _label(label):
    """Returns `label` as an inline literal, so a trailing `_` or `*` stays plain text."""
    return _literal(label_display(label))

def _link(text, url):
    return "`{} <{}>`_".format(_text(text), url)

def _join(blocks):
    """Returns the non-empty `blocks` as one block, separated by blank lines."""
    lines = []
    for block in blocks:
        if block:
            if lines:
                lines.append("")
            lines.extend(block)
    return lines

def _heading(title, level):
    title = _text(title)
    return [title, _UNDERLINES[level] * len(title)]

def _page(title, blocks, metadata = []):
    """Returns the content of a page.

    Args:
        title: Plain text, or None if a block brings the title.
        blocks: Blocks below the title.
        metadata: File-wide metadata, the field list that starts the page.

    Returns:
        Page content.
    """
    heading = [] if title == None else _heading(title, 0)
    return "\n".join(_join([metadata, heading] + blocks)) + "\n"

def _section(title, blocks, level = 1):
    """Returns a heading with its `blocks`, or nothing if all of them are empty."""
    body = _join(blocks)
    return _join([_heading(title, level), body]) if body else []

def _indented(lines):
    return [_INDENT + line if line else "" for line in lines]

def _directive(name, argument = "", options = [], content = []):
    lines = [".. {}::".format(name) + (" " + argument if argument else "")] + _indented(options)
    if content:
        lines += [""] + _indented(content)
    return lines

def _toctree(entries, maxdepth = 1, caption = None, hidden = False):
    """Returns a toctree of the doc paths `entries`, or nothing without entries."""
    if not entries:
        return []
    options = []
    if maxdepth != None:
        options.append(":maxdepth: {}".format(maxdepth))
    if caption != None:
        options.append(":caption: " + caption)
    if hidden:
        options.append(":hidden:")
    return _directive("toctree", options = options, content = entries)

def _include(path):
    is_markdown = path.endswith(".md") or path.endswith(".md.inc")
    return _directive("include", path, [":parser: myst_parser.sphinx_"] if is_markdown else [])

def _uml(path):
    return _directive("uml", path)

def _item(title, link, icon = "", summary = "", link_type = "doc"):
    """Returns a page to link to: its `title`, plain text, and `link`, a doc path or URL."""
    return struct(title = title, link = link, icon = icon, summary = summary, link_type = link_type)

def _card(item):
    title = _text(item.title)
    if item.icon:
        title = ":octicon:`{}` {}".format(item.icon, title)
    return _directive(
        "grid-item-card",
        title,
        options = [":link: " + item.link, ":link-type: " + item.link_type],
        content = [item.summary] if item.summary else [],
    )

def _cards(items):
    """Returns a card per `item()`, or nothing without items."""
    if not items:
        return []
    return _directive("grid", "1 2 2 3", options = [":gutter: 3"], content = _join([_card(item) for item in items]))

def _overview(items):
    """Returns a card per `item()` of a page, and the sidebar entries of the same pages."""
    entries = ["{} <{}>".format(item.title, item.link) for item in items]
    return _join([_cards(items), _toctree(entries, maxdepth = None, hidden = True)])

def _badge(text, style = "secondary"):
    """Returns `text` as an inline sphinx-design badge."""
    return ":bdg-{}:`{}`".format(style, _text(text))

def _bullet_list(items):
    """Returns a list of the RST inline strings `items`."""
    return ["- " + item for item in items]

def _only(tag, blocks):
    """Returns `blocks` shown only in builds with `tag`, or nothing if all of them are empty."""
    body = _join(blocks)
    return _directive("only", tag, content = body) if body else []

rst = struct(
    badge = _badge,
    bullet_list = _bullet_list,
    cards = _cards,
    directive = _directive,
    include = _include,
    item = _item,
    label = _label,
    link = _link,
    literal = _literal,
    only = _only,
    overview = _overview,
    page = _page,
    section = _section,
    text = _text,
    toctree = _toctree,
    uml = _uml,
)
