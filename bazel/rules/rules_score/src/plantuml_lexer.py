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
"""Pygments lexer for PlantUML, registered as ``plantuml`` and ``puml``."""

from pygments.lexer import RegexLexer, bygroups, include, words
from pygments.token import (
    Comment,
    Keyword,
    Name,
    Number,
    Operator,
    Punctuation,
    String,
    Whitespace,
)

_DECLARATIONS = (
    "abstract",
    "actor",
    "annotation",
    "artifact",
    "boundary",
    "class",
    "collections",
    "component",
    "control",
    "database",
    "entity",
    "enum",
    "exception",
    "interface",
    "namespace",
    "node",
    "object",
    "package",
    "participant",
    "port",
    "portin",
    "portout",
    "queue",
    "rectangle",
    "struct",
    "usecase",
)
_KEYWORDS = (
    "activate",
    "alt",
    "as",
    "autonumber",
    "box",
    "break",
    "create",
    "critical",
    "deactivate",
    "destroy",
    "direction",
    "else",
    "end",
    "extends",
    "footer",
    "group",
    "header",
    "hide",
    "implements",
    "left",
    "legend",
    "loop",
    "newpage",
    "note",
    "of",
    "on",
    "opt",
    "over",
    "par",
    "ref",
    "return",
    "right",
    "show",
    "skinparam",
    "title",
    "to",
    "top",
    "bottom",
    "link",
    "together",
)
_NAME = r"[A-Za-z_]\w*"
_LINE = r"(?:-+|\.+|=+)"
_DIRECTION = r"(?:(?:left|right|up|down)" + _LINE + r")?"
_COLOR = r"(?:\[[^\]\n]*\])?"
_LEFT_HEAD = r"(?:<\||[<*o#x+^])"
_RIGHT_HEAD = r"(?:\|>|>>|[>*o#x+^\\/])"
# Relation or message arrow: a line with at least a head, or a line of two or more characters.
_ARROW = (
    rf"{_LEFT_HEAD}?{_LINE}{_COLOR}{_LINE}?{_DIRECTION}{_RIGHT_HEAD}"
    rf"|{_LEFT_HEAD}{_LINE}{_COLOR}{_LINE}?{_DIRECTION}"
    rf"|(?:-{{2,}}|\.{{2,}}|={{2,}}){_COLOR}{_DIRECTION}"
)


class PlantUmlLexer(RegexLexer):
    """Lexer for PlantUML class, component and sequence diagrams."""

    name = "PlantUML"
    aliases = ["plantuml", "puml"]  # noqa: RUF012  Pygments declares these as plain class attributes
    filenames = ["*.puml", "*.plantuml", "*.iuml"]  # noqa: RUF012  Pygments declares these as plain class attributes

    tokens = {  # noqa: RUF012  Pygments declares this as a plain class attribute
        "root": [
            # Member visibility at the start of a line.
            (r"^([ \t]*)([-+~#])(?=[ \t])", bygroups(Whitespace, Keyword.Type)),
            (r"^[ \t]*'[^\n]*", Comment.Single),
            (r"\n", Whitespace),
            (r"[ \t]+", Whitespace),
            include("comments"),
            (r"@(?:start|end)\w+", Keyword.Pseudo),
            (r"^[ \t]*![\w]+", Comment.Preproc, "directive"),
            (r"<<", Punctuation, "stereotype"),
            (r"\{(?:static|abstract|classifier|field|method)\}", Keyword.Type),
            (r'"(?:[^"\\\n]|\\.)*"', String.Double),
            (r"#[0-9A-Fa-f]{3,8}\b|#[A-Za-z]+\b", Number.Hex),
            (_ARROW, Operator),
            (words(_DECLARATIONS, prefix=r"\b", suffix=r"\b"), Keyword.Declaration),
            (words(_KEYWORDS, prefix=r"\b", suffix=r"\b"), Keyword),
            (rf"{_NAME}(?=\s*\()", Name.Function),
            (r"\d+(?:\.\d+)?", Number),
            (_NAME, Name),
            (r"[{}()\[\],:;.<>@|*&=!?/\\+~#-]", Punctuation),
            (r".", Name),
        ],
        "comments": [
            (r"/'", Comment.Multiline, "block-comment"),
        ],
        "block-comment": [
            (r"[^'/]+", Comment.Multiline),
            (r"'/", Comment.Multiline, "#pop"),
            (r"['/]", Comment.Multiline),
        ],
        "stereotype": [
            (r">>", Punctuation, "#pop"),
            (r"[^>\n]+", Name.Decorator),
            (r">", Name.Decorator),
        ],
        "directive": [
            (r"[^\n]+", Comment.Preproc),
            (r"\n", Whitespace, "#pop"),
        ],
    }
