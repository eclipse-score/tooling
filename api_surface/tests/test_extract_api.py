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

"""End-to-end tests for extract_api.py.

Unlike test_api_extraction_validation.py (which reads API-surface JSON that Bazel
has already generated and only asserts on its contents), this module exercises the
*whole* pipeline end to end for every case: in-process libclang parsing followed by
semantic extraction, using production hermetic LLVM toolchain flags. Run with
`bazel test //api_surface/tests:extract_api_test`; no system clang is used.

Positive scenarios (one class each):
  1. Basic class: public methods extracted, private members excluded
  2. Type alias: follows 'using Foo = impl::Foo' to extract underlying members
  3. Inheritance: inherited public members are part of the public API
  4. Template alias: template type alias correctly extracts members
  5. Private changes: only public API tracked, private members ignored
  6. Types in signatures: struct members and method signatures captured
  7. Enum and free functions: enum values and free functions extracted
  8. Internal namespace filtering: detail::/internal:: namespaces excluded
  ... plus multi-inheritance, ref-qualifiers, member templates, globals,
  protected methods, constexpr members, forward declarations, extern "C",
  extern templates, C++ attributes and SFINAE.

Negative / stability scenarios (see TestPrivateChangeStability and
TestNegativeExtraction at the bottom of the file):
  - Changing only private members must NOT change the public API surface.
  - A real public API change (e.g. a renamed method) MUST be detected.
  - All-private classes and internal (detail::) namespaces expose nothing.
"""

import contextlib
import io
import json
import os
import subprocess
import sys
import tempfile
import unittest
from dataclasses import asdict

from api_surface import diff_api, extract_api
from api_surface.libclang_backend import ParseError, parse


def runfile(path):
    """Resolve execroot paths in parser flags to test runfiles."""
    if path.startswith("external/"):
        path = path[len("external/") :]
    elif path.startswith("../"):
        path = path[3:]
    elif not path.startswith("bazel-out/") and not os.path.isabs(path):
        path = "_main/" + path
    if path.startswith("bazel-out/"):
        path = "_main/" + path.split("/bin/", 1)[1]
    if os.path.isabs(path):
        return path
    return os.path.join(os.environ["TEST_SRCDIR"], path)


def parser_configuration():
    """Load the same flags used by the production parse action."""
    with open(runfile(os.environ["PARSER_FLAGS"]), encoding="utf-8") as f:
        flags = json.load(f)
    for i, flag in enumerate(flags):
        if flag.startswith("external/"):
            flags[i] = runfile(flag)
        elif "=external/" in flag:
            prefix, path = flag.split("=", 1)
            flags[i] = prefix + "=" + runfile(path)
        elif flag.startswith("-Bexternal/"):
            flags[i] = "-B" + runfile(flag[2:])
    return flags, runfile(os.environ["LIBCLANG_PATH"])


def run_extract_api(headers: list[str], target_files: list[str], public_files: list[str] | None = None) -> dict:
    """Run the same native parser and policy as the Bazel extraction action."""
    with tempfile.NamedTemporaryFile(mode="w", suffix=".cpp", delete=False, prefix="test_api_", dir=os.getcwd()) as f:
        for header in headers:
            f.write(f'#include "{os.path.abspath(header)}"\n')
        combined_path = f.name

    try:
        flags, library = parser_configuration()
        declarations = parse(combined_path, flags, library)
        eligible = set(public_files) if public_files is not None else None
        return asdict(extract_api.extract_declarations(declarations, set(target_files), "//test:target", eligible))
    finally:
        os.unlink(combined_path)


def get_test_header(name: str) -> str:
    """Get absolute path to a test header file."""
    test_dir = os.path.dirname(os.path.abspath(__file__))
    return os.path.join(test_dir, name)


def get_symbols(result: dict) -> list[dict]:
    """Get all symbols (documented + undocumented) from result."""
    return result.get("symbols", []) + result.get("undocumented_symbols", [])


def symbol_names(symbols: list[dict]) -> set[str]:
    """Extract just the names from a list of symbols."""
    return {s["name"] for s in symbols}


def qualified_names(symbols: list[dict]) -> set[str]:
    """Extract qualified names from a list of symbols."""
    return {s["qualified_name"] for s in symbols}


def find_symbol(symbols: list[dict], qualified_name: str) -> dict | None:
    """Find a symbol by qualified name."""
    for s in symbols:
        if s["qualified_name"] == qualified_name:
            return s
    return None


class TestDependencyReachability(unittest.TestCase):
    def test_only_changes_to_reachable_public_api_affect_the_lock(self):
        with tempfile.TemporaryDirectory(dir=os.getcwd()) as directory:
            public = os.path.join(directory, "public.h")
            dependency = os.path.join(directory, "dependency.h")
            with open(public, "w", encoding="utf-8") as f:
                f.write(
                    '#include "dependency.h"\n'
                    "struct Api { dep::Outer Make(); };\n"
                    "template<class T> using Alias = dep::AliasOnly;\n"
                )

            def extract(field_type, unused_type, private_type):
                with open(dependency, "w", encoding="utf-8") as f:
                    f.write(
                        "namespace dep {"
                        "struct Other;"
                        f"struct Inner {{ {field_type} value; Other* next; }};"
                        "struct Other { Inner* previous; };"
                        f"struct Unused {{ {unused_type} value; }};"
                        f"struct PrivateOnly {{ {private_type} value; }};"
                        "struct ProtectedBase { int value; };"
                        "struct PublicBase { int value; };"
                        "struct AliasOnly { int value; };"
                        "class Outer final : public PublicBase, private PrivateOnly, protected ProtectedBase {"
                        " public: Inner Get(); private: PrivateOnly* hidden; };"
                        "}"
                    )
                return run_extract_api([public], [public], [public, dependency])

            original = extract("int", "int", "int")
            names = qualified_names(get_symbols(original))
            self.assertTrue({"dep::Inner", "dep::Other", "dep::PublicBase", "dep::AliasOnly"} <= names)
            self.assertTrue({"dep::ProtectedBase", "dep::PrivateOnly", "dep::Unused"}.isdisjoint(names))
            self.assertEqual(original, extract("int", "long", "long"))
            self.assertNotEqual(original, extract("long", "int", "int"))


class TestBasicClass(unittest.TestCase):
    """Test case 1: Basic class extraction (matches astgard test_original.cpp)."""

    @classmethod
    def setUpClass(cls):
        header = get_test_header("basic_class.h")
        cls.result = run_extract_api([header], [header])
        cls.symbols = get_symbols(cls.result)

    def test_class_extracted(self):
        """The class itself is in the API surface."""
        self.assertIn("test::Calculator", qualified_names(self.symbols))

    def test_public_methods_extracted(self):
        """All public methods are extracted."""
        names = symbol_names(self.symbols)
        self.assertIn("add", names)
        self.assertIn("subtract", names)
        self.assertIn("multiply", names)
        self.assertIn("reset", names)

    def test_constructor_destructor_extracted(self):
        """Constructor and destructor are extracted."""
        names = symbol_names(self.symbols)
        self.assertIn("Calculator", names)  # constructor
        self.assertIn("~Calculator", names)  # destructor

    def test_private_members_excluded(self):
        """Private members are NOT in the API surface."""
        names = symbol_names(self.symbols)
        self.assertNotIn("result_", names)
        self.assertNotIn("initialized_", names)

    def test_method_signatures(self):
        """Method signatures contain return type and parameters."""
        sym = find_symbol(self.symbols, "test::Calculator::add")
        self.assertIsNotNone(sym)
        self.assertIn("int", sym["signature"])

    def test_method_kind(self):
        """Methods have correct kind."""
        sym = find_symbol(self.symbols, "test::Calculator::add")
        self.assertIsNotNone(sym)
        self.assertIn(sym["kind"], ("method",))


class TestTypeAlias(unittest.TestCase):
    """Test case 2: Type alias following (using Foo = impl::Foo)."""

    @classmethod
    def setUpClass(cls):
        header = get_test_header("type_alias.h")
        cls.result = run_extract_api([header], [header])
        cls.symbols = get_symbols(cls.result)

    def test_alias_itself_extracted(self):
        """The type alias declaration appears in the API."""
        self.assertIn("test::Point", qualified_names(self.symbols))

    def test_underlying_methods_extracted(self):
        """Public methods from the underlying impl class are exposed."""
        names = symbol_names(self.symbols)
        self.assertIn("x", names)
        self.assertIn("y", names)
        self.assertIn("distance", names)

    def test_members_qualified_under_alias(self):
        """Extracted members use the alias qualified name, not impl."""
        qnames = qualified_names(self.symbols)
        self.assertIn("test::Point::x", qnames)
        self.assertIn("test::Point::y", qnames)
        self.assertIn("test::Point::distance", qnames)
        # Should NOT appear under impl namespace
        self.assertNotIn("test::impl::PointImpl::x", qnames)

    def test_private_impl_members_excluded(self):
        """Private members from impl class are not exposed."""
        names = symbol_names(self.symbols)
        self.assertNotIn("x_", names)
        self.assertNotIn("y_", names)


class TestInheritance(unittest.TestCase):
    """Test case 3: Inheritance (matches astgard indirect type concept)."""

    @classmethod
    def setUpClass(cls):
        header = get_test_header("inheritance.h")
        cls.result = run_extract_api([header], [header])
        cls.symbols = get_symbols(cls.result)

    def test_alias_extracted(self):
        """The Circle type alias is in the API."""
        self.assertIn("test::Circle", qualified_names(self.symbols))

    def test_own_methods_extracted(self):
        """Circle's own public methods are extracted."""
        qnames = qualified_names(self.symbols)
        self.assertIn("test::Circle::Circle", qnames)  # constructor
        self.assertIn("test::Circle::radius", qnames)

    def test_inherited_methods_extracted(self):
        """Public methods from base class Shape are also extracted."""
        qnames = qualified_names(self.symbols)
        self.assertIn("test::Circle::area", qnames)
        self.assertIn("test::Circle::perimeter", qnames)

    def test_protected_base_members_exposed(self):
        symbol = find_symbol(self.symbols, "test::Circle::setDirty")
        self.assertIsNotNone(symbol)
        self.assertEqual(symbol["kind"], "protected_method")

    def test_private_base_members_excluded(self):
        """Private members from base class are NOT in public API."""
        names = symbol_names(self.symbols)
        self.assertNotIn("cached_area_", names)


class TestTemplateAlias(unittest.TestCase):
    """Test case 4: Template type alias."""

    @classmethod
    def setUpClass(cls):
        header = get_test_header("template_alias.h")
        cls.result = run_extract_api([header], [header])
        cls.symbols = get_symbols(cls.result)

    def test_template_alias_extracted(self):
        """The template type alias is in the API surface."""
        self.assertIn("test::Container", qualified_names(self.symbols))

    def test_template_members_extracted(self):
        """Public methods from the underlying template class are extracted."""
        names = symbol_names(self.symbols)
        self.assertIn("push", names)
        self.assertIn("pop", names)
        self.assertIn("size", names)
        self.assertIn("empty", names)

    def test_private_template_members_excluded(self):
        """Private members from template class are excluded."""
        names = symbol_names(self.symbols)
        self.assertNotIn("data_", names)
        self.assertNotIn("size_", names)


class TestPrivateChanges(unittest.TestCase):
    """Test case 5: Private changes don't affect public API (astgard test_private_changes)."""

    @classmethod
    def setUpClass(cls):
        header = get_test_header("private_changes.h")
        cls.result = run_extract_api([header], [header])
        cls.symbols = get_symbols(cls.result)

    def test_public_methods_only(self):
        """Only public methods appear in the API."""
        names = symbol_names(self.symbols)
        self.assertIn("StableApi", names)  # constructor
        self.assertIn("process", names)
        self.assertIn("name", names)

    def test_private_members_absent(self):
        """Private members and methods are not in API."""
        names = symbol_names(self.symbols)
        self.assertNotIn("name_", names)
        self.assertNotIn("history_", names)
        self.assertNotIn("cache_", names)
        self.assertNotIn("updateHistory", names)
        self.assertNotIn("clearCache", names)


class TestTypesInSignatures(unittest.TestCase):
    """Test case 6: Types used in signatures (astgard test_types_*)."""

    @classmethod
    def setUpClass(cls):
        header = get_test_header("types_in_signatures.h")
        cls.result = run_extract_api([header], [header])
        cls.symbols = get_symbols(cls.result)

    def test_struct_public_members(self):
        """Public members of structs are extracted."""
        qnames = qualified_names(self.symbols)
        self.assertIn("test::Point", qnames)
        self.assertIn("test::Point::x", qnames)
        self.assertIn("test::Point::y", qnames)
        self.assertIn("test::Point::distance", qnames)

    def test_signature_captures_types(self):
        """Method signatures include the types used."""
        sym = find_symbol(self.symbols, "test::GeometryCalculator::calculateMidpoint")
        self.assertIsNotNone(sym)
        self.assertIn("Point", sym["signature"])

    def test_public_field_type_changes_are_detected(self):
        """A field's type is API shape even without an alias."""
        original = _public_surface(_extract_source("struct Value { int payload; private: int cache; };"))
        changed = _public_surface(_extract_source("struct Value { double payload; private: int cache; };"))
        private_changed = _public_surface(_extract_source("struct Value { int payload; private: double cache; };"))
        self.assertEqual(original["Value::payload"], "payload : int")
        self.assertNotEqual(original, changed)
        self.assertEqual(original, private_changed)

    def test_indirect_type_in_api(self):
        """Line struct (which uses Point) is also part of the API."""
        qnames = qualified_names(self.symbols)
        self.assertIn("test::Line", qnames)
        self.assertIn("test::Line::length", qnames)

    def test_all_classes_extracted(self):
        """All public structs/classes are in the API."""
        qnames = qualified_names(self.symbols)
        self.assertIn("test::Point", qnames)
        self.assertIn("test::Line", qnames)
        self.assertIn("test::GeometryCalculator", qnames)


class TestEnumAndFreeFunctions(unittest.TestCase):
    """Test case 7: Enums and free functions."""

    @classmethod
    def setUpClass(cls):
        header = get_test_header("enum_and_free_functions.h")
        cls.result = run_extract_api([header], [header])
        cls.symbols = get_symbols(cls.result)

    def test_enum_extracted(self):
        """Scoped enum is in the API."""
        self.assertIn("test::Status", qualified_names(self.symbols))

    def test_enum_values_extracted(self):
        """Enum values are extracted."""
        qnames = qualified_names(self.symbols)
        self.assertIn("test::Status::kOk", qnames)
        self.assertIn("test::Status::kError", qnames)
        self.assertIn("test::Status::kTimeout", qnames)
        self.assertIn("test::Status::kCancelled", qnames)

    def test_free_functions_extracted(self):
        """Free (namespace-level) functions are extracted."""
        qnames = qualified_names(self.symbols)
        self.assertIn("test::Initialize", qnames)
        self.assertIn("test::Shutdown", qnames)
        self.assertIn("test::ProcessData", qnames)

    def test_function_signature(self):
        """Free function signature includes return type and params."""
        sym = find_symbol(self.symbols, "test::ProcessData")
        self.assertIsNotNone(sym)
        self.assertIn("int", sym["signature"])
        self.assertIn("char", sym["signature"])


class TestInternalNamespaceFiltering(unittest.TestCase):
    """Test case 8: Internal/detail namespaces are excluded."""

    @classmethod
    def setUpClass(cls):
        header = get_test_header("internal_namespace.h")
        cls.result = run_extract_api([header], [header])
        cls.symbols = get_symbols(cls.result)

    def test_public_class_extracted(self):
        """The public class is in the API."""
        qnames = qualified_names(self.symbols)
        self.assertIn("test::PublicService", qnames)
        self.assertIn("test::PublicService::start", qnames)
        self.assertIn("test::PublicService::stop", qnames)

    def test_detail_namespace_excluded(self):
        """Classes in detail:: namespace are NOT in the API."""
        qnames = qualified_names(self.symbols)
        self.assertNotIn("test::detail::InternalHelper", qnames)
        self.assertNotIn("test::detail::InternalHelper::doStuff", qnames)
        self.assertNotIn("test::detail::InternalHelper::compute", qnames)

    def test_internal_namespace_excluded(self):
        """Classes in internal:: namespace are NOT in the API."""
        qnames = qualified_names(self.symbols)
        self.assertNotIn("test::internal::AnotherInternal", qnames)
        self.assertNotIn("test::internal::AnotherInternal::internalMethod", qnames)


class TestLockFileFormat(unittest.TestCase):
    """Test that the lock file output format is correct (no file/line metadata)."""

    @classmethod
    def setUpClass(cls):
        header = get_test_header("basic_class.h")
        cls.result = run_extract_api([header], [header])

    def test_has_required_fields(self):
        """Symbols have name, qualified_name, kind, signature."""
        for sym in self.result.get("symbols", []):
            self.assertIn("name", sym)
            self.assertIn("qualified_name", sym)
            self.assertIn("kind", sym)
            self.assertIn("signature", sym)

    def test_no_file_metadata(self):
        """Symbols do NOT have file/line/doc metadata."""
        for sym in self.result.get("symbols", []) + self.result.get("undocumented_symbols", []):
            self.assertNotIn("file", sym)
            self.assertNotIn("line", sym)
            self.assertNotIn("has_api_marker", sym)
            self.assertNotIn("has_brief_doc", sym)

    def test_has_version(self):
        """Output has a version field."""
        self.assertIn("version", self.result)

    def test_documented_vs_undocumented_split(self):
        """Symbols with \\api marker go to 'symbols', others to 'undocumented_symbols'."""
        self.assertIn("symbols", self.result)
        self.assertIn("undocumented_symbols", self.result)


class TestCliModes(unittest.TestCase):
    """Test CLI mode selection behavior."""

    def test_ast_dump_mode_rejected(self):
        """The obsolete intermediate AST dump is not accepted."""
        test_dir = os.path.dirname(os.path.abspath(__file__))
        extract_script = os.path.join(os.path.dirname(test_dir), "extract_api.py")

        with tempfile.NamedTemporaryFile(mode="w", suffix=".h", delete=False, prefix="test_api_", dir=os.getcwd()) as f:
            f.write("// header for CLI mode test\n")
            header_path = f.name

        try:
            result = subprocess.run(
                [
                    sys.executable,
                    extract_script,
                    "--source",
                    header_path,
                    "--libclang",
                    parser_configuration()[1],
                    "--ast-json",
                    header_path,
                ],
                capture_output=True,
                text=True,
                timeout=30,
            )
        finally:
            os.unlink(header_path)

        self.assertEqual(result.returncode, 2)
        self.assertIn("unrecognized arguments", result.stderr)
        self.assertIn("--ast-json", result.stderr)

    def test_parse_error_rejects_partial_surface(self):
        """Error diagnostics must prevent extraction from a partial translation unit."""
        with self.assertRaisesRegex(ParseError, "error:"):
            _extract_source("class Broken { public: MissingType f(); };")

    def test_missing_include_rejects_partial_surface(self):
        """Missing transitive inputs are fatal."""
        with self.assertRaisesRegex(ParseError, "file not found"):
            _extract_source('#include "definitely_missing_api_header.h"\nvoid visible();')

    def test_macro_qualifiers_are_recovered_from_declarations(self):
        """Clang's printer supplies qualifiers introduced by macros."""
        result = _extract_source("""
            #define CE constexpr
            #define EX explicit(false)
            class Value {
            public:
                EX Value(int);
                CE int get() const { return 1; }
            };
            CE int limit = 10;
        """)
        symbols = get_symbols(result)
        for name, signature in (
            ("Value::Value", "explicit(false) Value : void (int)"),
            ("Value::get", "constexpr get : int () const"),
            ("limit", "constexpr limit : const int"),
        ):
            symbol = find_symbol(symbols, name)
            assert symbol is not None
            self.assertEqual(symbol["signature"], signature)

    def test_alias_chains_resolve_the_semantic_target(self):
        """Canonical types avoid same-name classes and intermediate aliases."""
        result = _extract_source("""
            namespace one { namespace impl {
                class Value { public: int correct() const; };
                using Intermediate = Value;
            }
            using Public = impl::Intermediate;
            }
            namespace two { namespace impl {
                class Value { public: int wrong() const; };
            } }
        """)
        names = qualified_names(get_symbols(result))
        self.assertIn("one::Public::correct", names)
        self.assertNotIn("one::Public::wrong", names)

    def test_macro_declaration_belongs_to_expansion_header(self):
        """Definitions in transitive headers must not steal API source ownership."""
        with tempfile.TemporaryDirectory(dir=os.getcwd()) as directory:
            macro_header = os.path.join(directory, "macros.h")
            public_header = os.path.join(directory, "public.h")
            with open(macro_header, "w", encoding="utf-8") as f:
                f.write("#define DECL Value(int);\n#define CE constexpr\n")
            with open(public_header, "w", encoding="utf-8") as f:
                f.write(f'#include "{macro_header}"\nclass Value {{ public: DECL }};\n')
            result = run_extract_api([public_header], [public_header])
        constructor = find_symbol(get_symbols(result), "Value::Value")
        assert constructor is not None
        self.assertEqual(constructor["signature"], "Value : void (int)")


class TestMultiInheritance(unittest.TestCase):
    """Multi-inheritance + private/protected inheritance."""

    @classmethod
    def setUpClass(cls):
        header = get_test_header("multi_inheritance.h")
        cls.result = run_extract_api([header], [header])
        cls.symbols = get_symbols(cls.result)

    def test_alias_extracted(self):
        self.assertIn("test::Widget", qualified_names(self.symbols))

    def test_public_base_members_exposed(self):
        qnames = qualified_names(self.symbols)
        self.assertIn("test::Widget::draw", qnames)
        self.assertIn("test::Widget::serialize", qnames)

    def test_own_members_exposed(self):
        qnames = qualified_names(self.symbols)
        self.assertIn("test::Widget::Widget", qnames)
        self.assertIn("test::Widget::update", qnames)

    def test_private_base_excluded(self):
        self.assertNotIn("log", symbol_names(self.symbols))

    def test_protected_base_excluded(self):
        self.assertNotIn("track", symbol_names(self.symbols))


class TestRefQualifiers(unittest.TestCase):
    """Ref-qualified (& / &&) member overloads are distinct API symbols."""

    @classmethod
    def setUpClass(cls):
        header = get_test_header("ref_qualifiers.h")
        cls.result = run_extract_api([header], [header])
        cls.symbols = get_symbols(cls.result)

    def test_struct_extracted(self):
        self.assertIn("test::Buffer", qualified_names(self.symbols))

    def test_both_data_overloads_present(self):
        sigs = [s["signature"] for s in self.symbols if s["qualified_name"] == "test::Buffer::data"]
        self.assertEqual(len(sigs), 2)
        self.assertTrue(any(sig.rstrip().endswith("&&") for sig in sigs))
        self.assertTrue(any(sig.rstrip().endswith("&") and not sig.rstrip().endswith("&&") for sig in sigs))

    def test_const_lvalue_qualifier(self):
        sym = find_symbol(self.symbols, "test::Buffer::size")
        self.assertIsNotNone(sym)
        self.assertIn("const &", sym["signature"])


class TestMemberFunctionTemplates(unittest.TestCase):
    """Member function templates are extracted as template_function."""

    @classmethod
    def setUpClass(cls):
        header = get_test_header("member_function_templates.h")
        cls.result = run_extract_api([header], [header])
        cls.symbols = get_symbols(cls.result)

    def test_class_extracted(self):
        self.assertIn("test::Registry", qualified_names(self.symbols))

    def test_member_templates_extracted(self):
        add = find_symbol(self.symbols, "test::Registry::add")
        get = find_symbol(self.symbols, "test::Registry::get")
        self.assertIsNotNone(add)
        self.assertIsNotNone(get)
        self.assertEqual(add["kind"], "template_function")
        self.assertEqual(get["kind"], "template_function")

    def test_non_template_member_extracted(self):
        clear = find_symbol(self.symbols, "test::Registry::clear")
        self.assertIsNotNone(clear)
        self.assertEqual(clear["kind"], "method")


class TestTemplateConstructors(unittest.TestCase):
    def test_overloads_have_distinct_signatures(self):
        for namespace, alias in (
            ("", ""),
            (
                "namespace impl {",
                "} template <typename T> using Pointer = impl::Pointer<T>;",
            ),
        ):
            with self.subTest(alias=bool(alias)):
                result = _extract_source(
                    f"""
                    namespace test {{
                    {namespace}
                    template <typename T> class Pointer {{
                      public:
                        template <typename Binding>
                        Pointer(Binding&&, int);
                        template <typename Other>
                        constexpr Pointer(Pointer<Other>&&) noexcept;
                    }};
                    {alias}
                    }}
                    """
                )
                constructors = [
                    symbol
                    for symbol in get_symbols(result)
                    if symbol["qualified_name"] == "test::Pointer::Pointer<T>" and symbol["kind"] == "template_function"
                ]
                self.assertEqual(len(constructors), 2)
                signatures = {symbol["signature"] for symbol in constructors}
                self.assertEqual(len(signatures), 2)
                self.assertTrue(any("void (Binding &&, int)" in signature for signature in signatures))
                self.assertTrue(any("constexpr" in signature and "noexcept" in signature for signature in signatures))

    def test_replacement_reports_both_removal_and_addition(self):
        source = """
        namespace test {
        namespace impl {
        template <typename T> class Pointer {
          public:
            template <typename Binding> Pointer(Binding&&, int);
            template <typename Other>
            Pointer(Pointer<Other>&&) noexcept;
        };
        }
        template <typename T> using Pointer = impl::Pointer<T>;
        }
        """
        original = _extract_source(source)
        changed = _extract_source(
            source.replace(
                "template <typename Binding> Pointer(Binding&&, int);",
                "Pointer(int*, int);",
            )
        )
        with tempfile.TemporaryDirectory(dir=os.getcwd()) as tmpdir:
            lock_file = os.path.join(tmpdir, "lock.json")
            current_file = os.path.join(tmpdir, "current.json")
            for path, result in ((lock_file, original), (current_file, changed)):
                with open(path, "w", encoding="utf-8") as f:
                    json.dump(result, f)
            output = io.StringIO()
            with contextlib.redirect_stdout(output):
                self.assertEqual(diff_api.compare(lock_file, current_file), 1)
        lines = output.getvalue().splitlines()
        self.assertTrue(
            any(line.startswith("-") and "void (Binding &&, int)" in line for line in lines),
            output.getvalue(),
        )
        self.assertTrue(
            any(line.startswith("+") and "void (int *, int)" in line for line in lines),
            output.getvalue(),
        )

    def test_inherited_constructors_are_reported_as_derived_constructors(self):
        source = """
        namespace test {
        class Base {
          public:
            Base(int);
            explicit Base(double);
            template <typename T> Base(T*);
            template <typename T> Base(T*, bool) = delete;
          protected:
            Base(char);
          private:
            Base(long);
        };
        class Derived : public Base {
          public:
            using Base::Base;
        };
        using DerivedAlias = Derived;
        using BaseAlias = Base;
        }
        """
        result = _extract_source(source)
        symbols = get_symbols(result)
        direct = [symbol for symbol in symbols if symbol["qualified_name"] == "test::Derived::Derived"]
        aliased = [symbol for symbol in symbols if symbol["qualified_name"] == "test::DerivedAlias::DerivedAlias"]
        base_aliased = [symbol for symbol in symbols if symbol["qualified_name"] == "test::BaseAlias::BaseAlias"]

        self.assertEqual(len(direct), 4)
        self.assertEqual(len(aliased), 4)
        self.assertTrue(any(symbol["kind"] == "protected_constructor" for symbol in base_aliased))
        self.assertTrue(any("void (int)" in symbol["signature"] for symbol in direct))
        self.assertTrue(
            any("explicit" in symbol["signature"] and "void (double)" in symbol["signature"] for symbol in direct)
        )
        self.assertTrue(any("void (T *)" in symbol["signature"] for symbol in direct))
        self.assertFalse(any("long" in symbol["signature"] for symbol in direct))
        self.assertFalse(any("bool" in symbol["signature"] for symbol in direct))
        self.assertTrue(any(symbol["kind"] == "protected_constructor" for symbol in direct))
        self.assertTrue(all(symbol["name"] == "DerivedAlias" for symbol in aliased))
        self.assertTrue(any(symbol["kind"] == "protected_constructor" for symbol in aliased))
        self.assertFalse(any("::Base" in symbol["qualified_name"] for symbol in aliased))

    def test_explicit_and_explicit_condition_are_in_signatures(self):
        result = _extract_source(
            """
            namespace test {
            class Explicit {
              public:
                explicit Explicit(int);
                explicit(false) Explicit(double);
                template <typename T> explicit Explicit(T*);
                Explicit(char);
            };
            }
            """
        )
        constructors = [
            symbol for symbol in get_symbols(result) if symbol["qualified_name"] == "test::Explicit::Explicit"
        ]
        signatures = {symbol["signature"] for symbol in constructors}
        self.assertEqual(len(signatures), 4)
        self.assertTrue(any(signature.startswith("explicit Explicit : void (int)") for signature in signatures))
        self.assertTrue(
            any(signature.startswith("explicit(false) Explicit : void (double)") for signature in signatures)
        )
        self.assertTrue(any(signature.startswith("explicit Explicit : void (T *)") for signature in signatures))
        self.assertTrue(any(signature.startswith("Explicit : void (char)") for signature in signatures))

    def test_explicit_recovery_preserves_quoted_tokens(self):
        """Literal parentheses and attribute messages are not declaration syntax."""
        result = _extract_source("""
            class Value {
            public:
                explicit(sizeof(")") > 1) Value(int);
                explicit(sizeof("a - b") > 1) Value(double);
                explicit(sizeof(R"tag("))tag") > 1) Value(long);
                [[deprecated("explicit constexpr")]] Value(char);
            };
        """)
        signatures = {
            symbol["signature"] for symbol in get_symbols(result) if symbol["qualified_name"] == "Value::Value"
        }
        self.assertEqual(
            signatures,
            {
                'explicit(sizeof(")")>1) Value : void (int)',
                'explicit(sizeof("a - b")>1) Value : void (double)',
                'explicit(sizeof(R"tag("))tag")>1) Value : void (long)',
                "Value : void (char) [[deprecated]]",
            },
        )

    def test_macro_linkage_and_commented_linkage(self):
        """Linkage is recovered from expanded declarations, not source token positions."""
        result = _extract_source("""
            #define C_LINK extern "C"
            C_LINK void macro_linked();
            extern /* one */ /* two */ "C" void commented_linked();
        """)
        signatures = {symbol["signature"] for symbol in get_symbols(result)}
        self.assertEqual(
            signatures,
            {
                'extern "C" macro_linked : void ()',
                'extern "C" commented_linked : void ()',
            },
        )

    def test_deleted_constructor_templates_are_excluded(self):
        result = _extract_source(
            """
            namespace test {
            class Deleted {
              public:
                template <typename T> Deleted(T*) = delete;
                template <typename T> Deleted(T&, int);
            };
            using DeletedAlias = Deleted;
            }
            """
        )
        symbols = get_symbols(result)
        self.assertFalse(
            any(
                symbol["qualified_name"] in ("test::Deleted::Deleted", "test::DeletedAlias::DeletedAlias")
                and "T *" in symbol["signature"]
                for symbol in symbols
            )
        )
        self.assertTrue(
            any(
                symbol["qualified_name"] == "test::Deleted::Deleted" and "T &, int" in symbol["signature"]
                for symbol in symbols
            )
        )


class TestGlobals(unittest.TestCase):
    """Namespace-scope globals (variables and functions)."""

    @classmethod
    def setUpClass(cls):
        header = get_test_header("globals.h")
        cls.result = run_extract_api([header], [header])
        cls.symbols = get_symbols(cls.result)

    def test_constexpr_global(self):
        sym = find_symbol(self.symbols, "test::kMaxItems")
        self.assertIsNotNone(sym)
        self.assertIn("constexpr", sym["signature"])

    def test_extern_global(self):
        sym = find_symbol(self.symbols, "test::g_external")
        self.assertIsNotNone(sym)
        self.assertIn("extern", sym["signature"])

    def test_plain_global(self):
        self.assertIsNotNone(find_symbol(self.symbols, "test::g_counter"))

    def test_free_functions(self):
        qnames = qualified_names(self.symbols)
        self.assertIn("test::GetVersion", qnames)
        self.assertIn("test::SetVerbose", qnames)


class TestProtectedMethods(unittest.TestCase):
    """Protected members are part of the API, tagged with a protected_ kind."""

    @classmethod
    def setUpClass(cls):
        header = get_test_header("protected_methods.h")
        cls.result = run_extract_api([header], [header])
        cls.symbols = get_symbols(cls.result)

    def test_public_members(self):
        pub = find_symbol(self.symbols, "test::Base::publicMethod")
        self.assertIsNotNone(pub)
        self.assertEqual(pub["kind"], "method")

    def test_protected_members_tagged(self):
        on_event = find_symbol(self.symbols, "test::Base::onEvent")
        compute = find_symbol(self.symbols, "test::Base::computeInternal")
        self.assertIsNotNone(on_event)
        self.assertIsNotNone(compute)
        self.assertEqual(on_event["kind"], "protected_method")
        self.assertEqual(compute["kind"], "protected_method")

    def test_private_members_excluded(self):
        names = symbol_names(self.symbols)
        self.assertNotIn("secret", names)
        self.assertNotIn("state_", names)

    def test_final_classes_exclude_protected_declarations(self):
        for template in ("", "template <typename T>"):
            for final in ("", "final"):
                with self.subTest(template=bool(template), final=bool(final)):
                    alias = "template <typename T> using Alias = Sealed<T>;" if template else "using Alias = Sealed;"
                    symbols = get_symbols(
                        _extract_source(
                            f"""
                            namespace test {{
                            {template} class Sealed {final} {{
                              public:
                                void publicMethod();
                                class Nested {{
                                  protected:
                                    void nestedProtected();
                                }};
                              protected:
                                Sealed(int);
                                template <typename U> Sealed(U*);
                                ~Sealed();
                                void protectedMethod();
                                template <typename U> void protectedTemplate(U);
                                int protectedField;
                                static int protectedStatic;
                                enum ProtectedEnum {{ Value }};
                                class ProtectedNested {{}};
                            }};
                            {alias}
                            }}
                            """
                        )
                    )
                    for owner in ("Sealed", "Alias"):
                        members = [
                            symbol
                            for symbol in symbols
                            if symbol["qualified_name"].startswith(f"test::{owner}::")
                            and "::Nested::" not in symbol["qualified_name"]
                        ]
                        self.assertTrue(any(symbol["name"] == "publicMethod" for symbol in members))
                        protected = [symbol for symbol in members if symbol["kind"].startswith("protected_")]
                        self.assertEqual(bool(protected), not bool(final))
                    self.assertIsNotNone(find_symbol(symbols, "test::Sealed::Nested::nestedProtected"))

    def test_final_classes_exclude_protected_inherited_members(self):
        for final in ("", "final"):
            with self.subTest(final=bool(final)):
                symbols = get_symbols(
                    _extract_source(
                        f"""
                        namespace test {{
                        namespace impl {{
                        class Base {{
                          public:
                            Base(int);
                            void publicInherited();
                          protected:
                            Base(char);
                            template <typename T> Base(T*);
                            void protectedInherited();
                            int protectedField;
                        }};
                        class Hidden {{
                          public:
                            void hiddenInherited();
                        }};
                        }}
                        class Derived {final} : public impl::Base, protected impl::Hidden {{
                          public:
                            using Base::Base;
                        }};
                        using Alias = Derived;
                        }}
                        """
                    )
                )
                for owner in ("Derived", "Alias"):
                    constructors = [
                        symbol for symbol in symbols if symbol["qualified_name"] == f"test::{owner}::{owner}"
                    ]
                    self.assertTrue(any("void (int)" in symbol["signature"] for symbol in constructors))
                    protected = [symbol for symbol in constructors if symbol["kind"].startswith("protected_")]
                    self.assertEqual(bool(protected), not bool(final))
                self.assertIsNotNone(find_symbol(symbols, "test::Alias::publicInherited"))
                for name in ("protectedInherited", "protectedField"):
                    self.assertEqual(find_symbol(symbols, f"test::Alias::{name}") is not None, not bool(final))
                self.assertIsNone(find_symbol(symbols, "test::Alias::hiddenInherited"))


class TestConstexprMembers(unittest.TestCase):
    """constexpr functions and (static) constexpr members are captured."""

    @classmethod
    def setUpClass(cls):
        header = get_test_header("constexpr_members.h")
        cls.result = run_extract_api([header], [header])
        cls.symbols = get_symbols(cls.result)

    def test_constexpr_methods(self):
        x = find_symbol(self.symbols, "test::Vector2::x")
        self.assertIsNotNone(x)
        self.assertIn("constexpr", x["signature"])

    def test_constexpr_constructor(self):
        ctor = find_symbol(self.symbols, "test::Vector2::Vector2")
        self.assertIsNotNone(ctor)
        self.assertIn("constexpr", ctor["signature"])

    def test_static_constexpr_member(self):
        k = find_symbol(self.symbols, "test::Vector2::kUnit")
        self.assertIsNotNone(k)
        self.assertIn("constexpr", k["signature"])
        self.assertIn("static", k["signature"])

    def test_constexpr_free_function(self):
        dot = find_symbol(self.symbols, "test::Dot")
        self.assertIsNotNone(dot)
        self.assertIn("constexpr", dot["signature"])


class TestForwardDeclared(unittest.TestCase):
    """Forward-declared / incomplete types (pimpl) are tracked."""

    @classmethod
    def setUpClass(cls):
        header = get_test_header("forward_declared.h")
        cls.result = run_extract_api([header], [header])
        cls.symbols = get_symbols(cls.result)

    def test_forward_class_tracked(self):
        impl = find_symbol(self.symbols, "test::WidgetImpl")
        self.assertIsNotNone(impl)
        self.assertEqual(impl["kind"], "forward_class")

    def test_incomplete_struct_tracked(self):
        handle = find_symbol(self.symbols, "test::IncompleteHandle")
        self.assertIsNotNone(handle)
        self.assertEqual(handle["kind"], "forward_class")

    def test_complete_class_extracted(self):
        w = find_symbol(self.symbols, "test::Widget")
        self.assertIsNotNone(w)
        self.assertEqual(w["kind"], "class")
        self.assertIn("test::Widget::render", qualified_names(self.symbols))

    def test_private_pimpl_pointer_excluded(self):
        self.assertNotIn("impl_", symbol_names(self.symbols))


class TestExternC(unittest.TestCase):
    """extern \"C\" symbols carry the linkage in their signature."""

    @classmethod
    def setUpClass(cls):
        header = get_test_header("extern_c.h")
        cls.result = run_extract_api([header], [header])
        cls.symbols = get_symbols(cls.result)

    def test_extern_c_block_functions(self):
        for qn in ("test::c_init", "test::c_process"):
            sym = find_symbol(self.symbols, qn)
            self.assertIsNotNone(sym, qn)
            self.assertIn('extern "C"', sym["signature"])

    def test_standalone_extern_c_function(self):
        sym = find_symbol(self.symbols, "test::c_shutdown")
        self.assertIsNotNone(sym)
        self.assertIn('extern "C"', sym["signature"])


class TestExternExplicit(unittest.TestCase):
    """Explicit extern template instantiations and extern globals."""

    @classmethod
    def setUpClass(cls):
        header = get_test_header("extern_explicit.h")
        cls.result = run_extract_api([header], [header])
        cls.symbols = get_symbols(cls.result)

    def test_extern_template_instantiations(self):
        i = find_symbol(self.symbols, "test::Array<int>")
        d = find_symbol(self.symbols, "test::Array<double>")
        self.assertIsNotNone(i)
        self.assertIsNotNone(d)
        self.assertEqual(i["kind"], "extern_template")
        self.assertEqual(d["kind"], "extern_template")

    def test_template_class_present(self):
        arr = find_symbol(self.symbols, "test::Array")
        self.assertIsNotNone(arr)
        self.assertEqual(arr["kind"], "template_class")
        self.assertEqual(sum(symbol["qualified_name"] == "test::Array" for symbol in self.symbols), 1)

    def test_extern_globals(self):
        for qn in ("test::g_globalConfig", "test::g_appName"):
            sym = find_symbol(self.symbols, qn)
            self.assertIsNotNone(sym, qn)
            self.assertIn("extern", sym["signature"])


class TestCppAttributes(unittest.TestCase):
    """C++ standard attributes ([[nodiscard]], [[deprecated]]) are captured."""

    @classmethod
    def setUpClass(cls):
        header = get_test_header("cpp_attributes.h")
        cls.result = run_extract_api([header], [header])
        cls.symbols = get_symbols(cls.result)

    def test_nodiscard_function(self):
        sym = find_symbol(self.symbols, "test::Compute")
        self.assertIsNotNone(sym)
        self.assertIn("[[nodiscard]]", sym["signature"])

    def test_deprecated_function(self):
        sym = find_symbol(self.symbols, "test::OldCompute")
        self.assertIsNotNone(sym)
        self.assertIn("[[deprecated]]", sym["signature"])

    def test_combined_attributes(self):
        sym = find_symbol(self.symbols, "test::LegacyCompute")
        self.assertIsNotNone(sym)
        self.assertIn("[[nodiscard]]", sym["signature"])
        self.assertIn("[[deprecated]]", sym["signature"])

    def test_attributed_methods(self):
        valid = find_symbol(self.symbols, "test::Handle::valid")
        reset = find_symbol(self.symbols, "test::Handle::reset")
        self.assertIsNotNone(valid)
        self.assertIsNotNone(reset)
        self.assertIn("[[nodiscard]]", valid["signature"])
        self.assertIn("[[deprecated]]", reset["signature"])


class TestSfinae(unittest.TestCase):
    """SFINAE constraints in the signature are captured."""

    @classmethod
    def setUpClass(cls):
        header = get_test_header("sfinae.h")
        cls.result = run_extract_api([header], [header])
        cls.symbols = get_symbols(cls.result)

    def test_return_type_sfinae(self):
        sym = find_symbol(self.symbols, "test::DoubleValue")
        self.assertIsNotNone(sym)
        self.assertEqual(sym["kind"], "template_function")
        self.assertIn("enable_if", sym["signature"])
        self.assertIn("is_integral", sym["signature"])

    def test_trailing_return_sfinae(self):
        sym = find_symbol(self.symbols, "test::Negate")
        self.assertIsNotNone(sym)
        self.assertEqual(sym["kind"], "template_function")
        self.assertIn("enable_if", sym["signature"])
        self.assertIn("is_signed", sym["signature"])


def _public_surface(result: dict) -> dict:
    """Return a comparable {qualified_name: signature} map of the public API.

    This is what the API-surface checker actually guards against: the set of
    public symbols and their signatures. Two headers with the same public API
    must produce the same map regardless of their private implementation.
    """
    surface = {}
    for s in get_symbols(result):
        surface[s["qualified_name"]] = s.get("signature", "")
    return surface


def _extract_source(source: str) -> dict:
    """Write `source` to a temporary header and run the extraction pipeline."""
    with tempfile.NamedTemporaryFile(mode="w", suffix=".h", delete=False, prefix="neg_case_", dir=os.getcwd()) as f:
        f.write(source)
        header = f.name
    try:
        return run_extract_api([header], [header])
    finally:
        os.unlink(header)


# Two headers with an identical public API but completely different private
# implementations. Used to prove private changes do not affect the API surface.
_STABLE_API_V1 = """
#pragma once
#include <string>
namespace test {
class Widget {
  public:
    Widget();
    int compute(int input);
    const std::string& label() const;
  private:
    int cache_;
    std::string label_;
    void refresh();
};
}  // namespace test
"""

_STABLE_API_V2 = """
#pragma once
#include <cstdint>
#include <map>
#include <string>
namespace test {
class Widget {
  public:
    Widget();
    int compute(int input);
    const std::string& label() const;
  private:
    std::map<std::string, std::int64_t> counters_;
    std::uint64_t revision_;
    bool dirty_;
    void refresh();
    void invalidate();
};
}  // namespace test
"""

# Same class, but with a genuinely CHANGED public API (renamed method).
_CHANGED_PUBLIC_API = """
#pragma once
#include <string>
namespace test {
class Widget {
  public:
    Widget();
    int calculate(int input);   // renamed from compute -> public API change
    const std::string& label() const;
  private:
    int cache_;
};
}  // namespace test
"""


class TestPrivateChangeStability(unittest.TestCase):
    """Negative/stability test: private changes must NOT change the API surface."""

    @classmethod
    def setUpClass(cls):
        cls.v1 = _public_surface(_extract_source(_STABLE_API_V1))
        cls.v2 = _public_surface(_extract_source(_STABLE_API_V2))
        cls.changed = _public_surface(_extract_source(_CHANGED_PUBLIC_API))

    def test_private_change_keeps_surface_identical(self):
        """Different private members, identical public API => identical surface."""
        self.assertEqual(
            self.v1,
            self.v2,
            "Private-only changes must not alter the extracted public API surface",
        )

    def test_public_change_is_detected(self):
        """Renaming a public method MUST change the surface (checker has teeth)."""
        self.assertNotEqual(
            self.v1,
            self.changed,
            "A public API change must be reflected in the extracted surface",
        )

    def test_no_private_members_leak(self):
        """None of the differing private members appear in either surface."""
        leaked = {"cache_", "label_", "counters_", "revision_", "dirty_"}
        for surface in (self.v1, self.v2):
            for qn in surface:
                name = qn.rsplit("::", 1)[-1]
                self.assertNotIn(name, leaked)


class TestNegativeExtraction(unittest.TestCase):
    """Negative cases: things that must NOT appear in the public API surface."""

    def test_all_private_class_exposes_no_members(self):
        """A class with only private members exposes no member symbols."""
        result = _extract_source(
            """
            #pragma once
            namespace test {
            class OnlyPrivate {
              private:
                int secret_;
                void mutate();
                int compute() const;
            };
            }  // namespace test
            """
        )
        names = symbol_names(get_symbols(result))
        for member in ("secret_", "mutate", "compute"):
            self.assertNotIn(member, names)

    def test_internal_namespace_is_excluded(self):
        """Public members inside detail:: are not part of the API surface."""
        result = _extract_source(
            """
            #pragma once
            namespace test {
            namespace detail {
            class Hidden {
              public:
                void internalMethod();
            };
            void hiddenFreeFunction();
            }  // namespace detail
            }  // namespace test
            """
        )
        qnames = qualified_names(get_symbols(result))
        for qn in qnames:
            self.assertNotIn("detail", qn)
        names = symbol_names(get_symbols(result))
        self.assertNotIn("internalMethod", names)
        self.assertNotIn("hiddenFreeFunction", names)

    def test_missing_symbol_is_not_found(self):
        """Querying for a symbol that does not exist returns None."""
        result = _extract_source(
            """
            #pragma once
            namespace test {
            class Present {
              public:
                void method();
            };
            }  // namespace test
            """
        )
        symbols = get_symbols(result)
        self.assertIsNotNone(find_symbol(symbols, "test::Present"))
        self.assertIsNone(find_symbol(symbols, "test::DoesNotExist"))


class TestFriendOperators(unittest.TestCase):
    """Friend functions and non-member operators of public types are API symbols."""

    @classmethod
    def setUpClass(cls):
        header = get_test_header("friend_operators.h")
        cls.symbols = get_symbols(run_extract_api([header], [header]))

    def _find(self, qualified_name: str, signature_part: str = "") -> dict:
        for s in self.symbols:
            if s["qualified_name"] == qualified_name and signature_part in s["signature"]:
                return s
        self.fail(f"{qualified_name} ({signature_part}) not found")

    def test_hidden_friend_is_namespace_qualified(self):
        """A hidden friend is reported in the enclosing namespace, not as a class member."""
        sym = self._find("test::operator==", "const Value &")
        self.assertEqual(sym["kind"], "friend")
        self.assertEqual(sym["signature"], "operator== : bool (const Value &, const Value &) noexcept")
        self.assertNotIn("test::Value::operator==", qualified_names(self.symbols))

    def test_friend_attributes_are_part_of_signature(self):
        self.assertTrue(self._find("test::operator<")["signature"].endswith("[[nodiscard]]"))

    def test_friend_in_private_section_is_extracted(self):
        self.assertEqual(self._find("test::swap")["kind"], "friend")

    def test_friend_template(self):
        self.assertEqual(self._find("test::Convert")["kind"], "template_friend")

    def test_access_granting_friend_is_not_a_symbol(self):
        self.assertNotIn("test::MakeValue", qualified_names(self.symbols))

    def test_friend_class_is_not_a_symbol(self):
        self.assertNotIn("friend class Printer", [s["signature"] for s in self.symbols])
        self.assertEqual(self._find("test::Printer")["kind"], "forward_class")

    def test_friend_of_nested_class_uses_namespace_scope(self):
        self.assertEqual(self._find("test::operator==", "const Inner &")["kind"], "friend")

    def test_friend_in_internal_namespace_is_excluded(self):
        self.assertFalse([s for s in self.symbols if "Hidden" in s["signature"]])

    def test_non_member_operator_is_extracted(self):
        self.assertEqual(self._find("test::operator!=")["kind"], "function")

    def test_redeclared_friend_is_reported_once(self):
        result = _extract_source(
            """
            #pragma once
            namespace test {
            class Value {
              public:
                /// \\api
                friend bool operator==(const Value&, const Value&);
            };
            bool operator==(const Value&, const Value&);
            }  // namespace test
            """
        )
        matches = [s for s in get_symbols(result) if s["qualified_name"] == "test::operator=="]
        self.assertEqual(len(matches), 1)
        # The documentation of any declaration counts.
        self.assertEqual([s["qualified_name"] for s in result["symbols"]], ["test::operator=="])

    def test_operators_of_aliased_type_are_followed(self):
        """Operators of an internal class re-exported via `using` stay part of the API."""
        result = _extract_source(
            """
            #pragma once
            namespace test {
            namespace impl {
            template <typename T>
            class Ptr {
              public:
                friend bool operator<(const Ptr& lhs, const Ptr& rhs) noexcept { return false; }
                friend bool operator==(const Ptr&, const Ptr&) noexcept = delete;
                friend Ptr MakePtr(int);
              private:
                friend void Hidden(Ptr&);
            };
            template <typename T>
            bool operator==(const Ptr<T>&, const Ptr<T>&) noexcept;
            template <typename T>
            bool operator!=(const Ptr<T>&, const Ptr<T>&) noexcept;
            struct Unrelated {};
            bool operator!=(Unrelated, Unrelated) noexcept;
            }  // namespace impl
            template <typename T>
            using Ptr = impl::Ptr<T>;
            }  // namespace test
            """
        )
        by_name = {(s["qualified_name"], s["kind"]): s for s in get_symbols(result)}
        self.assertIn(("test::operator<", "friend"), by_name)
        self.assertIn(("test::operator==", "template_free_operator"), by_name)
        self.assertIn(("test::operator!=", "template_free_operator"), by_name)
        self.assertEqual(len([k for k in by_name if k[0] == "test::operator!="]), 1)
        self.assertTrue(all("impl" not in k[0] for k in by_name))
        self.assertNotIn("test::MakePtr", {k[0] for k in by_name})


if __name__ == "__main__":
    unittest.main()
