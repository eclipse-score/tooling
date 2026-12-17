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
load("@pip_rules_score//:requirements.bzl", "requirement")
load(":pytest_test.bzl", "pytest_test")

# TL0 tool unit tests of //bazel/rules/rules_score:* (see docs/development/test_strategy.rst).

exports_files(["pytest_main.py"])

pytest_test(
    name = "safety_analysis_assembler_test",
    src = "safety_analysis_assembler_test.py",
    deps = ["//bazel/rules/rules_score:safety_analysis_assembler"],
)

pytest_test(
    name = "unit_tests_page_test",
    src = "unit_tests_page_test.py",
    deps = [
        "//bazel/rules/rules_score:unit_tests_page",
        "//bazel/rules/rules_score/src/test_case_coverage:compute_lock",
        "//bazel/rules/rules_score/src/test_case_coverage:read_gtest_lobster",
    ],
)

pytest_test(
    name = "aou_forwarding_to_lobster_test",
    src = "aou_forwarding_to_lobster_test.py",
    deps = [
        "//bazel/rules/rules_score:aou_forwarding_to_lobster",
        "@lobster//lobster/common",
    ],
)

pytest_test(
    name = "asil_coverage_check_test",
    src = "asil_coverage_check_test.py",
    data = ["//bazel/rules/rules_score/trlc/config:score_requirements_model"],
    env = {"SCORE_REQUIREMENTS_MODEL": "$(rlocationpaths //bazel/rules/rules_score/trlc/config:score_requirements_model)"},
    deps = [
        "//bazel/rules/rules_score:trlc_check_runner",
        "@rules_python//python/runfiles",
    ],
)

pytest_test(
    name = "safety_analysis_check_test",
    src = "safety_analysis_check_test.py",
    data = ["//bazel/rules/rules_score/trlc/config:score_requirements_model"],
    env = {"SCORE_REQUIREMENTS_MODEL": "$(rlocationpaths //bazel/rules/rules_score/trlc/config:score_requirements_model)"},
    deps = [
        "//bazel/rules/rules_score:trlc_check_runner",
        "@rules_python//python/runfiles",
    ],
)

pytest_test(
    name = "diagram_render_test",
    src = "diagram_render_test.py",
    data = [
        "//plantuml:fta_metamodel",
        "//third_party/plantuml",
    ],
    env = {
        "FTA_METAMODEL_RLOCATION": "$(rlocationpath //plantuml:fta_metamodel)",
        "PLANTUML_RLOCATIONS": "$(rlocationpaths //third_party/plantuml)",
    },
    deps = [
        "//bazel/rules/rules_score:diagram_render",
        "@rules_python//python/runfiles",
    ],
)

# Gates every PlantUML upgrade: the diagram links rely on these parts of its SVG.
pytest_test(
    name = "plantuml_svg_contract_test",
    src = "plantuml_svg_contract_test.py",
    data = [
        "//plantuml:fta_metamodel",
        "//third_party/docs_runtime:dot",
        "//third_party/plantuml",
        "//third_party/plantuml:fontconfig_fallback",
    ],
    env = {
        "FTA_METAMODEL_RLOCATION": "$(rlocationpath //plantuml:fta_metamodel)",
        "GRAPHVIZ_DOT_RLOCATION": "$(rlocationpath //third_party/docs_runtime:dot)",
        "PLANTUML_RLOCATIONS": "$(rlocationpaths //third_party/plantuml)",
    },
    deps = [
        "//bazel/rules/rules_score:sphinx_conf_helpers",
        "@rules_python//python/runfiles",
    ],
)

_PARITY_DIAGRAMS = [
    "//plantuml/parser/integration_test/class_diagram:class_diagram_files",
    "//plantuml/parser/integration_test/component_diagram:component_diagram_files",
    "//plantuml/parser/integration_test/cross_diagram:cross_diagram_files",
    "//plantuml/parser/integration_test/deployment_diagram:deployment_diagram_files",
    "//plantuml/parser/integration_test/sequence_diagram:sequence_diagram_files",
    "//validation/core/integration_test/dependable_element_zoom/arch_ref:diagrams",
]

# Links put into a drawn SVG land where those put into the source do.
pytest_test(
    name = "svg_link_parity_test",
    size = "medium",
    src = "svg_link_parity_test.py",
    data = _PARITY_DIAGRAMS + [
        "//third_party/docs_runtime:dot",
        "//third_party/plantuml",
        "//third_party/plantuml:fontconfig_fallback",
    ],
    env = {
        "GRAPHVIZ_DOT_RLOCATION": "$(rlocationpath //third_party/docs_runtime:dot)",
        "PARITY_DIAGRAMS": " ".join(["$(rlocationpaths %s)" % label for label in _PARITY_DIAGRAMS]),
        "PLANTUML_RLOCATIONS": "$(rlocationpaths //third_party/plantuml)",
    },
    deps = [
        "//bazel/rules/rules_score:diagram_render",
        "//plantuml/sphinx/clickable_plantuml",
        "@rules_python//python/runfiles",
        requirement("docutils"),
        requirement("sphinx"),
    ],
)

pytest_test(
    name = "sphinx_conf_helpers_test",
    src = "sphinx_conf_helpers_test.py",
    deps = ["//bazel/rules/rules_score:sphinx_conf_helpers"],
)

# Reads the module roots Bazel ignores from the source tree.
pytest_test(
    name = "module_pins_test",
    src = "module_pins_test.py",
    # "local" reaches the compile actions too, where it clashes with the other tests' on pytest_main.
    precompile = "disabled",
    tags = [
        "external",  # never cached: the module roots are not inputs
        "local",  # the source tree is out of reach of a sandbox or a remote worker
    ],
)

pytest_test(
    name = "arch_to_reqs_from_lobster_test",
    src = "arch_to_reqs_from_lobster_test.py",
    deps = [
        "//bazel/rules/rules_score:arch_to_reqs_from_lobster",
        "@lobster//lobster/common",
    ],
)

pytest_test(
    name = "merge_lobster_items_test",
    src = "merge_lobster_items_test.py",
    deps = [
        "//bazel/rules/rules_score:merge_lobster_items",
        "@lobster//lobster/common",
    ],
)

pytest_test(
    name = "lobster_relocate_test",
    src = "lobster_relocate_test.py",
    deps = [
        "//bazel/rules/rules_score:lobster_relocate",
        "@lobster//lobster/common",
        "@trlc//trlc",
    ],
)

pytest_test(
    name = "sphinx_html_merge_test",
    src = "sphinx_html_merge_test.py",
    deps = ["//bazel/rules/rules_score:sphinx_html_merge_lib"],
)

pytest_test(
    name = "bazel_sphinx_needs_test",
    src = "bazel_sphinx_needs_test.py",
    deps = ["//bazel/rules/rules_score:bazel_sphinx_needs"],
)

pytest_test(
    name = "sphinx_module_ext_test",
    src = "sphinx_module_ext_test.py",
    deps = ["//bazel/rules/rules_score:sphinx_module_ext"],
)

pytest_test(
    name = "validator_findings_test",
    src = "validator_findings_test.py",
    data = [
        "//validation/core:validator_finding_sources",
        "//validation/core:validator_finding_specifications",
    ],
    env = {
        "VALIDATOR_SOURCES": "$(rlocationpaths //validation/core:validator_finding_sources)",
        "VALIDATOR_SPECS": "$(rlocationpaths //validation/core:validator_finding_specifications)",
    },
    deps = [
        "//bazel/rules/rules_score:generate_validator_findings",
        "@rules_python//python/runfiles",
    ],
)

# Need the root-module-only API/site targets (see _ROOT_ONLY_TAGS in
# //bazel/rules/rules_score:BUILD); run through :root_only_tests.
pytest_test(
    name = "generated_api_test",
    src = "generated_api_test.py",
    data = [
        "//bazel/rules/rules_score:rules_score_api_test_data",
        "//bazel/rules/rules_score:sphinx_toolchain_api_test_data",
    ],
    env = {
        "RULES_SCORE_API": "$(rlocationpath //bazel/rules/rules_score:rules_score_api_test_data)",
        "SPHINX_TOOLCHAIN_API": "$(rlocationpath //bazel/rules/rules_score:sphinx_toolchain_api_test_data)",
    },
    tags = ["manual"],
    deps = ["@rules_python//python/runfiles"],
)

pytest_test(
    name = "docs_site_test",
    src = "docs_site_test.py",
    data = ["//bazel/rules/rules_score:rules_score_doc"],
    env = {"RULES_SCORE_SITE": "$(rlocationpath //bazel/rules/rules_score:rules_score_doc)"},
    tags = ["manual"],
    deps = ["@rules_python//python/runfiles"],
)

pytest_test(
    name = "sphinx_server_test",
    src = "sphinx_server_test.py",
    data = [
        "//bazel/rules/rules_score:rules_score_doc",
        "//bazel/rules/rules_score:src/sphinx_server.py",
    ],
    env = {
        "RULES_SCORE_SITE": "$(rlocationpath //bazel/rules/rules_score:rules_score_doc)",
        "SPHINX_SERVER": "$(rlocationpath //bazel/rules/rules_score:src/sphinx_server.py)",
    },
    tags = ["manual"],
    deps = ["@rules_python//python/runfiles"],
)

pytest_test(
    name = "score_theme_test",
    src = "score_theme_test.py",
    deps = [
        "//bazel/rules/rules_score:score_theme",
        requirement("sphinx_needs"),
        requirement("sphinx_rtd_theme"),
        requirement("sphinxcontrib-plantuml"),
    ],
)

pytest_test(
    name = "score_lobster_css_test",
    src = "score_lobster_css_test.py",
    deps = [
        "//bazel/rules/rules_score:score_theme",
        "@lobster//lobster/common",
    ],
)

pytest_test(
    name = "conf_template_test",
    src = "conf_template_test.py",
    data = ["//bazel/rules/rules_score:templates/conf.template.py"],
    env = {"CONF_TEMPLATE": "$(rlocationpath //bazel/rules/rules_score:templates/conf.template.py)"},
    deps = [
        requirement("sphinx"),
        "@rules_python//python/runfiles",
    ],
)

pytest_test(
    name = "lobster_sphinx_needs_test",
    src = "lobster_sphinx_needs_test.py",
    deps = [
        "//bazel/rules/rules_score:lobster_sphinx_needs",
        "@lobster//lobster/common",
    ],
)

pytest_test(
    name = "rst_to_trlc_test",
    src = "rst_to_trlc_test.py",
    deps = ["//bazel/rules/rules_score:rst_to_trlc_lib"],
)

# The requirement pages depend on the pinned trlc rendering Markdown images.
pytest_test(
    name = "trlc_rst_rendering_contract_test",
    src = "trlc_rst_rendering_contract_test.py",
    data = [
        "fixtures/image_requirements/image_requirements.trlc",
        "fixtures/image_requirements/schema.rsl",
    ],
    env = {
        "IMAGE_REQUIREMENTS_RSL": "$(rlocationpath fixtures/image_requirements/schema.rsl)",
        "IMAGE_REQUIREMENTS_TRLC": "$(rlocationpath fixtures/image_requirements/image_requirements.trlc)",
    },
    deps = [
        "@rules_python//python/runfiles",
        "@trlc//tools/trlc_rst:trlc_rst_lib",
    ],
)

# Stands in for `bazel test --test_filter=test_selected`.
pytest_test(
    name = "pytest_filter_test",
    src = "fixtures/pytest_filter/filter_fixture.py",
    env = {"TESTBRIDGE_TEST_ONLY": "test_selected"},
)

test_suite(name = "tests")

test_suite(
    name = "root_only_tests",
    tests = [
        ":docs_site_test",
        ":generated_api_test",
        ":sphinx_server_test",
        "//bazel/rules/rules_score:rules_score_api_build_test",
        "//bazel/rules/rules_score:sphinx_toolchain_api_build_test",
    ],
)
