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

load(":dependable_element_test.bzl", "dependable_element_test_suite")
load(":docs_test.bzl", "dependable_element_docs_test_suite")
load(":pages_test.bzl", "dependable_element_pages_test_suite")

# TL2: analysis-contract tests (providers, action arguments, expected analysis failures).
dependable_element_test_suite(name = "dependable_element_analysis")

# TL2: documentation output (index, sphinx_module, serve alias, needs).
dependable_element_docs_test_suite(name = "dependable_element_docs_analysis")

# TL2: generated pages (unit, component, section, software architecture) and the lean verdict facade.
dependable_element_pages_test_suite(name = "dependable_element_pages_analysis")
