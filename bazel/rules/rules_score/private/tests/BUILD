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

load(":architecture_labels_test.bzl", "architecture_labels_test_suite")
load(":certified_scope_test.bzl", "certified_scope_index_test_suite", "certified_scope_matching_test_suite", "certified_scope_selector_test_suite")
load(":collect_test.bzl", "collect_test_suite")
load(":component_docs_test.bzl", "component_docs_test_suite")
load(":coverage_lock_test.bzl", "coverage_lock_test_suite")
load(":de_checks_test.bzl", "de_checks_test_suite")
load(":de_docs_test.bzl", "de_docs_test_suite")
load(":de_hierarchy_test.bzl", "de_hierarchy_test_suite")
load(":docs_layout_test.bzl", "docs_layout_test_suite")
load(":docs_rst_test.bzl", "docs_rst_test_suite")
load(":docs_tree_test.bzl", "docs_tree_test_suite")
load(":label_path_test.bzl", "label_path_test_suite")
load(":lobster_config_test.bzl", "lobster_config_test_suite")
load(":maturity_test.bzl", "maturity_test_suite")
load(":puml_parser_test.bzl", "puml_parser_test_suite")
load(":puml_utils_test.bzl", "puml_utils_test_suite")
load(":requirement_sources_test.bzl", "requirement_sources_test_suite")
load(":tooling_provenance_test.bzl", "tooling_provenance_test_suite")
load(":unit_docs_test.bzl", "unit_docs_test_suite")
load(":verdict_test.bzl", "verdict_test_suite")

# TL1: tests of pure Starlark logic in private/*.bzl (skylib loadingtest).
architecture_labels_test_suite(name = "architecture_labels_test")

certified_scope_matching_test_suite(name = "certified_scope_matching_test")

certified_scope_index_test_suite(name = "certified_scope_index_test")

certified_scope_selector_test_suite(name = "certified_scope_selector_test")

collect_test_suite(name = "collect_test")

component_docs_test_suite(name = "component_docs_test")

coverage_lock_test_suite(name = "coverage_lock_test")

de_checks_test_suite(name = "de_checks_test")

de_docs_test_suite(name = "de_docs_test")

de_hierarchy_test_suite(name = "de_hierarchy_test")

docs_layout_test_suite(name = "docs_layout_test")

docs_rst_test_suite(name = "docs_rst_test")

docs_tree_test_suite(name = "docs_tree_test")

label_path_test_suite(name = "label_path_test")

lobster_config_test_suite(name = "lobster_config_test")

maturity_test_suite(name = "maturity_test")

puml_parser_test_suite(name = "puml_parser_test")

puml_utils_test_suite(name = "puml_utils_test")

requirement_sources_test_suite(name = "requirement_sources_test")

tooling_provenance_test_suite(name = "tooling_provenance_test")

unit_docs_test_suite(name = "unit_docs_test")

verdict_test_suite(name = "verdict_test")

test_suite(name = "l1")
