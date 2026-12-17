# Copyright (c) 2026 Contributors to the Eclipse Foundation
#
# SPDX-License-Identifier: Apache-2.0

"""Parse C++ in-process and project libclang declarations for the API policy.

Only declarations needed by the policy are retained. Types, access, references,
deletion and source ownership come from libclang, never from a textual AST.
Tokens recover the few declaration properties absent from the C API.
"""

import os
import re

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
    "CXX_FINAL_ATTR": "FinalAttr",
    "WARN_UNUSED_RESULT_ATTR": "WarnUnusedResultAttr",
    "CXX_OVERRIDE_ATTR": "OverrideAttr",
}


def _comment(raw):
    return {"kind": "FullComment", "inner": [{"kind": "TextComment", "text": raw}]} if raw else None


def _prefix(cursor):
    """Declaration-prefix tokens only: do not inspect function bodies/initializers."""
    result = []
    for token in cursor.get_tokens():
        if token.location.offset >= cursor.location.offset:
            break
        result.append(token.spelling)
    return " ".join(result)


def _explicit(prefix):
    match = re.search(r"\bexplicit\b", prefix)
    if not match:
        return ""
    suffix = prefix[match.end():].lstrip()
    if not suffix.startswith("("):
        return "explicit"
    depth = 0
    for index, char in enumerate(suffix):
        depth += (char == "(") - (char == ")")
        if depth == 0:
            condition = suffix[1:index].strip()
            condition = re.sub(r"\s*([()<>!=+*/%-])\s*", r"\1", condition)
            return f"explicit({condition})"
    raise ParseError("Unbalanced explicit-specifier")


def parse(source, flags, library):
    """Return semantic declarations; any error diagnostic aborts extraction."""
    if not cindex.Config.loaded:
        cindex.Config.set_library_file(os.path.abspath(library))
    index = cindex.Index.create()
    try:
        tu = index.parse(source, args=flags + ["-fparse-all-comments"], options=cindex.TranslationUnit.PARSE_SKIP_FUNCTION_BODIES)
    except cindex.TranslationUnitLoadError as error:
        raise ParseError(f"Cannot parse {source}: {error}") from error
    errors = [str(d) for d in tu.diagnostics if d.severity >= cindex.Diagnostic.Error]
    if errors:
        raise ParseError("\n".join(errors))

    def project(cursor):
        native = cursor.kind.name
        if native not in KINDS:
            return None
        children = list(cursor.get_children())
        prefix = _prefix(cursor)
        kind = KINDS[native]
        name = cursor.spelling
        node = {
            "kind": kind,
            "id": str(cursor.hash),
            "name": name,
            "loc": {"file": cursor.location.file.name if cursor.location.file else "", "line": cursor.location.line},
            "inner": [],
            "type": {"qualType": cursor.type.spelling},
            "explicit_specifier": _explicit(prefix),
            "constexpr": bool(re.search(r"\bconstexpr\b", prefix)),
        }
        comment = _comment(cursor.raw_comment)
        if comment:
            node["inner"].append(comment)
        access = cursor.access_specifier.name.lower()
        node["access"] = access
        if native in ("CLASS_DECL", "STRUCT_DECL", "CLASS_TEMPLATE", "CLASS_TEMPLATE_PARTIAL_SPECIALIZATION"):
            node["tagUsed"] = "struct" if native == "STRUCT_DECL" or re.search(r"\bstruct\b", prefix) else "class"
            node["completeDefinition"] = cursor.is_definition()
            node["bases"] = [
                {"access": c.access_specifier.name.lower(), "type": {"qualType": c.type.spelling}}
                for c in children if c.kind == cindex.CursorKind.CXX_BASE_SPECIFIER
            ]
        if native == "ENUM_DECL" and cursor.is_scoped_enum():
            node["scopedEnumTag"] = "class"
        if native in ("TYPE_ALIAS_DECL", "TYPEDEF_DECL"):
            node["type"]["qualType"] = cursor.underlying_typedef_type.spelling
        if native == "LINKAGE_SPEC":
            tokens = [t.spelling for t in cursor.get_tokens()]
            node["language"] = "C" if '"C"' in tokens[:3] else "C++"
        if native in ("FUNCTION_DECL", "CXX_METHOD", "CONSTRUCTOR", "DESTRUCTOR", "CONVERSION_FUNCTION", "FUNCTION_TEMPLATE"):
            node["explicitlyDeleted"] = cursor.is_deleted_method()
        storage = cursor.storage_class.name.lower()
        if storage in ("extern", "static"):
            node["storageClass"] = storage
        if cursor.availability == cindex.AvailabilityKind.DEPRECATED:
            node["inner"].append({"kind": "DeprecatedAttr"})
        for child in children:
            projected = project(child)
            if projected:
                node["inner"].append(projected)

        if native == "FUNCTION_TEMPLATE":
            parent = cursor.semantic_parent
            inner_kind = "FunctionDecl"
            if parent.kind in (cindex.CursorKind.CLASS_DECL, cindex.CursorKind.STRUCT_DECL, cindex.CursorKind.CLASS_TEMPLATE):
                inner_kind = "CXXConstructorDecl" if name.split("<")[0] == parent.spelling else "CXXMethodDecl"
            declaration = dict(node, kind=inner_kind, id=node["id"] + ":declaration")
            node["inner"] = [declaration]
        if native in ("CLASS_TEMPLATE", "CLASS_TEMPLATE_PARTIAL_SPECIALIZATION"):
            declaration = dict(node, kind="CXXRecordDecl", id=node["id"] + ":declaration")
            node["inner"] = [declaration]
        if native in ("CLASS_DECL", "STRUCT_DECL") and re.search(r"\bextern\s+template\b", prefix):
            node["kind"] = "ClassTemplateSpecializationDecl"
            node["inner"] = [
                {"kind": "TemplateArgument", "type": {"qualType": cursor.get_template_argument_type(i).spelling}}
                for i in range(cursor.get_num_template_arguments())
            ]
        return node

    root = {"kind": "TranslationUnit", "inner": []}
    for cursor in tu.cursor.get_children():
        node = project(cursor)
        if node:
            root["inner"].append(node)
    return root
