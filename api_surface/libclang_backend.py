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

"""Parse C++ in-process and project libclang declarations for the API policy.

Only declarations needed by the policy are retained. Types, access, references,
deletion and source ownership come from libclang, never from a textual AST.
Tokens recover the few declaration properties absent from the C API.
"""

import os
import re
from ctypes import c_ulonglong, c_void_p

from clang import cindex


class ParseError(RuntimeError):
    """The translation unit cannot safely be used to generate a lock file."""


KINDS = {
    "NAMESPACE": "NamespaceDecl",
    "LINKAGE_SPEC": "LinkageSpecDecl",
    "CLASS_DECL": "CXXRecordDecl",
    "STRUCT_DECL": "CXXRecordDecl",
    "CLASS_TEMPLATE": "ClassTemplateDecl",
    "CLASS_TEMPLATE_PARTIAL_SPECIALIZATION": "ClassTemplateDecl",
    "FUNCTION_DECL": "FunctionDecl",
    "CXX_METHOD": "CXXMethodDecl",
    "CONSTRUCTOR": "CXXConstructorDecl",
    "DESTRUCTOR": "CXXDestructorDecl",
    "CONVERSION_FUNCTION": "CXXMethodDecl",
    "FUNCTION_TEMPLATE": "FunctionTemplateDecl",
    "TYPE_ALIAS_DECL": "TypeAliasDecl",
    "TYPEDEF_DECL": "TypedefDecl",
    "TYPE_ALIAS_TEMPLATE_DECL": "TypeAliasTemplateDecl",
    "ENUM_DECL": "EnumDecl",
    "ENUM_CONSTANT_DECL": "EnumConstantDecl",
    "VAR_DECL": "VarDecl",
    "FIELD_DECL": "FieldDecl",
    "PARM_DECL": "ParmVarDecl",
    "CXX_ACCESS_SPEC_DECL": "AccessSpecDecl",
    "FRIEND_DECL": "FriendDecl",
    "USING_DECLARATION": "UsingDecl",
    "CXX_FINAL_ATTR": "FinalAttr",
    "WARN_UNUSED_RESULT_ATTR": "WarnUnusedResultAttr",
    "CXX_OVERRIDE_ATTR": "OverrideAttr",
}

ATTRIBUTE_KINDS = {
    "nodiscard": "WarnUnusedResultAttr",
    "deprecated": "DeprecatedAttr",
    "noreturn": "CXX11NoReturnAttr",
    "maybe_unused": "UnusedAttr",
    "carries_dependency": "CarriesDependencyAttr",
}


def _pretty(cursor):
    """Use Clang's printer solely for declaration metadata missing from libclang."""
    lib = cindex.conf.lib
    policy = lib.clang_getCursorPrintingPolicy(cursor)
    try:
        return lib.clang_getCursorPrettyPrinted(cursor, policy)
    finally:
        lib.clang_PrintingPolicy_dispose(policy)


def _configure_printer():
    # Reuse the official binding's cursor, type, and string wrappers for libclang APIs.
    for definition in [
        ("clang_getCursorPrintingPolicy", [cindex.Cursor], c_void_p),
        ("clang_getCursorPrettyPrinted", [cindex.Cursor, c_void_p], cindex._CXString, cindex._CXString.from_result),  # noqa: SLF001
        ("clang_PrintingPolicy_dispose", [c_void_p], None),
        ("clang_getEnumDeclIntegerType", [cindex.Cursor], cindex.Type, cindex.Type.from_result),
        ("clang_getEnumConstantDeclUnsignedValue", [cindex.Cursor], c_ulonglong),
    ]:
        cindex.register_function(cindex.conf.lib, definition, False)


def _comment(raw):
    return {"kind": "FullComment", "text": raw} if raw else None


def _prefix(cursor):
    """Declaration-prefix tokens only: do not inspect function bodies/initializers."""
    result = []
    for token in cursor.get_tokens():
        if token.kind == cindex.TokenKind.COMMENT:
            continue
        if token.location.offset >= cursor.location.offset:
            break
        result.append(token.spelling)
    return " ".join(result)


_QUOTED_TOKEN = (
    r'(?:u8|u|U|L)?R"(?P<delimiter>[^\s()\\]{0,16})\(.*?\)(?P=delimiter)"'
    r"""|(?:u8|u|U|L)?(?:"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*')"""
)


def _has_keyword(text, keyword):
    return any(token.group() == keyword for token in re.finditer(_QUOTED_TOKEN + r"|[A-Za-z_]\w*|.", text, re.DOTALL))


def _normalize_condition(condition):
    parts = []
    start = 0
    for token in re.finditer(_QUOTED_TOKEN, condition, re.DOTALL):
        parts.append(re.sub(r"\s*([()<>!=+*/%-])\s*", r"\1", condition[start : token.start()]))
        parts.append(token.group())
        start = token.end()
    parts.append(re.sub(r"\s*([()<>!=+*/%-])\s*", r"\1", condition[start:]))
    return "".join(parts)


def _explicit(prefix):
    tokens = list(re.finditer(_QUOTED_TOKEN + r"|[A-Za-z_]\w*|[()]|.", prefix, re.DOTALL))
    match = next((token for token in tokens if token.group() == "explicit"), None)
    if not match:
        return ""
    suffix = prefix[match.end() :].lstrip()
    if not suffix.startswith("("):
        return "explicit"
    depth = 0
    for token in re.finditer(_QUOTED_TOKEN + r"|[()]|.", suffix, re.DOTALL):
        depth += (token.group() == "(") - (token.group() == ")")
        if depth == 0:
            condition = suffix[1 : token.start()].strip()
            return f"explicit({_normalize_condition(condition)})"
    raise ParseError("Unbalanced explicit-specifier")


FUNCTION_KINDS = {
    "FUNCTION_DECL",
    "CXX_METHOD",
    "CONSTRUCTOR",
    "DESTRUCTOR",
    "CONVERSION_FUNCTION",
    "FUNCTION_TEMPLATE",
}
RECORD_KINDS = {"CLASS_DECL", "STRUCT_DECL", "CLASS_TEMPLATE", "CLASS_TEMPLATE_PARTIAL_SPECIALIZATION"}


def _source_location(cursor):
    return {"file": cursor.location.file.name if cursor.location.file else "", "line": cursor.location.line}


def _type_references(cursor):
    references = set()
    children = list(cursor.get_children())
    is_final = any(child.kind == cindex.CursorKind.CXX_FINAL_ATTR for child in children)

    def visit(child):
        if child.kind in (cindex.CursorKind.TYPE_REF, cindex.CursorKind.TEMPLATE_REF):
            target = child.referenced
            if target:
                definition = target.get_definition()
                references.add(str((definition or target).hash))
            return
        if child.kind.is_declaration() and child.kind not in (
            cindex.CursorKind.PARM_DECL,
            cindex.CursorKind.TEMPLATE_TYPE_PARAMETER,
            cindex.CursorKind.TEMPLATE_NON_TYPE_PARAMETER,
            cindex.CursorKind.TEMPLATE_TEMPLATE_PARAMETER,
        ):
            return
        for nested in child.get_children():
            visit(nested)

    for child in children:
        if child.kind == cindex.CursorKind.CXX_BASE_SPECIFIER:
            if child.access_specifier == cindex.AccessSpecifier.PRIVATE:
                continue
            if is_final and child.access_specifier == cindex.AccessSpecifier.PROTECTED:
                continue
        if (
            cursor.kind == cindex.CursorKind.TYPE_ALIAS_TEMPLATE_DECL
            and child.kind == cindex.CursorKind.TYPE_ALIAS_DECL
        ):
            for nested in child.get_children():
                visit(nested)
            continue
        visit(child)
    return sorted(references)


def _function_metadata(cursor, node, prefix):
    printed = _pretty(cursor)
    name = re.search(r"(?<!\w)" + re.escape(cursor.spelling) + r"(?=\s*[(<={;])", printed)
    printed_prefix = printed[: name.start()] if name else ""
    node["constexpr"] = _has_keyword(prefix + " " + printed_prefix, "constexpr")
    node["explicit_specifier"] = _explicit(prefix) or _explicit(printed_prefix)
    if cursor.kind.name in FUNCTION_KINDS:
        node["explicitlyDeleted"] = cursor.is_deleted_method() or bool(re.search(r"=\s*delete\s*;?\s*$", printed))


def _record_metadata(cursor, node, children, prefix):
    node["tagUsed"] = (
        "struct" if cursor.kind == cindex.CursorKind.STRUCT_DECL or _has_keyword(prefix, "struct") else "class"
    )
    node["completeDefinition"] = cursor.is_definition()
    node["bases"] = [
        {"access": child.access_specifier.name.lower(), "type": {"qualType": child.type.get_canonical().spelling}}
        for child in children
        if child.kind == cindex.CursorKind.CXX_BASE_SPECIFIER
    ]
    if cursor.kind.name in ("CLASS_DECL", "STRUCT_DECL") and re.search(r"\bextern\s+template\b", prefix):
        node["kind"] = "ClassTemplateSpecializationDecl"
        node["inner"] = [
            {"kind": "TemplateArgument", "type": {"qualType": cursor.get_template_argument_type(i).spelling}}
            for i in range(cursor.get_num_template_arguments())
        ]


_UNSIGNED_INTEGER_KINDS = {
    "CHAR_U",
    "UCHAR",
    "USHORT",
    "UINT",
    "ULONG",
    "ULONGLONG",
    "UINT128",
}


def _enum_integer_type(cursor):
    return cindex.conf.lib.clang_getEnumDeclIntegerType(cursor)


def _enum_value(cursor):
    integer_type = _enum_integer_type(cursor.semantic_parent)
    if integer_type.kind.name in _UNSIGNED_INTEGER_KINDS:
        return cindex.conf.lib.clang_getEnumConstantDeclUnsignedValue(cursor)
    return cursor.enum_value


def _inherited_constructors(using):
    for reference in using.get_children():
        if reference.kind != cindex.CursorKind.OVERLOADED_DECL_REF:
            continue
        for i in range(cindex.conf.lib.clang_getNumOverloadedDecls(reference)):
            target = cindex.conf.lib.clang_getOverloadedDecl(reference, i)
            if target.kind not in (cindex.CursorKind.CONSTRUCTOR, cindex.CursorKind.FUNCTION_TEMPLATE):
                continue
            # Overload sets also contain implicit copy/move constructors.
            if not any(target == explicit for explicit in target.semantic_parent.get_children()):
                continue
            yield {
                "kind": "ConstructorUsingShadowDecl",
                "id": str(using.hash) + ":" + str(target.hash),
                "target": {"id": str(target.hash)},
                "loc": _source_location(using),
            }


def _project_children(cursor, children):
    result = []
    comment = _comment(cursor.raw_comment)
    if comment:
        result.append(comment)
    for child in children:
        projected = _project(child)
        if projected:
            result.append(projected)
        if child.kind == cindex.CursorKind.UNEXPOSED_ATTR:
            spelling = " ".join(t.spelling for t in child.get_tokens())
            result.extend(
                {"kind": kind}
                for attribute, kind in ATTRIBUTE_KINDS.items()
                if re.search(rf"\b{attribute}\b", spelling)
            )
        if child.kind == cindex.CursorKind.USING_DECLARATION:
            result.extend(_inherited_constructors(child))
    if cursor.availability == cindex.AvailabilityKind.DEPRECATED and not any(
        child["kind"] == "DeprecatedAttr" for child in result
    ):
        result.append({"kind": "DeprecatedAttr"})
    return result


def _using_target_ids(using):
    targets = {}
    for reference in using.get_children():
        if reference.kind == cindex.CursorKind.OVERLOADED_DECL_REF:
            for i in range(cindex.conf.lib.clang_getNumOverloadedDecls(reference)):
                target = cindex.conf.lib.clang_getOverloadedDecl(reference, i)
                targets[str(target.hash)] = {"id": str(target.hash)}
        elif reference.kind.name in ("DECL_REF_EXPR", "MEMBER_REF_EXPR", "TEMPLATE_REF") and reference.referenced:
            target = reference.referenced
            targets[str(target.hash)] = {"id": str(target.hash)}
    return list(targets.values())


def _wrap_template(cursor, node):
    native = cursor.kind.name
    if native not in ("FUNCTION_TEMPLATE", "CLASS_TEMPLATE", "CLASS_TEMPLATE_PARTIAL_SPECIALIZATION"):
        return
    kind = "CXXRecordDecl"
    if native == "FUNCTION_TEMPLATE":
        parent = cursor.semantic_parent
        kind = "FunctionDecl"
        if parent.kind.name in RECORD_KINDS:
            kind = "CXXConstructorDecl" if cursor.spelling.split("<")[0] == parent.spelling else "CXXMethodDecl"
    declaration = dict(node, kind=kind, id=node["id"] + ":declaration")
    comment = _comment(cursor.raw_comment)
    node["inner"] = ([comment] if comment else []) + [declaration]


def _project(cursor):
    native = cursor.kind.name
    if native not in KINDS:
        return None
    children = list(cursor.get_children())
    prefix = _prefix(cursor)
    node = {
        "kind": KINDS[native],
        "id": str(cursor.hash),
        "name": cursor.spelling,
        "loc": _source_location(cursor),
        "inner": _project_children(cursor, children),
        "type": {"qualType": cursor.type.spelling},
        "access": cursor.access_specifier.name.lower(),
        "type_references": _type_references(cursor),
    }
    if native in FUNCTION_KINDS or native == "VAR_DECL":
        _function_metadata(cursor, node, prefix)
    if native in RECORD_KINDS:
        _record_metadata(cursor, node, children, prefix)
    if native == "USING_DECLARATION":
        node["targets"] = _using_target_ids(cursor)
    if native == "ENUM_DECL":
        node["integer_type"] = _enum_integer_type(cursor).spelling
    if native == "ENUM_CONSTANT_DECL":
        node["value"] = str(_enum_value(cursor))
    if native == "ENUM_DECL" and cursor.is_scoped_enum():
        node["scopedEnumTag"] = "class"
    if native in ("TYPE_ALIAS_DECL", "TYPEDEF_DECL"):
        node["type"]["qualType"] = cursor.underlying_typedef_type.spelling
        node["resolved_type"] = cursor.underlying_typedef_type.get_canonical().spelling
    if native == "LINKAGE_SPEC":
        node["language"] = "C" if _pretty(cursor).lstrip().startswith('extern "C"') else "C++"
    storage = cursor.storage_class.name.lower()
    if storage in ("extern", "static"):
        node["storageClass"] = storage
    _wrap_template(cursor, node)
    return node


def parse(source, flags, library):
    """Return semantic declarations; any error diagnostic aborts extraction."""
    if not cindex.Config.loaded:
        cindex.Config.set_library_file(os.path.abspath(library))
    try:
        index = cindex.Index.create()
        _configure_printer()
    except cindex.LibclangError as error:
        raise ParseError(f"Cannot load libclang {library}: {error}") from error
    try:
        tu = index.parse(
            source, args=[*flags, "-fparse-all-comments"], options=cindex.TranslationUnit.PARSE_SKIP_FUNCTION_BODIES
        )
    except cindex.TranslationUnitLoadError as error:
        raise ParseError(f"Cannot parse {source}: {error}") from error
    errors = [str(d) for d in tu.diagnostics if d.severity >= cindex.Diagnostic.Error]
    if errors:
        raise ParseError("\n".join(errors))
    return {
        "kind": "TranslationUnit",
        "inner": [node for cursor in tu.cursor.get_children() if (node := _project(cursor))],
    }
