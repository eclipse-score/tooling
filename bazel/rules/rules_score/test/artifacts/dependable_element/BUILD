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

load("@bazel_skylib//rules:build_test.bzl", "build_test")
load("@rules_shell//shell:sh_test.bzl", "sh_test")
load(
    "@score_tooling//bazel/rules/rules_score:rules_score.bzl",
    "architectural_design",
    "component",
    "dependability_analysis",
    "dependable_element",
    "failure_modes",
    "fault_trees",
    "safety_analysis",
    "unit",
    "unit_design",
)
load("//:lobster_ci_report_test.bzl", "lobster_ci_report_test")
load("//lib:artifacts.bzl", "golden_test", "output_file")

# TL3: diagram_links.json and dependency links of real dependable_element
# builds. Elements only produce the artifacts; they stay development since
# the release gate is out of scope here.

# ============================================================================
# Clickable diagram links (element_links of diagram_links.json)
# ============================================================================

# Live example backing the "End-to-End Clickable Diagram Example" documented
# in //plantuml/sphinx/clickable_plantuml/README.md: overview.puml references
# `Proxy`, which proxy_detail.puml defines, so clickable_plantuml should
# inject a real link between the two rendered diagrams. Regression-checked by
# :clickable_example_link_json_test below.
architectural_design(
    name = "arch_design_clickable_example_overview",
    static = ["clickable/overview.puml"],
)

architectural_design(
    name = "arch_design_clickable_example_proxy_detail",
    static = ["clickable/proxy_detail.puml"],
)

dependable_element(
    name = "clickable_example_lib",
    architectural_design = [
        ":arch_design_clickable_example_overview",
        ":arch_design_clickable_example_proxy_detail",
    ],
    components = [],
    dependability_analysis = ["//lib/tl3:dependability_analysis_target"],
    integrity_level = "B",
    # This fixture intentionally reuses the same top-level id ("Proxy") as
    # both a reference (overview.puml) and a definition (proxy_detail.puml)
    # to exercise clickable_plantuml's cross-diagram id resolution - exactly
    # the scenario documented in the clickable_plantuml README. The
    # dependable-element process-compliance validator doesn't understand
    # define-vs-reference semantics and flags this as a duplicate id / missing
    # SEooC package, so validation findings are downgraded to warnings here;
    # this fixture is purely illustrative and isn't a real SEooC.
    maturity = "development",
    requirements = ["//lib/tl3:feat_req"],
    tags = ["manual"],
    tests = [],
    deps = [],
)

output_file(
    name = "clickable_example_links",
    src = ":clickable_example_lib_index",
    suffix = "diagram_links.json",
)

sh_test(
    name = "clickable_example_link_json_test",
    srcs = ["check_diagram_link.sh"],
    args = [
        "$(rootpath :clickable_example_links)",
        "overview.puml",
        "Proxy",
        "proxy_detail.puml",
    ],
    data = [":clickable_example_links"],
)

# The JSON feeds the Sphinx extension: the rendered overview diagram links to
# the detail page.
sh_test(
    name = "clickable_example_rendered_test",
    srcs = ["check_clickable_render.sh"],
    args = [
        "$(rootpath :clickable_example_lib_doc)",
        "architectural_design/_main/artifacts/dependable_element/arch_design_clickable_example_overview/static/clickable/overview.html",
        "static/clickable/proxy_detail.html#proxy-detail",
    ],
    data = [":clickable_example_lib_doc"],
)

# Live example of clickable_plantuml's cross-diagram-type "interface" linking:
# interface_overview.puml (a component diagram) references `InternalInterface`
# via a `-(` binding on a unit, and interface_detail.puml (auto-detected as a
# class diagram because the interface has a method) defines it - both share
# the FQN `package_a.InternalInterface` because ids are rooted at the
# enclosing `package_a` package, not at the `@startuml` name. Mirrors
# validation/core/integration_test/component_internal_api/positive_interface_match.
# Regression-checked by :interface_example_link_json_test below.
architectural_design(
    name = "arch_design_interface_example",
    internal_api = ["clickable/interface_detail.puml"],
    static = ["clickable/interface_overview.puml"],
)

dependable_element(
    name = "interface_example_lib",
    architectural_design = [":arch_design_interface_example"],
    components = [],
    dependability_analysis = ["//lib/tl3:dependability_analysis_target"],
    integrity_level = "B",
    # Downgraded to warnings for the same reason as clickable_example_lib
    # above: this fixture intentionally reuses "InternalInterface" as both a
    # reference and a definition, which the dependable-element validator
    # can't distinguish from an accidental duplicate id.
    maturity = "development",
    requirements = ["//lib/tl3:feat_req"],
    tags = ["manual"],
    tests = [],
    deps = [],
)

output_file(
    name = "interface_example_links",
    src = ":interface_example_lib_index",
    suffix = "diagram_links.json",
)

sh_test(
    name = "interface_example_link_json_test",
    srcs = ["check_diagram_link.sh"],
    args = [
        "$(rootpath :interface_example_links)",
        "interface_overview.puml",
        "InternalInterface",
        "interface_detail.puml",
    ],
    data = [":interface_example_links"],
)

# Live example of clickable_plantuml's pure class-diagram linking:
# class_overview.puml references `AuditTrail` as a bare, member-less class,
# and class_detail.puml defines it (it has a method, making it the
# elaboration site). Regression-checked by :class_example_link_json_test
# below.
#
# Both files are class diagrams (no component diagram is involved in this
# scenario), so they're routed through unit_design()/unit()/component() --
# not a bare architectural_design static list -- mirroring
# :namespace_unit_design below. architectural_design's `static` attribute is
# reserved for component diagrams only.
unit_design(
    name = "class_example_unit_design",
    static = [
        "clickable/class_overview.puml",
        "clickable/class_detail.puml",
    ],
)

unit(
    name = "class_example_unit",
    testonly = True,
    # RealImpl-style rationale: mock_lib1 has no matching C++ class, only
    # illustrative for this fixture's linking scenario.
    maturity = "development",
    tests = ["//lib/tl3:test_unit_tests"],
    unit_design = [":class_example_unit_design"],
    implementation = ["//lib/tl3:mock_lib1"],
)

component(
    name = "class_example_component",
    testonly = True,
    components = [":class_example_unit"],
    requirements = [
        "//lib/tl3:comp_req",
        "//lib/tl3:feat_req",
    ],
    tags = ["manual"],
    tests = [],
)

dependable_element(
    name = "class_example_lib",
    testonly = True,
    architectural_design = [],
    components = [":class_example_component"],
    dependability_analysis = ["//lib/tl3:dependability_analysis_target"],
    integrity_level = "B",
    # Downgraded to warnings for the same reason as clickable_example_lib
    # above: this fixture intentionally reuses "AuditTrail" as both a
    # reference and a definition, which the dependable-element validator
    # can't distinguish from an accidental duplicate id.
    maturity = "development",
    requirements = ["//lib/tl3:feat_req"],
    tags = ["manual"],
    tests = [],
    deps = [],
)

output_file(
    name = "class_example_links",
    src = ":class_example_lib_index",
    suffix = "diagram_links.json",
)

sh_test(
    name = "class_example_link_json_test",
    srcs = ["check_diagram_link.sh"],
    args = [
        "$(rootpath :class_example_links)",
        "class_overview.puml",
        "AuditTrail",
        "class_detail.puml",
    ],
    data = [":class_example_links"],
)

# Interface bound to a unit in the static architecture (public_api_overview.puml),
# defined in the public API (public_api_detail.puml); both share the FQN
# package_pub.PublicInterface.
architectural_design(
    name = "arch_design_public_api_example",
    package = "package_pub_api",
    public_api = ["clickable/public_api_detail.puml"],
    static = ["clickable/public_api_overview.puml"],
)

# public_api items must be referenced by a FailureMode of the element's own safety analysis.
failure_modes(
    name = "public_api_example_failure_modes",
    srcs = ["clickable/public_api_failure_modes.trlc"],
    deps = [":arch_design_public_api_example"],
)

fault_trees(
    name = "public_api_example_fault_trees",
    srcs = ["clickable/public_api_fta.puml"],
    deps = [":public_api_example_failure_modes"],
)

safety_analysis(
    name = "public_api_example_safety_analysis",
    failure_modes = [":public_api_example_failure_modes"],
    fault_trees = ":public_api_example_fault_trees",
    tags = ["manual"],
)

dependability_analysis(
    name = "public_api_example_dependability_analysis",
    arch_design = ":arch_design_public_api_example",
    safety_analysis = [":public_api_example_safety_analysis"],
    tags = ["manual"],
)

dependable_element(
    name = "public_api_example_lib",
    architectural_design = [":arch_design_public_api_example"],
    components = [],
    dependability_analysis = [":public_api_example_dependability_analysis"],
    integrity_level = "B",
    # Downgraded to warnings for the same reason as clickable_example_lib
    # above: this fixture intentionally reuses "PublicInterface" as both a
    # reference and a definition, which the dependable-element validator
    # can't distinguish from an accidental duplicate id.
    maturity = "development",
    requirements = ["//lib/tl3:feat_req"],
    tags = ["manual"],
    tests = [],
    deps = [],
)

output_file(
    name = "public_api_example_links",
    src = ":public_api_example_lib_index",
    suffix = "diagram_links.json",
)

sh_test(
    name = "public_api_example_link_json_test",
    srcs = ["check_diagram_link.sh"],
    args = [
        "$(rootpath :public_api_example_links)",
        "public_api_overview.puml",
        "PublicInterface",
        "public_api_detail.puml",
    ],
    data = [":public_api_example_links"],
)

# Live example of clickable_plantuml's "unit to class diagram" linking chain:
# the *static* architecture (unit_overview.puml, a component diagram) shows
# `unit_one` as a leaf unit (no children) - a reference - and
# unit_class_detail.puml (a class diagram naming a class after the same unit,
# nested in the matching namespace) defines it. Both share the FQN
# `package_u.component_u.unit_one`, since component-diagram ids and
# class-diagram namespace FQNs use the same dot-joined scheme. Regression-
# checked by :unit_example_link_json_test below.
#
# unit_class_detail.puml is a class diagram, so it's routed through
# unit_design()/unit()/component() (not architectural_design's `static`,
# which is component-diagrams only) - mirroring :namespace_unit_design below.
architectural_design(
    name = "arch_design_unit_example",
    static = ["clickable/unit_overview.puml"],
)

unit_design(
    name = "unit_example_unit_design",
    static = ["clickable/unit_class_detail.puml"],
)

unit(
    name = "unit_example_unit",
    testonly = True,
    # RealImpl-style rationale: mock_lib1 has no matching C++ class, only
    # illustrative for this fixture's linking scenario.
    maturity = "development",
    tests = ["//lib/tl3:test_unit_tests"],
    unit_design = [":unit_example_unit_design"],
    implementation = ["//lib/tl3:mock_lib1"],
)

component(
    name = "unit_example_component",
    testonly = True,
    components = [":unit_example_unit"],
    requirements = [
        "//lib/tl3:comp_req",
        "//lib/tl3:feat_req",
    ],
    tags = ["manual"],
    tests = [],
)

dependable_element(
    name = "unit_example_lib",
    testonly = True,
    architectural_design = [":arch_design_unit_example"],
    components = [":unit_example_component"],
    dependability_analysis = ["//lib/tl3:dependability_analysis_target"],
    integrity_level = "B",
    # Downgraded to warnings for the same reason as clickable_example_lib
    # above: this fixture intentionally reuses "unit_one" (well, its FQN) as
    # both a reference and a definition, which the dependable-element
    # validator can't distinguish from an accidental duplicate id.
    maturity = "development",
    requirements = ["//lib/tl3:feat_req"],
    tags = ["manual"],
    tests = [],
    deps = [],
)

output_file(
    name = "unit_example_links",
    src = ":unit_example_lib_index",
    suffix = "diagram_links.json",
)

sh_test(
    name = "unit_example_link_json_test",
    srcs = ["check_diagram_link.sh"],
    args = [
        "$(rootpath :unit_example_links)",
        "unit_overview.puml",
        "unit_one",
        "unit_class_detail.puml",
    ],
    data = [":unit_example_links"],
)

# Namespace as link target: namespace_unit_class_detail.puml elaborates
# `ns_unit` only via the enclosing namespace
# `package_ns::component_ns::ns_unit`, nesting class `RealImpl`. The leaf
# `ns_unit` in namespace_unit_overview.puml must link to it. Routed through
# unit_design() so unit_design diagrams are part of the links input.
# Checked by :namespace_unit_example_link_json_test.
unit_design(
    name = "namespace_unit_design",
    static = ["clickable/namespace_unit_class_detail.puml"],
)

unit(
    name = "namespace_unit",
    testonly = True,
    # RealImpl is illustrative only (mock_lib1 has no matching C++ class);
    # downgrade the design-vs-implementation validation finding to a
    # warning, same rationale as maturity="development" elsewhere in this
    # file.
    maturity = "development",
    tests = ["//lib/tl3:test_unit_tests"],
    unit_design = [":namespace_unit_design"],
    implementation = ["//lib/tl3:mock_lib1"],
)

component(
    name = "namespace_unit_component",
    testonly = True,
    components = [":namespace_unit"],
    requirements = [
        "//lib/tl3:comp_req",
        "//lib/tl3:feat_req",
    ],
    tags = ["manual"],
    tests = [],
)

architectural_design(
    name = "arch_design_namespace_unit_example",
    static = ["clickable/namespace_unit_overview.puml"],
)

dependable_element(
    name = "namespace_unit_example_lib",
    testonly = True,
    architectural_design = [":arch_design_namespace_unit_example"],
    components = [":namespace_unit_component"],
    dependability_analysis = ["//lib/tl3:dependability_analysis_target"],
    integrity_level = "B",
    # Downgraded to warnings for the same reason as clickable_example_lib
    # above: this fixture intentionally reuses "ns_unit" (its FQN) as both a
    # reference (static architecture) and a definition (namespace synthesis),
    # which the dependable-element validator can't distinguish from an
    # accidental duplicate id.
    maturity = "development",
    requirements = ["//lib/tl3:feat_req"],
    tags = ["manual"],
    tests = [],
    deps = [],
)

output_file(
    name = "namespace_unit_example_links",
    src = ":namespace_unit_example_lib_index",
    suffix = "diagram_links.json",
)

sh_test(
    name = "namespace_unit_example_link_json_test",
    srcs = ["check_diagram_link.sh"],
    args = [
        "$(rootpath :namespace_unit_example_links)",
        "namespace_unit_overview.puml",
        "ns_unit",
        "namespace_unit_class_detail.puml",
    ],
    data = [":namespace_unit_example_links"],
)

# Seooc-shaped unit link (unit id package_lf.component_lf.unit_x, class
# namespace id unit_x; the ids differ). The link is the clickable fallback on
# the shared last segment, the unit name.
unit_design(
    name = "leaf_unit_design",
    static = ["clickable/leaf_unit_class_detail.puml"],
)

unit(
    name = "leaf_unit",
    testonly = True,
    maturity = "development",
    tests = ["//lib/tl3:test_unit_tests"],
    unit_design = [":leaf_unit_design"],
    implementation = ["//lib/tl3:mock_lib1"],
)

component(
    name = "leaf_unit_component",
    testonly = True,
    components = [":leaf_unit"],
    requirements = [
        "//lib/tl3:comp_req",
        "//lib/tl3:feat_req",
    ],
    tags = ["manual"],
    tests = [],
)

architectural_design(
    name = "arch_design_leaf_unit_example",
    static = ["clickable/leaf_unit_overview.puml"],
)

dependable_element(
    name = "leaf_unit_example_lib",
    testonly = True,
    architectural_design = [":arch_design_leaf_unit_example"],
    components = [":leaf_unit_component"],
    dependability_analysis = ["//lib/tl3:dependability_analysis_target"],
    integrity_level = "B",
    maturity = "development",
    requirements = ["//lib/tl3:feat_req"],
    tags = ["manual"],
    tests = [],
    deps = [],
)

output_file(
    name = "leaf_unit_example_links",
    src = ":leaf_unit_example_lib_index",
    suffix = "diagram_links.json",
)

sh_test(
    name = "leaf_unit_example_link_json_test",
    srcs = ["check_diagram_link.sh"],
    args = [
        "$(rootpath :leaf_unit_example_links)",
        "leaf_unit_overview.puml",
        "unit_x",
        "leaf_unit_class_detail.puml",
    ],
    data = [":leaf_unit_example_links"],
)

# "Dynamic to static" linking chain: the sequence diagram dynamic_overview.puml
# shows `Dispatcher` and `Worker` (references); dynamic_component_detail.puml
# shows both as leaf units (references). Their class diagrams
# (dynamic_dispatcher_class.puml, dynamic_worker_class.puml) are the click
# targets, like :unit_example above. TaskInterface is a reference in the
# component diagram and defined in the public API
# (dynamic_public_api_detail.puml), like :public_api_example above.
# Checked by :dynamic_example_link_json_test,
# :dynamic_dispatcher_class_link_json_test,
# :dynamic_worker_class_link_json_test and
# :dynamic_public_api_link_json_test below.
#
# The sequence diagram has no refined call, so there are no call links; see
# :diagram_links_golden.
#
# The class diagrams go through unit_design()/unit()/component(), as in
# :namespace_unit_design/:unit_example_unit_design above.
architectural_design(
    name = "arch_design_dynamic_example",
    dynamic = ["clickable/dynamic_overview.puml"],
    package = "dynamic_example_api",
    public_api = ["clickable/dynamic_public_api_detail.puml"],
    static = ["clickable/dynamic_component_detail.puml"],
)

unit_design(
    name = "dynamic_dispatcher_unit_design",
    static = ["clickable/dynamic_dispatcher_class.puml"],
)

unit(
    name = "dynamic_dispatcher_unit",
    testonly = True,
    # RealImpl-style rationale: mock_lib1 has no matching C++ class, only
    # illustrative for this fixture's linking scenario.
    maturity = "development",
    tests = [],
    unit_design = [":dynamic_dispatcher_unit_design"],
    implementation = ["//lib/tl3:mock_lib1"],
)

unit_design(
    name = "dynamic_worker_unit_design",
    static = ["clickable/dynamic_worker_class.puml"],
)

unit(
    name = "dynamic_worker_unit",
    testonly = True,
    # RealImpl-style rationale: mock_lib1 has no matching C++ class, only
    # illustrative for this fixture's linking scenario.
    maturity = "development",
    tests = [],
    unit_design = [":dynamic_worker_unit_design"],
    implementation = ["//lib/tl3:mock_lib1"],
)

component(
    name = "dynamic_example_component",
    testonly = True,
    components = [
        ":dynamic_dispatcher_unit",
        ":dynamic_worker_unit",
    ],
    requirements = [
        "//lib/tl3:comp_req",
        "//lib/tl3:feat_req",
    ],
    tags = ["manual"],
    tests = [],
)

# public_api items must be referenced by a FailureMode in the SEooC's own
# safety analysis (see :public_api_example_safety_analysis above for the same reasoning)
# - the shared dependability_analysis_target fixture is deliberately empty, so
# this scenario gets its own minimal safety analysis that traces to "TaskInterface".
failure_modes(
    name = "dynamic_example_failure_modes",
    srcs = ["clickable/dynamic_public_api_failure_modes.trlc"],
    deps = [":arch_design_dynamic_example"],
)

fault_trees(
    name = "dynamic_example_fault_trees",
    srcs = ["clickable/dynamic_public_api_fta.puml"],
    deps = [":dynamic_example_failure_modes"],
)

safety_analysis(
    name = "dynamic_example_safety_analysis",
    failure_modes = [":dynamic_example_failure_modes"],
    fault_trees = ":dynamic_example_fault_trees",
)

dependability_analysis(
    name = "dynamic_example_dependability_analysis",
    arch_design = ":arch_design_dynamic_example",
    safety_analysis = [":dynamic_example_safety_analysis"],
    tags = ["manual"],
)

dependable_element(
    name = "dynamic_example_lib",
    testonly = True,
    architectural_design = [":arch_design_dynamic_example"],
    components = [":dynamic_example_component"],
    dependability_analysis = [":dynamic_example_dependability_analysis"],
    integrity_level = "B",
    # Downgraded to warnings for the same reason as clickable_example_lib
    # above: this fixture intentionally reuses "Dispatcher"/"Worker"/
    # "TaskInterface" as both references and definitions, which the
    # dependable-element validator can't distinguish from an accidental
    # duplicate id.
    maturity = "development",
    requirements = ["//lib/tl3:feat_req"],
    tags = ["manual"],
    tests = [],
    deps = [],
)

output_file(
    name = "dynamic_example_links",
    src = ":dynamic_example_lib_index",
    suffix = "diagram_links.json",
)

[sh_test(
    name = name,
    srcs = ["check_diagram_link.sh"],
    args = ["$(rootpath :dynamic_example_links)"] + link,
    data = [":dynamic_example_links"],
) for name, link in {
    "dynamic_dispatcher_class_link_json_test": [
        "dynamic_component_detail.puml",
        "Dispatcher",
        "dynamic_dispatcher_class.puml",
    ],
    "dynamic_example_link_json_test": [
        "dynamic_overview.puml",
        "Worker",
        "dynamic_worker_class.puml",
    ],
    "dynamic_public_api_link_json_test": [
        "dynamic_component_detail.puml",
        "TaskInterface",
        "dynamic_public_api_detail.puml",
    ],
    "dynamic_worker_class_link_json_test": [
        "dynamic_component_detail.puml",
        "Worker",
        "dynamic_worker_class.puml",
    ],
}.items()]

# ============================================================================
# Zoom and call links (diagram_links.json golden)
# ============================================================================

# Zoom across two architectural designs: element link, call links, a variant
# and an `!include` call (no link).
architectural_design(
    name = "diagram_links_system_design",
    dynamic = [
        "diagram_links/overview.puml",
        "diagram_links/ping.iuml",
    ],
    maturity = "development",
    static = ["diagram_links/component_diagram.puml"],
)

architectural_design(
    name = "diagram_links_component_design",
    dynamic = [
        "diagram_links/get_detail.puml",
        "diagram_links/ping_detail.puml",
        "diagram_links/put_first.puml",
        "diagram_links/put_second.puml",
    ],
    maturity = "development",
)

dependable_element(
    name = "diagram_links_lib",
    architectural_design = [
        ":diagram_links_system_design",
        ":diagram_links_component_design",
    ],
    components = [],
    dependability_analysis = ["//lib/tl3:dependability_analysis_target"],
    integrity_level = "B",
    maturity = "development",
    requirements = ["//lib/tl3:feat_req"],
    tags = ["manual"],
    tests = [],
)

output_file(
    name = "diagram_links_json",
    src = ":diagram_links_lib_index",
    suffix = "diagram_links.json",
)

# Refresh with: bazel run //artifacts/dependable_element:diagram_links_golden
golden_test(
    name = "diagram_links_golden",
    src = ":diagram_links_json",
    golden = "diagram_links/diagram_links.json.golden",
)

# The links of the golden stem from refinements that pass the zoom check.
output_file(
    name = "diagram_links_validation_log",
    src = ":diagram_links_lib_index",
    output_group = "debug",
    suffix = "dependable_element.artifacts_dependable_element.diagram_links_lib_index.log",
)

sh_test(
    name = "diagram_links_validation_test",
    srcs = ["check_no_zoom_findings.sh"],
    args = ["$(rootpath :diagram_links_validation_log)"],
    data = [":diagram_links_validation_log"],
)

# ============================================================================
# Links to dependency sites
# ============================================================================

architectural_design(
    name = "arch_design_dep",
    static = ["dep_seooc_lib.puml"],
)

# Minimal dependable element used as a dependency target to test
# the deps attribute of dependable_element (i.e. SEooC depending on another SEooC).
# Composed of a single component/unit pair so it satisfies the
# non-empty-composition validation (see check_non_empty_composition).
unit(
    name = "dep_unit",
    testonly = True,
    scope = ["//lib/tl3:mock_lib1"],
    tests = [],
    unit_design = ["//lib/tl3:test_unit_design"],
    implementation = ["//lib/tl3:mock_lib1"],
)

component(
    name = "dep_component",
    testonly = True,
    components = [":dep_unit"],
    requirements = [
        "//lib/tl3:comp_req",
        "//lib/tl3:feat_req",
    ],
    tags = ["manual"],
    tests = [],
)

dependable_element(
    name = "dep_seooc_lib",
    architectural_design = [":arch_design_dep"],
    components = [":dep_component"],
    dependability_analysis = ["//lib/tl3:dependability_analysis_target"],
    integrity_level = "B",
    maturity = "development",
    requirements = ["//lib/tl3:feat_req"],
    tags = ["manual"],
    tests = [],
    deps = [],
)

unit(
    name = "seooc_test_unit",
    testonly = True,
    scope = ["//lib/tl3:mock_lib1"],
    tests = [],
    unit_design = ["//lib/tl3:test_unit_design"],
    implementation = ["//lib/tl3:mock_lib1"],
)

component(
    name = "seooc_test_component",
    testonly = True,
    components = [":seooc_test_unit"],
    requirements = [
        "//lib/tl3:comp_req",
        "//lib/tl3:feat_req",
    ],
    tags = ["manual"],
    tests = [],
)

# maturity = "development": same rationale as dep_seooc_lib above.
dependable_element(
    name = "seooc_test_lib",
    architectural_design = ["//lib/tl3:arch_design"],
    components = [":seooc_test_component"],
    dependability_analysis = ["//lib/tl3:dependability_analysis_target"],
    integrity_level = "B",
    maturity = "development",
    requirements = ["//lib/tl3:feat_req"],
    tags = ["manual"],
    tests = [],
    deps = [":dep_seooc_lib"],  # dependency to other seoocs/score_components
)

# The AoU reaches this element directly and through chain-forwarding.
build_test(
    name = "aou_diamond_builds",
    targets = ["//:aou_diamond_top_index"],
)

# The generated link to the dependency, <repo>/<package>/<dep>_doc/index.html, is
# asserted at TL2 (docs_test); here the page exists in the merged HTML.
sh_test(
    name = "seooc_dep_pages_merged_test",
    srcs = ["//lib:check_pages_exist.sh"],
    args = [
        "$(rootpath :seooc_test_lib_doc)",
        "_main/artifacts/dependable_element/dep_seooc_lib_doc/index.html",
    ],
    data = [":seooc_test_lib_doc"],
)

architectural_design(
    name = "arch_design_design_name_example",
    static = ["design_name_example.puml"],
)

unit(
    name = "design_name_unit_bazel_target",
    testonly = True,
    design_name = "design_name_unit",
    scope = ["//lib/tl3:mock_lib1"],
    tests = [],
    unit_design = ["//lib/tl3:test_unit_design"],
    implementation = ["//lib/tl3:mock_lib1"],
)

component(
    name = "design_name_component_bazel_target",
    testonly = True,
    components = [":design_name_unit_bazel_target"],
    design_name = "design_name_component",
    requirements = [
        "//lib/tl3:comp_req",
        "//lib/tl3:feat_req",
    ],
    tags = ["manual"],
    tests = [],
)

# The explicit design names must match the PlantUML aliases.
dependable_element(
    name = "design_name_example_lib",
    architectural_design = [":arch_design_design_name_example"],
    components = [":design_name_component_bazel_target"],
    dependability_analysis = ["//lib/tl3:dependability_analysis_target"],
    integrity_level = "B",
    maturity = "development",
    requirements = ["//lib/tl3:feat_req"],
    tags = ["manual"],
    tests = [],
    deps = [],
)

output_file(
    name = "design_name_validation_log",
    src = ":design_name_example_lib_index",
    output_group = "debug",
    suffix = "dependable_element.artifacts_dependable_element.design_name_example_lib_index.log",
)

sh_test(
    name = "design_name_validation_test",
    srcs = ["//lib:check_validation_passes.sh"],
    args = ["$(rootpath :design_name_validation_log)"],
    data = [":design_name_validation_log"],
)

unit(
    name = "comp_req_root_cause_unit",
    testonly = True,
    tests = ["//lib/tl3:test_unit_tests"],
    unit_design = ["//lib/tl3:test_unit_design"],
    implementation = ["//lib/tl3:mock_lib1"],
)

component(
    name = "comp_req_root_cause_component",
    testonly = True,
    components = [":comp_req_root_cause_unit"],
    requirements = [
        "//lib/tl3:comp_req",
        "//lib/tl3:feat_req",
    ],
    tags = ["manual"],
    tests = [],
)

# Component requirements and root causes in one element: the lobster config lets
# "Root Cause Assessments" trace to "Root Causes", so "Root Causes" must be declared first.
dependable_element(
    name = "comp_req_root_cause_example_lib",
    testonly = True,
    architectural_design = [":arch_design_public_api_example"],
    components = [":comp_req_root_cause_component"],
    dependability_analysis = [":public_api_example_dependability_analysis"],
    integrity_level = "B",
    maturity = "development",
    requirements = ["//lib/tl3:feat_req"],
    tags = ["manual"],
    tests = [],
)

lobster_ci_report_test(
    name = "comp_req_root_cause_ci_report_test",
    expect_ci_success = True,
    index = ":comp_req_root_cause_example_lib_index",
)
