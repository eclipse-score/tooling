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
"""Pygments lexer for TRLC (``.trlc`` and ``.rsl``), registered as ``trlc``."""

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

_KEYWORDS = (
    "abstract",
    "and",
    "checks",
    "else",
    "elsif",
    "enum",
    "error",
    "exists",
    "extends",
    "fatal",
    "final",
    "forall",
    "freeze",
    "if",
    "implies",
    "import",
    "in",
    "not",
    "optional",
    "or",
    "package",
    "section",
    "separator",
    "then",
    "tuple",
    "type",
    "warning",
    "xor",
)
_CONSTANTS = ("true", "false", "null")
_BUILTIN_TYPES = ("Boolean", "Decimal", "Integer", "Markup_String", "String")
_BUILTIN_FUNCTIONS = ("abs", "endswith", "len", "matches", "oneof", "startswith", "trim")
_NAME = r"[A-Za-z][A-Za-z0-9_]*"


class TrlcLexer(RegexLexer):
    """Lexer for the Treat Requirements Like Code language."""

    name = "TRLC"
    aliases = ["trlc"]  # noqa: RUF012  Pygments declares these as plain class attributes
    filenames = ["*.trlc", "*.rsl"]  # noqa: RUF012  Pygments declares these as plain class attributes

    tokens = {  # noqa: RUF012  Pygments declares this as a plain class attribute
        "root": [
            (r"\s+", Whitespace),
            include("comments"),
            (rf"(package|import)(\s+)({_NAME})", bygroups(Keyword.Namespace, Whitespace, Name.Namespace)),
            (
                rf"(type|enum|tuple)(\s+)({_NAME})",
                bygroups(Keyword.Declaration, Whitespace, Name.Class),
            ),
            (rf"(extends)(\s+)({_NAME}(?:\.{_NAME})?)", bygroups(Keyword.Declaration, Whitespace, Name.Class)),
            # Record object, also inside sections: ``Package.Type name {``
            (
                rf"({_NAME}(?:\.{_NAME})?)([ \t]+)({_NAME})([ \t]*)(\{{)",
                bygroups(Name.Class, Whitespace, Name.Variable, Whitespace, Punctuation),
            ),
            # Field assignment: ``name = value``
            (rf"({_NAME})(\s*)(=)(?!=)", bygroups(Name.Attribute, Whitespace, Operator)),
            (words(_CONSTANTS, suffix=r"\b"), Keyword.Constant),
            (words(_KEYWORDS, suffix=r"\b"), Keyword),
            (words(_BUILTIN_TYPES, suffix=r"\b"), Keyword.Type),
            (words(_BUILTIN_FUNCTIONS, suffix=r"\b(?=\s*\()"), Name.Builtin),
            include("literals"),
            # Reference with version pin: ``Package.Name@1``
            (
                rf"({_NAME})(\.)({_NAME})(\.)({_NAME})",
                bygroups(Name.Namespace, Punctuation, Name.Class, Punctuation, Name.Constant),
            ),
            (
                rf"({_NAME})(\.)({_NAME})(@)(\d+)",
                bygroups(Name.Namespace, Punctuation, Name.Constant, Operator, Number.Integer),
            ),
            (rf"({_NAME})(\.)({_NAME})", bygroups(Name.Namespace, Punctuation, Name.Constant)),
            (_NAME, Name),
            (r"\.\.|\*\*|=>|==|!=|<=|>=|[-+*/%<>]", Operator),
            (r"[{}()\[\],:;.@]", Punctuation),
        ],
        "comments": [
            (r"//.*?$", Comment.Single),
            (r"/\*", Comment.Multiline, "block-comment"),
        ],
        "block-comment": [
            (r"[^*]+", Comment.Multiline),
            (r"\*/", Comment.Multiline, "#pop"),
            (r"\*+(?!/)", Comment.Multiline),
        ],
        "literals": [
            (r"'''", String.Double, "long-string-single"),
            (r'"""', String.Double, "long-string-double"),
            (r'"(?:[^"\\\n]|\\.)*"', String.Double),
            (r"\d+#[0-9a-fA-F_]+#", Number.Integer),
            (r"0[xX][0-9a-fA-F_]+|0[bB][01_]+", Number.Integer),
            (r"\d[\d_]*\.\d[\d_]*", Number.Float),
            (r"\d[\d_]*", Number.Integer),
        ],
        "long-string-single": [
            (r"[^']+", String.Double),
            (r"'''", String.Double, "#pop"),
            (r"'", String.Double),
        ],
        "long-string-double": [
            (r'[^"]+', String.Double),
            (r'"""', String.Double, "#pop"),
            (r'"', String.Double),
        ],
    }
