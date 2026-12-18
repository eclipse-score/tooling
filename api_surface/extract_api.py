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

"""Extract public C++ API surface from native libclang declarations."""

import argparse
import json
import os
import re
import sys
from dataclasses import asdict, dataclass, field
from typing import Optional

from api_surface.libclang_backend import ParseError, parse


@dataclass
class ApiSymbol:
    """Represents a single public API symbol."""

    name: str
    qualified_name: str
    kind: str
    signature: str
    file: str
    line: int
    has_api_marker: bool
    has_brief_doc: bool


@dataclass
class ApiSurface:
    """The complete API surface of a library."""

    target: str
    symbols: list
    undocumented_symbols: list = field(default_factory=list)
    version: str = "1"


# Kinds of friend functions and non-member operators of public types.
FRIEND_KINDS = ("friend", "template_friend", "free_operator", "template_free_operator")

# Namespace patterns considered internal (not public API)
INTERNAL_NAMESPACE_PATTERNS = (
    "::detail::",
    "::detail",
    "::internal::",
    "::internal",
    "::impl::",
)


def is_internal_name(qualified_name: str) -> bool:
    """Check if a symbol is in an internal/detail namespace."""
    for pattern in INTERNAL_NAMESPACE_PATTERNS:
        if pattern in qualified_name:
            return True
    return False


def get_comment_markers(comment_node: Optional[dict]) -> tuple[bool, bool]:
    """Check declaration comment markers for \\api and \\brief."""
    if not comment_node:
        return False, False
    text = comment_node["text"]
    return bool(re.search(r"[\\@]api\b", text)), bool(re.search(r"[\\@]brief\b", text))


def build_qualified_name(name: str, namespace_stack: list[str]) -> str:
    """Build fully qualified name from namespace stack."""
    prefix = "::".join(namespace_stack)
    return f"{prefix}::{name}" if prefix else name


def extract_signature(node: dict) -> str:
    """Extract a human-readable signature from a semantic declaration."""
    kind = node.get("kind", "")
    name = node.get("name", "")
    type_info = node.get("type", {}).get("qualType", "")

    if kind in (
        "FunctionDecl",
        "CXXMethodDecl",
        "FunctionTemplateDecl",
        "CXXConstructorDecl",
        "CXXDestructorDecl",
    ):
        return f"{name} : {type_info}" if type_info else name
    elif kind in ("TypeAliasDecl", "TypedefDecl", "TypeAliasTemplateDecl"):
        return f"using {name} = {type_info}" if type_info else f"using {name}"
    elif kind == "CXXRecordDecl":
        tag = node.get("tagUsed", "class")
        return f"{tag} {name}"
    elif kind == "EnumDecl":
        scoped = node.get("scopedEnumTag", "")
        signature = f"enum {scoped} {name}" if scoped else f"enum {name}"
        underlying_type = node.get("integer_type", "")
        return f"{signature} : {underlying_type}" if underlying_type else signature
    elif kind == "EnumConstantDecl":
        value = node.get("value")
        return f"{name} = {value}" if value is not None else name
    elif kind in ("VarDecl", "FieldDecl"):
        return f"{name} : {type_info}" if type_info else name
    return name


def takes_type(func: dict, type_name: str) -> bool:
    """Whether a function (or function template) has a parameter mentioning `type_name`."""
    if func.get("kind") == "FunctionTemplateDecl":
        func = next((c for c in func.get("inner", []) if c.get("kind") == "FunctionDecl"), func)
    pattern = re.compile(rf"\b{re.escape(type_name)}\b")
    return any(
        pattern.search(p.get("type", {}).get("qualType", ""))
        for p in func.get("inner", [])
        if p.get("kind") == "ParmVarDecl"
    )


def function_template_declaration(node: dict) -> Optional[dict]:
    """Return the function declaration wrapped by a function template."""
    if node.get("kind") != "FunctionTemplateDecl":
        return node
    return next(
        (
            child
            for child in node.get("inner", [])
            if child.get("kind") in ("FunctionDecl", "CXXMethodDecl", "CXXConstructorDecl")
        ),
        None,
    )


def function_template_is_deleted(node: dict) -> bool:
    """Whether a function template's declaration is explicitly deleted."""
    declaration = function_template_declaration(node)
    return bool(declaration and declaration.get("explicitlyDeleted"))


def function_signature(node: dict, extern_c: bool = False, explicit_specifier: str = "") -> str:
    """Signature of a FunctionDecl or FunctionTemplateDecl in the lock-file format."""
    name = node.get("name", "")
    target = function_template_declaration(node) or node
    type_info = target.get("type", {}).get("qualType", "")
    base_sig = f"{name} : {type_info}" if type_info else name
    return enrich_signature(base_sig, target, extern_c, explicit_specifier)


# Map clang attribute node kinds to their C++ standard attribute spelling.
ATTR_SPELLINGS = {
    "WarnUnusedResultAttr": "nodiscard",
    "DeprecatedAttr": "deprecated",
    "NoReturnAttr": "noreturn",
    "CXX11NoReturnAttr": "noreturn",
    "UnusedAttr": "maybe_unused",
    "CarriesDependencyAttr": "carries_dependency",
    "LikelyAttr": "likely",
    "UnlikelyAttr": "unlikely",
}


def extract_attributes(node: dict) -> list[str]:
    """Collect C++ standard attribute spellings ([[...]]) from a decl node.

    Only explicit (non-implicit) attributes with a known standard spelling are
    reported, so that adding/removing/changing e.g. [[nodiscard]] or
    [[deprecated]] is detected as an API change while implicit compiler
    attributes are ignored.
    """
    attrs: list[str] = []
    for child in node.get("inner", []):
        kind = child.get("kind", "")
        if not kind.endswith("Attr"):
            continue
        if child.get("implicit"):
            continue
        spelling = ATTR_SPELLINGS.get(kind)
        if spelling:
            attrs.append(f"[[{spelling}]]")
    return attrs


def enrich_signature(
    base_signature: str,
    node: dict,
    extern_c: bool = False,
    explicit_specifier: str = "",
) -> str:
    """Add API-relevant qualifiers to a signature.

    Captures properties that are part of the public contract but are not part of
    the plain clang qualType: explicit-specifiers, ``constexpr``, ``extern``
    storage, ``extern "C"`` linkage, and C++ standard attributes.
    """
    prefixes: list[str] = []
    if explicit_specifier:
        prefixes.append(explicit_specifier)
    if extern_c:
        prefixes.append('extern "C"')
    if node.get("storageClass") == "extern":
        prefixes.append("extern")
    if node.get("storageClass") == "static":
        prefixes.append("static")
    if node.get("constexpr"):
        prefixes.append("constexpr")

    result = base_signature
    if prefixes:
        result = " ".join(prefixes) + " " + result

    attrs = extract_attributes(node)
    if attrs:
        result = result + " " + " ".join(attrs)
    return result


def map_kind(node: dict) -> str:
    """Map declaration kind to the lock-file schema."""
    kind = node.get("kind", "")
    mapping = {
        "FunctionDecl": "function",
        "CXXMethodDecl": "method",
        "CXXConstructorDecl": "constructor",
        "CXXDestructorDecl": "destructor",
        "TypeAliasDecl": "type_alias",
        "TypedefDecl": "type_alias",
        "TypeAliasTemplateDecl": "template_type_alias",
        "FunctionTemplateDecl": "template_function",
        "ClassTemplateDecl": "template_class",
        "EnumDecl": "enum",
        "EnumConstantDecl": "enum_value",
        "VarDecl": "variable",
        "FieldDecl": "field",
    }
    if kind == "CXXRecordDecl":
        tag = node.get("tagUsed", "class")
        return "struct" if tag == "struct" else "class"
    return mapping.get(kind, kind)


def is_in_target_files(file_path: str, target_files: set[str]) -> bool:
    """Check if a file path matches one of our target header files."""
    if not file_path:
        return False
    # Normalize: remove leading ./ and normalize path
    normalized = os.path.normpath(file_path)
    for target in target_files:
        norm_target = os.path.normpath(target)
        if normalized == norm_target:
            return True
        if normalized.endswith("/" + norm_target) or normalized.endswith(os.sep + norm_target):
            return True
    return False


def find_comment(node: dict) -> Optional[dict]:
    """Find FullComment node in a declaration's inner nodes."""
    for child in node.get("inner", []):
        if child.get("kind") == "FullComment":
            return child
    return None


def _get_underlying_type_for_alias(declarations: dict, name: str, qualified_name: str) -> Optional[str]:
    """Find the canonical alias target supplied by libclang."""

    def search(node: dict, ns_stack: list[str]) -> Optional[str]:
        kind = node.get("kind", "")
        node_name = node.get("name", "")

        if kind == "NamespaceDecl":
            new_stack = ns_stack + [node_name] if node_name else ns_stack
            for child in node.get("inner", []):
                result = search(child, new_stack)
                if result is not None:
                    return result
            return None

        if kind in ("TypeAliasDecl", "TypedefDecl") and node_name == name:
            node_qualified = build_qualified_name(node_name, ns_stack)
            if node_qualified == qualified_name:
                return node.get("resolved_type", node.get("type", {}).get("qualType", ""))

        if kind == "TypeAliasTemplateDecl" and node_name == name:
            node_qualified = build_qualified_name(node_name, ns_stack)
            if node_qualified == qualified_name:
                # Get type from inner TypeAliasDecl
                for child in node.get("inner", []):
                    if child.get("kind") == "TypeAliasDecl":
                        return child.get("resolved_type", child.get("type", {}).get("qualType", ""))

        # Recurse (including into classes for nested types)
        for child in node.get("inner", []):
            result = search(child, ns_stack)
            if result is not None:
                return result
        return None

    for node in declarations.get("inner", []):
        result = search(node, [])
        if result is not None:
            return result
    return None


def build_file_map(declarations: dict) -> dict[str, str]:
    """Index explicit source ownership supplied by libclang."""
    file_map: dict[str, str] = {}

    def dfs(node: dict):
        node_id = node.get("id", "")
        loc = node.get("loc", {})
        if node_id:
            file_map[node_id] = loc.get("file", "")
        for child in node.get("inner", []):
            dfs(child)

    dfs(declarations)
    return file_map


def extract_declarations(
    declarations: dict,
    target_files: set[str],
    target_label: str,
    public_files: Optional[set[str]] = None,
) -> ApiSurface:
    """Apply public API policy to semantic declarations projected by libclang."""
    symbols: list[ApiSymbol] = []

    # Pre-compute file ownership for all nodes
    file_map = build_file_map(declarations)
    node_map: dict[str, dict] = {}

    def index_nodes(node: dict):
        node_id = node.get("id")
        if node_id:
            node_map[node_id] = node
        for child in node.get("inner", []):
            index_nodes(child)

    index_nodes(declarations)
    public_files = public_files if public_files is not None else target_files
    reachable: set[str] = set()

    def follow_references(node: dict):
        for node_id in node.get("type_references", []):
            target = node_map.get(node_id)
            if target and is_in_target_files(file_map.get(node_id, ""), public_files):
                reachable.add(node_id)

    constructor_access: dict[str, str] = {}

    def index_constructor_access(node: dict):
        if node.get("kind") == "CXXRecordDecl":
            access = "private" if node.get("tagUsed") == "class" else "public"
            for child in node.get("inner", []):
                if child.get("kind") == "AccessSpecDecl":
                    access = child.get("access", access)
                    continue
                declaration = function_template_declaration(child)
                if declaration and declaration.get("kind") == "CXXConstructorDecl":
                    for declaration_node in (child, declaration):
                        if declaration_node.get("id"):
                            constructor_access[declaration_node["id"]] = access
                index_constructor_access(child)
            return
        for child in node.get("inner", []):
            index_constructor_access(child)

    index_constructor_access(declarations)

    def get_explicit_specifier(node: dict) -> str:
        return node.get("explicit_specifier", "")

    # Pre-compute the set of qualified names that have a complete class/struct
    # definition, so forward declarations of already-defined types are not
    # reported as separate incomplete-type symbols.
    defined_record_qnames: set[str] = set()

    def _collect_defined(node: dict, ns_stack: list[str]):
        kind = node.get("kind", "")
        name = node.get("name", "")
        if kind == "NamespaceDecl":
            new_stack = ns_stack + [name] if name else ns_stack
            for child in node.get("inner", []):
                _collect_defined(child, new_stack)
            return
        if kind in ("CXXRecordDecl", "ClassTemplateSpecializationDecl") and name and node.get("completeDefinition"):
            defined_record_qnames.add(build_qualified_name(name, ns_stack))
        for child in node.get("inner", []):
            _collect_defined(child, ns_stack)

    for _n in declarations.get("inner", []):
        _collect_defined(_n, [])

    # Track emitted forward declarations to avoid duplicates.
    seen_forward: set[str] = set()
    template_record_ids: set[str] = set()

    def get_node_file(node: dict) -> str:
        return file_map.get(node.get("id", ""), "")

    def get_line(node: dict) -> int:
        loc = node.get("loc", {})
        return loc.get("line", 0)

    def make_relative(file_path: str) -> str:
        if not file_path:
            return ""
        for target in target_files:
            if file_path.endswith(target) or file_path == target:
                return target
        return file_path

    def is_final_class(node: dict) -> bool:
        return any(child.get("kind") == "FinalAttr" for child in node.get("inner", []))

    def add_friend(friend_decl: dict, class_name: str, ns_scope: list[str], extern_c: bool):
        """Record a friend function (incl. hidden friends) of an exposed class.

        Only friends with a parameter of the class type are callable by users (via ADL);
        others merely grant access to internals and are not API.
        """
        func = next(
            (c for c in friend_decl.get("inner", []) if c.get("kind") in ("FunctionDecl", "FunctionTemplateDecl")),
            None,
        )
        if func is None or func.get("explicitlyDeleted"):
            return
        name = func.get("name", "")
        func_file = get_node_file(func)
        if not name or not takes_type(func, class_name):
            return
        qualified = build_qualified_name(name, ns_scope)
        if is_internal_name(qualified):
            return
        follow_references(func)
        is_template = func.get("kind") == "FunctionTemplateDecl"
        has_api, has_brief = get_comment_markers(find_comment(func) or find_comment(friend_decl))
        symbols.append(
            ApiSymbol(
                name=name,
                qualified_name=qualified,
                kind="template_friend" if is_template else "friend",
                signature=function_signature(func, extern_c),
                file=make_relative(func_file),
                line=get_line(func),
                has_api_marker=has_api,
                has_brief_doc=has_brief,
            )
        )

    def walk(
        node: dict,
        namespace_stack: list[str],
        access: str = "public",
        extern_c: bool = False,
        scope_ns: Optional[list[str]] = None,
        exposed_parent: bool = False,
    ):
        kind = node.get("kind", "")
        name = node.get("name", "")
        effective_file = get_node_file(node)
        line = get_line(node)
        in_target = is_in_target_files(effective_file, target_files) or node.get("id") in reachable or exposed_parent

        # Handle namespaces
        if kind == "NamespaceDecl":
            ns_name = name if name else ""
            new_stack = namespace_stack + [ns_name] if ns_name else namespace_stack
            for child in node.get("inner", []):
                walk(child, new_stack, "public", extern_c)
            return

        # Handle extern "C" / extern "C++" linkage specifications.
        if kind == "LinkageSpecDecl":
            is_c = node.get("language") == "C"
            for child in node.get("inner", []):
                walk(child, namespace_stack, access, extern_c or is_c)
            return

        # Handle explicit (extern) template instantiations, e.g.
        # `extern template class Foo<int>;`.
        if kind == "ClassTemplateSpecializationDecl":
            if not in_target or not name or access not in ("public", "protected"):
                return
            args = []
            for child in node.get("inner", []):
                if child.get("kind") == "TemplateArgument":
                    args.append(child.get("type", {}).get("qualType", ""))
            arg_str = ", ".join(a for a in args if a)
            display = f"{name}<{arg_str}>"
            qualified = build_qualified_name(display, namespace_stack)
            if is_internal_name(qualified) or qualified in seen_forward:
                return
            follow_references(node)
            seen_forward.add(qualified)
            tag = node.get("tagUsed", "class")
            kind_str = "extern_template" if access == "public" else "protected_extern_template"
            symbols.append(
                ApiSymbol(
                    name=name,
                    qualified_name=qualified,
                    kind=kind_str,
                    signature=f"extern template {tag} {display}",
                    file=make_relative(effective_file),
                    line=line,
                    has_api_marker=False,
                    has_brief_doc=False,
                )
            )
            return

        # Handle class/struct declarations
        if kind == "CXXRecordDecl":
            is_definition = node.get("completeDefinition", False)
            if not in_target:
                return

            # Forward-declared / incomplete type (e.g. pimpl `class Impl;`).
            if not is_definition:
                if (
                    node.get("id") not in template_record_ids
                    and in_target
                    and name
                    and access in ("public", "protected")
                ):
                    qualified = build_qualified_name(name, namespace_stack)
                    if (
                        not is_internal_name(qualified)
                        and qualified not in defined_record_qnames
                        and qualified not in seen_forward
                    ):
                        seen_forward.add(qualified)
                        fwd_kind = "forward_class" if access == "public" else "protected_forward_class"
                        symbols.append(
                            ApiSymbol(
                                name=name,
                                qualified_name=qualified,
                                kind=fwd_kind,
                                signature=extract_signature(node),
                                file=make_relative(effective_file),
                                line=line,
                                has_api_marker=False,
                                has_brief_doc=False,
                            )
                        )
                return

            if node.get("id") not in template_record_ids and in_target and name and access in ("public", "protected"):
                qualified = build_qualified_name(name, namespace_stack)
                if not is_internal_name(qualified):
                    follow_references(node)
                    comment = find_comment(node)
                    has_api, has_brief = get_comment_markers(comment)
                    rec_kind = map_kind(node)
                    if access == "protected":
                        rec_kind = "protected_" + rec_kind
                    symbols.append(
                        ApiSymbol(
                            name=name,
                            qualified_name=qualified,
                            kind=rec_kind,
                            signature=extract_signature(node),
                            file=make_relative(effective_file),
                            line=line,
                            has_api_marker=has_api,
                            has_brief_doc=has_brief,
                        )
                    )

            # Walk class members
            member_access = "private" if node.get("tagUsed") == "class" else "public"
            new_stack = namespace_stack + [name] if name else namespace_stack
            # Friend functions live in the innermost enclosing namespace, not in the class.
            ns_scope = scope_ns if scope_ns is not None else namespace_stack
            class_exposed = (
                bool(name)
                and access in ("public", "protected")
                and not is_internal_name(build_qualified_name(name, namespace_stack))
            )
            for child in node.get("inner", []):
                child_kind = child.get("kind", "")
                if child_kind == "AccessSpecDecl":
                    member_access = child.get("access", member_access)
                elif child_kind == "CXXRecordDecl" and child.get("name") == name:
                    continue  # Skip injected-class-name
                elif child_kind == "FriendDecl":
                    # Friend access is independent of the section it is declared in.
                    if class_exposed:
                        add_friend(child, name, ns_scope, extern_c)
                elif member_access != "protected" or not is_final_class(node):
                    walk(child, new_stack, member_access, extern_c, ns_scope, in_target and class_exposed)
            return

        # Handle ClassTemplateDecl
        if kind == "ClassTemplateDecl":
            if not in_target or not name or access != "public":
                return
            qualified = build_qualified_name(name, namespace_stack)
            if is_internal_name(qualified):
                return
            follow_references(node)
            comment = find_comment(node)
            has_api, has_brief = get_comment_markers(comment)
            symbols.append(
                ApiSymbol(
                    name=name,
                    qualified_name=qualified,
                    kind="template_class",
                    signature=extract_signature(node),
                    file=make_relative(effective_file),
                    line=line,
                    has_api_marker=has_api,
                    has_brief_doc=has_brief,
                )
            )
            for child in node.get("inner", []):
                if child.get("kind") == "CXXRecordDecl":
                    template_record_ids.add(child.get("id", ""))
                    walk(child, namespace_stack, access, exposed_parent=True)
            return

        # Handle FunctionTemplateDecl
        if kind == "FunctionTemplateDecl":
            if not in_target or not name or access not in ("public", "protected"):
                return
            if function_template_is_deleted(node):
                return
            qualified = build_qualified_name(name, namespace_stack)
            if is_internal_name(qualified):
                return
            follow_references(node)
            inner_func = function_template_declaration(node)
            type_info = inner_func.get("type", {}).get("qualType", "") if inner_func else ""
            comment = find_comment(node)
            has_api, has_brief = get_comment_markers(comment)
            base_sig = f"{name} : {type_info}" if type_info else name
            signature = enrich_signature(
                base_sig,
                inner_func or node,
                extern_c,
                get_explicit_specifier(inner_func) if inner_func else "",
            )
            tmpl_kind = "template_function" if access == "public" else "protected_template_function"
            symbols.append(
                ApiSymbol(
                    name=name,
                    qualified_name=qualified,
                    kind=tmpl_kind,
                    signature=signature,
                    file=make_relative(effective_file),
                    line=line,
                    has_api_marker=has_api,
                    has_brief_doc=has_brief,
                )
            )
            return

        # Handle TypeAliasTemplateDecl
        if kind == "TypeAliasTemplateDecl":
            if not in_target or not name or access != "public":
                return
            qualified = build_qualified_name(name, namespace_stack)
            if is_internal_name(qualified):
                return
            follow_references(node)
            underlying = ""
            for child in node.get("inner", []):
                if child.get("kind") == "TypeAliasDecl":
                    underlying = child.get("type", {}).get("qualType", "")
                    break
            comment = find_comment(node)
            has_api, has_brief = get_comment_markers(comment)
            symbols.append(
                ApiSymbol(
                    name=name,
                    qualified_name=qualified,
                    kind="template_type_alias",
                    signature=f"using {name} = {underlying}" if underlying else f"using {name}",
                    file=make_relative(effective_file),
                    line=line,
                    has_api_marker=has_api,
                    has_brief_doc=has_brief,
                )
            )
            return

        # Handle regular declarations
        if kind in (
            "FunctionDecl",
            "CXXMethodDecl",
            "CXXConstructorDecl",
            "CXXDestructorDecl",
            "TypeAliasDecl",
            "TypedefDecl",
            "EnumDecl",
            "EnumConstantDecl",
            "VarDecl",
            "FieldDecl",
        ):
            if not in_target or not name or access not in ("public", "protected"):
                return
            if node.get("explicitlyDeleted"):
                return
            qualified = build_qualified_name(name, namespace_stack)
            if is_internal_name(qualified):
                return
            follow_references(node)
            comment = find_comment(node)
            has_api, has_brief = get_comment_markers(comment)
            decl_kind = map_kind(node)
            if access == "protected":
                decl_kind = "protected_" + decl_kind
            symbols.append(
                ApiSymbol(
                    name=name,
                    qualified_name=qualified,
                    kind=decl_kind,
                    signature=enrich_signature(
                        extract_signature(node),
                        node,
                        extern_c,
                        get_explicit_specifier(node) if kind == "CXXConstructorDecl" else "",
                    ),
                    file=make_relative(effective_file),
                    line=line,
                    has_api_marker=has_api,
                    has_brief_doc=has_brief,
                )
            )
            if kind == "EnumDecl":
                for child in node.get("inner", []):
                    if child.get("kind") == "EnumConstantDecl":
                        walk(child, namespace_stack + [name], access, exposed_parent=True)
            return

        # Recurse into other nodes
        for child in node.get("inner", []):
            walk(child, namespace_stack, access)

    while True:
        old_reachable = set(reachable)
        symbols.clear()
        seen_forward.clear()
        template_record_ids.clear()
        for node in declarations.get("inner", []):
            walk(node, [], "public")
        if reachable == old_reachable:
            break

    # --- Follow type aliases to underlying classes ---
    # Build an index of all class/struct definitions by qualified name
    class_index: dict[str, dict] = {}  # qualified_name -> CXXRecordDecl node
    class_qname_by_id: dict[int, str] = {}
    ns_operators: dict[str, list[dict]] = {}  # namespace -> namespace-scope operator decls
    enum_index: dict[str, dict] = {}  # qualified_name -> EnumDecl node

    def index_classes(node: dict, ns_stack: list[str]):
        kind = node.get("kind", "")
        name = node.get("name", "")

        if kind == "NamespaceDecl":
            new_stack = ns_stack + [name] if name else ns_stack
            for child in node.get("inner", []):
                index_classes(child, new_stack)
            return

        if kind == "CXXRecordDecl" and name and node.get("completeDefinition"):
            qualified = build_qualified_name(name, ns_stack)
            class_index[qualified] = node
            class_qname_by_id[id(node)] = qualified

        if kind == "EnumDecl" and name and node.get("inner"):
            enum_index[build_qualified_name(name, ns_stack)] = node

        if kind == "ClassTemplateDecl" and name:
            qualified = build_qualified_name(name, ns_stack)
            # Find the inner CXXRecordDecl
            for child in node.get("inner", []):
                if child.get("kind") == "CXXRecordDecl" and child.get("completeDefinition"):
                    class_index[qualified] = child
                    class_qname_by_id[id(child)] = qualified
                    break

        for child in node.get("inner", []):
            index_classes(child, ns_stack)

    for node in declarations.get("inner", []):
        index_classes(node, [])

    def index_operators(node: dict, ns_stack: list[str]):
        kind = node.get("kind", "")
        name = node.get("name", "")
        if kind == "NamespaceDecl":
            new_stack = ns_stack + [name] if name else ns_stack
            for child in node.get("inner", []):
                index_operators(child, new_stack)
        elif kind == "LinkageSpecDecl":
            for child in node.get("inner", []):
                index_operators(child, ns_stack)
        elif (
            kind in ("FunctionDecl", "FunctionTemplateDecl")
            and name.startswith("operator")
            and not node.get("explicitlyDeleted")
        ):
            ns_operators.setdefault("::".join(ns_stack), []).append(node)

    for node in declarations.get("inner", []):
        index_operators(node, [])

    # For each type alias that references a class, extract the class's public members
    alias_symbols = [s for s in symbols if s.kind in ("type_alias", "template_type_alias")]
    followed_members: list[ApiSymbol] = []

    def _resolve_class_node(
        type_name: str, alias_qualified_name: str = "", index: Optional[dict[str, dict]] = None
    ) -> Optional[dict]:
        """Resolve a type name to its declaration node in the given index (default: class index)."""
        class_index_ = class_index if index is None else index
        name = type_name.lstrip(":")
        base = name.split("<")[0].strip()
        if base.startswith("std::") or base.startswith("__"):
            return None
        node = class_index_.get(base)
        if not node and alias_qualified_name and "::" in alias_qualified_name:
            alias_namespace = alias_qualified_name.rsplit("::", 1)[0]
            if base.startswith("impl::"):
                node = class_index_.get(f"{alias_namespace}::{base}")
            elif "::" not in base:
                node = class_index_.get(f"{alias_namespace}::{base}")
        if not node:
            for key, n in class_index_.items():
                if key.endswith("::" + base.split("::")[-1]) and base.endswith(key.split("::")[-1]):
                    node = n
                    break
        return node

    def _get_inherited_constructors(class_node: dict) -> list[tuple[dict, dict, dict, str]]:
        inherited = []
        for child in class_node.get("inner", []):
            if child.get("kind") != "ConstructorUsingShadowDecl":
                continue
            target_id = child.get("target", {}).get("id", "")
            target = node_map.get(target_id)
            if not target:
                continue
            constructor = function_template_declaration(target)
            if not constructor or constructor.get("kind") != "CXXConstructorDecl":
                continue
            if constructor.get("explicitlyDeleted"):
                continue
            access = constructor_access.get(target_id, constructor_access.get(constructor.get("id", ""), "private"))
            if access not in ("public", "protected"):
                continue
            if access == "protected" and is_final_class(class_node):
                continue
            inherited.append((child, target, constructor, access))
        return inherited

    def add_inherited_constructor(
        shadow: dict,
        target: dict,
        constructor: dict,
        access: str,
        name: str,
        qualified_name: str,
        output: list[ApiSymbol],
        file_path: str,
    ):
        type_info = constructor.get("type", {}).get("qualType", "")
        base_signature = f"{name} : {type_info}" if type_info else name
        kind = "template_function" if target.get("kind") == "FunctionTemplateDecl" else "constructor"
        if access == "protected":
            kind = "protected_" + kind
        has_api, has_brief = get_comment_markers(find_comment(target))
        output.append(
            ApiSymbol(
                name=name,
                qualified_name=qualified_name,
                kind=kind,
                signature=enrich_signature(
                    base_signature, constructor, explicit_specifier=get_explicit_specifier(constructor)
                ),
                file=make_relative(file_path),
                line=get_line(shadow),
                has_api_marker=has_api,
                has_brief_doc=has_brief,
            )
        )

    exposed_class_kinds = {
        "class",
        "struct",
        "template_class",
        "protected_class",
        "protected_struct",
        "protected_template_class",
    }
    exposed_class_qnames = {symbol.qualified_name for symbol in symbols if symbol.kind in exposed_class_kinds}
    for class_node in class_index.values():
        class_qname = class_qname_by_id.get(id(class_node), "")
        class_file = get_node_file(class_node)
        class_name = class_node.get("name", "")
        if (
            not class_name
            or not class_qname
            or is_internal_name(class_qname)
            or class_qname not in exposed_class_qnames
        ):
            continue
        constructor_qname = f"{class_qname}::{class_name}"
        for shadow, target, constructor, access in _get_inherited_constructors(class_node):
            add_inherited_constructor(
                shadow,
                target,
                constructor,
                access,
                class_name,
                constructor_qname,
                symbols,
                class_file,
            )

    def _get_public_members(
        class_node: dict,
        visited: Optional[set] = None,
        include_constructors: bool = True,
    ) -> list[tuple[dict, str]]:
        """Get public/protected members, including those inherited via public bases."""
        if visited is None:
            visited = set()
        node_id = id(class_node)
        if node_id in visited:
            return []
        visited.add(node_id)

        members: list[tuple[dict, str]] = []
        member_access = "private" if class_node.get("tagUsed") == "class" else "public"
        declared_names = {child.get("name") for child in class_node.get("inner", []) if child.get("name")}
        for child in class_node.get("inner", []):
            if child.get("kind") != "UsingDecl":
                continue
            for target_ref in child.get("targets", []):
                target = node_map.get(target_ref.get("id", ""))
                if target and target.get("name"):
                    declared_names.add(target["name"])

        for child in class_node.get("inner", []):
            child_kind = child.get("kind", "")
            if child_kind == "AccessSpecDecl":
                member_access = child.get("access", member_access)
                continue

            if member_access not in ("public", "protected"):
                continue
            if child.get("explicitlyDeleted"):
                continue

            if child_kind == "FunctionTemplateDecl" and function_template_is_deleted(child):
                continue
            if child_kind == "CXXConstructorDecl" and not include_constructors:
                continue
            if child_kind == "UsingDecl":
                for target_ref in child.get("targets", []):
                    target = node_map.get(target_ref.get("id", ""))
                    declaration = function_template_declaration(target) if target else None
                    if (
                        target
                        and target.get("kind")
                        in (
                            "CXXMethodDecl",
                            "FunctionTemplateDecl",
                            "FieldDecl",
                        )
                        and not target.get("explicitlyDeleted")
                        and not (declaration and declaration.get("kind") in ("CXXConstructorDecl", "CXXDestructorDecl"))
                    ):
                        members.append((target, member_access))
                continue
            if child_kind == "FunctionTemplateDecl" and not include_constructors:
                declaration = function_template_declaration(child)
                if declaration and declaration.get("kind") == "CXXConstructorDecl":
                    continue

            child_name = child.get("name", "")
            if not child_name:
                continue

            if child_kind in (
                "CXXMethodDecl",
                "CXXConstructorDecl",
                "CXXDestructorDecl",
                "FunctionTemplateDecl",
                "FieldDecl",
            ):
                members.append((child, member_access))

        # Walk public base classes and include their public members
        for base in class_node.get("bases", []):
            if base.get("access") != "public":
                continue
            base_type = base.get("type", {}).get("qualType", "")
            base_node = _resolve_class_node(base_type)
            if base_node:
                members.extend(
                    (child, access)
                    for child, access in _get_public_members(base_node, visited, include_constructors=False)
                    if child.get("name") not in declared_names
                )

        return members

    def _get_friend_functions(class_node: dict, visited: Optional[set] = None) -> list[dict]:
        """ADL-callable friend functions of a class and of its public bases."""
        if visited is None:
            visited = set()
        if id(class_node) in visited:
            return []
        visited.add(id(class_node))

        friends = []
        for child in class_node.get("inner", []):
            if child.get("kind") != "FriendDecl":
                continue
            func = next(
                (c for c in child.get("inner", []) if c.get("kind") in ("FunctionDecl", "FunctionTemplateDecl")),
                None,
            )
            if (
                func
                and func.get("name")
                and not func.get("explicitlyDeleted")
                and takes_type(func, class_node.get("name", ""))
            ):
                friends.append(func)
        for base in class_node.get("bases", []):
            if base.get("access") != "public":
                continue
            base_node = _resolve_class_node(base.get("type", {}).get("qualType", ""))
            if base_node:
                friends.extend(_get_friend_functions(base_node, visited))
        return friends

    def _get_free_operators(class_node: dict) -> list[dict]:
        """Non-member operators with a parameter of the class type, declared in the class's internal namespace."""
        class_qname = class_qname_by_id.get(id(class_node), "")
        class_ns, _, simple_name = class_qname.rpartition("::")
        # Operators in public namespaces are already extracted as regular functions.
        if not class_ns or not is_internal_name(class_ns + "::x"):
            return []
        pattern = re.compile(rf"\b{re.escape(simple_name)}\b")
        result = []
        for op in ns_operators.get(class_ns, []):
            func = op
            if op.get("kind") == "FunctionTemplateDecl":
                func = next((c for c in op.get("inner", []) if c.get("kind") == "FunctionDecl"), op)
            params = [c for c in func.get("inner", []) if c.get("kind") == "ParmVarDecl"]
            if any(pattern.search(p.get("type", {}).get("qualType", "")) for p in params):
                result.append(op)
        return result

    for alias_sym in alias_symbols:
        # Find the original TypeAliasDecl/TypeAliasTemplateDecl node to get qualType
        underlying_type = _get_underlying_type_for_alias(declarations, alias_sym.name, alias_sym.qualified_name)
        if not underlying_type:
            continue

        # Skip external/standard library types
        base_name = underlying_type.lstrip(":").split("<")[0].strip()
        if base_name.startswith("std::") or base_name.startswith("__"):
            continue

        # Aliases to enums expose the enumerators under the alias name
        enum_node = _resolve_class_node(underlying_type, alias_sym.qualified_name, enum_index)
        if enum_node:
            scoped = enum_node.get("scopedEnumTag", "")
            enum_signature = f"enum {scoped} {alias_sym.name}" if scoped else f"enum {alias_sym.name}"
            integer_type = enum_node.get("integer_type", "")
            if integer_type:
                enum_signature += f" : {integer_type}"
            followed_members.append(
                ApiSymbol(
                    name=alias_sym.name,
                    qualified_name=alias_sym.qualified_name,
                    kind="enum",
                    signature=enum_signature,
                    file=alias_sym.file,
                    line=alias_sym.line,
                    has_api_marker=alias_sym.has_api_marker,
                    has_brief_doc=alias_sym.has_brief_doc,
                )
            )
            for child in enum_node.get("inner", []):
                if child.get("kind") != "EnumConstantDecl" or not child.get("name"):
                    continue
                has_api, has_brief = get_comment_markers(find_comment(child))
                followed_members.append(
                    ApiSymbol(
                        name=child["name"],
                        qualified_name=f"{alias_sym.qualified_name}::{child['name']}",
                        kind="enum_value",
                        signature=extract_signature(child),
                        file=alias_sym.file,
                        line=alias_sym.line,
                        has_api_marker=has_api,
                        has_brief_doc=has_brief,
                    )
                )
            continue

        # Look up in class index
        class_node = _resolve_class_node(underlying_type, alias_sym.qualified_name)
        if not class_node:
            continue

        # Friends and non-member operators are found via ADL and are part of the
        # public API of the aliased type; they live in the alias's namespace.
        alias_ns = alias_sym.qualified_name.rpartition("::")[0]
        for func, func_kind in [(f, "friend") for f in _get_friend_functions(class_node)] + [
            (o, "free_operator") for o in _get_free_operators(class_node)
        ]:
            func_name = func["name"]
            has_api, has_brief = get_comment_markers(find_comment(func))
            followed_members.append(
                ApiSymbol(
                    name=func_name,
                    qualified_name=build_qualified_name(func_name, alias_ns.split("::") if alias_ns else []),
                    kind=("template_" if func.get("kind") == "FunctionTemplateDecl" else "") + func_kind,
                    signature=function_signature(func),
                    file=alias_sym.file,
                    line=alias_sym.line,
                    has_api_marker=has_api,
                    has_brief_doc=has_brief,
                )
            )

        # Extract public members (including inherited)
        public_members = _get_public_members(class_node)
        for child, member_access in public_members:
            if member_access == "protected" and is_final_class(class_node):
                continue
            child_kind = child.get("kind", "")
            child_name = child.get("name", "")

            type_info = child.get("type", {}).get("qualType", "")
            attr_node = child
            inner_func = None
            if child_kind == "FunctionTemplateDecl":
                inner_func = function_template_declaration(child)
                if inner_func:
                    type_info = inner_func.get("type", {}).get("qualType", "")
                    attr_node = inner_func
            member_name = child_name
            if child_kind == "CXXConstructorDecl" or (
                child_kind == "FunctionTemplateDecl" and inner_func and inner_func.get("kind") == "CXXConstructorDecl"
            ):
                member_name = child_name if "<" in child_name else alias_sym.name

            # Use the alias's qualified name as the parent
            member_qualified = f"{alias_sym.qualified_name}::{member_name}"
            comment = find_comment(child)
            has_api, has_brief = get_comment_markers(comment)

            kind_str = {
                "CXXMethodDecl": "method",
                "CXXConstructorDecl": "constructor",
                "CXXDestructorDecl": "destructor",
                "FunctionTemplateDecl": "template_function",
                "FieldDecl": "field",
            }.get(child_kind, "method")
            if member_access == "protected":
                kind_str = "protected_" + kind_str

            base_sig = f"{member_name} : {type_info}" if type_info else member_name
            followed_members.append(
                ApiSymbol(
                    name=member_name,
                    qualified_name=member_qualified,
                    kind=kind_str,
                    signature=enrich_signature(
                        base_sig,
                        attr_node,
                        explicit_specifier=get_explicit_specifier(inner_func)
                        if child_kind == "FunctionTemplateDecl" and inner_func
                        else get_explicit_specifier(child)
                        if child_kind == "CXXConstructorDecl"
                        else "",
                    ),
                    file=alias_sym.file,
                    line=alias_sym.line,
                    has_api_marker=has_api,
                    has_brief_doc=has_brief,
                )
            )

        for shadow, target, constructor, access in _get_inherited_constructors(class_node):
            add_inherited_constructor(
                shadow,
                target,
                constructor,
                access,
                alias_sym.name,
                f"{alias_sym.qualified_name}::{alias_sym.name}",
                followed_members,
                alias_sym.file,
            )

    exposed_class_kinds = {
        "class",
        "struct",
        "template_class",
        "protected_class",
        "protected_struct",
        "protected_template_class",
    }
    exposed_class_qnames = {symbol.qualified_name for symbol in symbols if symbol.kind in exposed_class_kinds}
    for class_node in class_index.values():
        class_qname = class_qname_by_id.get(id(class_node), "")
        class_file = get_node_file(class_node)
        class_name = class_node.get("name", "")
        if (
            not class_name
            or not is_in_target_files(class_file, target_files)
            or class_qname not in exposed_class_qnames
        ):
            continue

        direct_member_ids = {id(child) for child in class_node.get("inner", [])}
        inherited_symbols: dict[tuple[str, str, str], ApiSymbol] = {}
        for child, member_access in _get_public_members(class_node):
            if id(child) in direct_member_ids:
                continue
            if member_access == "protected" and is_final_class(class_node):
                continue

            child_kind = child.get("kind", "")
            child_name = child.get("name", "")
            if child_kind in ("CXXConstructorDecl", "CXXDestructorDecl"):
                continue

            type_info = child.get("type", {}).get("qualType", "")
            attr_node = child
            inner_func = None
            if child_kind == "FunctionTemplateDecl":
                inner_func = function_template_declaration(child)
                if inner_func:
                    if inner_func.get("kind") in ("CXXConstructorDecl", "CXXDestructorDecl"):
                        continue
                    type_info = inner_func.get("type", {}).get("qualType", "")
                    attr_node = inner_func

            member_qualified = f"{class_qname}::{child_name}"
            comment = find_comment(child)
            has_api, has_brief = get_comment_markers(comment)
            kind_str = {
                "CXXMethodDecl": "method",
                "FunctionTemplateDecl": "template_function",
                "FieldDecl": "field",
            }.get(child_kind)
            if not kind_str:
                continue
            if member_access == "protected":
                kind_str = "protected_" + kind_str

            base_sig = f"{child_name} : {type_info}" if type_info else child_name
            signature = enrich_signature(base_sig, attr_node)
            key = (member_qualified, kind_str, signature)
            if key in inherited_symbols:
                existing = inherited_symbols[key]
                existing.has_api_marker = existing.has_api_marker or has_api
                existing.has_brief_doc = existing.has_brief_doc or has_brief
                continue
            inherited_symbols[key] = ApiSymbol(
                name=child_name,
                qualified_name=member_qualified,
                kind=kind_str,
                signature=signature,
                file=make_relative(class_file),
                line=get_line(class_node),
                has_api_marker=has_api,
                has_brief_doc=has_brief,
            )
        followed_members.extend(inherited_symbols.values())

    # Add followed members to the symbols list
    symbols.extend(followed_members)

    # A friend that is also declared at namespace scope (or reached through several
    # aliases) is reported once; the entry is documented if any declaration is.
    unique: dict[tuple, ApiSymbol] = {}
    kept: list[ApiSymbol] = []
    for sym in sorted(symbols, key=lambda x: x.kind in FRIEND_KINDS):  # stable: regular symbols first
        key = (sym.qualified_name, sym.signature)
        if sym.kind in FRIEND_KINDS and key in unique:
            existing = unique[key]
            existing.has_api_marker = existing.has_api_marker or sym.has_api_marker
            existing.has_brief_doc = existing.has_brief_doc or sym.has_brief_doc
            continue
        unique.setdefault(key, sym)
        kept.append(sym)
    symbols = kept

    # Sort for deterministic output
    symbols.sort(key=lambda s: (s.file, s.line, s.qualified_name))

    documented = [s for s in symbols if s.has_api_marker]
    undocumented = [s for s in symbols if not s.has_api_marker]

    # Lock file only tracks API shape (no file/line/doc metadata)
    lock_fields = ("name", "qualified_name", "kind", "signature")

    def to_lock_entry(s: ApiSymbol) -> dict:
        d = asdict(s)
        return {k: d[k] for k in lock_fields}

    return ApiSurface(
        target=target_label,
        symbols=[to_lock_entry(s) for s in documented],
        undocumented_symbols=[to_lock_entry(s) for s in undocumented],
    )


def main():
    parser = argparse.ArgumentParser(description="Extract public C++ API surface using libclang")
    parser.add_argument("--source", required=True, help="Combined translation unit to parse")
    parser.add_argument("--libclang", required=True, help="Hermetic libclang shared library")
    parser.add_argument("--flags-file", help="JSON array of compiler flags")
    parser.add_argument("--target-headers", help="Comma-separated target header paths to filter on")
    parser.add_argument("--target-headers-file", help="Path to newline-separated target header paths")
    parser.add_argument("--public-headers-file", help="Path to newline-separated transitive public header paths")
    parser.add_argument("--target-label", default="", help="Bazel target label (metadata)")
    parser.add_argument("--target", default="", help="Target label (alias for --target-label)")
    parser.add_argument("--output", default="-", help="Output file (- for stdout)")
    args = parser.parse_args()

    def collect_target_files() -> set[str]:
        target_files = set()
        if args.target_headers:
            for h in args.target_headers.split(","):
                h = h.strip()
                if not h:
                    continue
                target_files.add(h)
                target_files.add(os.path.normpath(h))
                target_files.add(os.path.abspath(h))
        if args.target_headers_file:
            with open(args.target_headers_file, "r", encoding="utf-8") as f:
                for line in f:
                    h = line.strip()
                    if not h:
                        continue
                    target_files.add(h)
                    target_files.add(os.path.normpath(h))
                    target_files.add(os.path.abspath(h))
        return target_files

    flags = []
    if args.flags_file:
        with open(args.flags_file, encoding="utf-8") as f:
            flags = json.load(f)
    try:
        declarations = parse(args.source, flags, args.libclang)
    except ParseError as error:
        parser.exit(1, f"API extraction failed: {error}\n")
    public_files = None
    if args.public_headers_file:
        with open(args.public_headers_file, encoding="utf-8") as f:
            public_files = {line.strip() for line in f if line.strip()}
    surface = extract_declarations(declarations, collect_target_files(), args.target_label or args.target, public_files)

    result = asdict(surface)
    output_json = json.dumps(result, indent=2, sort_keys=False) + "\n"

    if args.output == "-":
        sys.stdout.write(output_json)
    else:
        with open(args.output, "w", encoding="utf-8") as f:
            f.write(output_json)


if __name__ == "__main__":
    main()
