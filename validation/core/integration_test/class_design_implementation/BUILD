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

load("@rules_rust//rust:defs.bzl", "rust_test")

filegroup(
    name = "class_design_implementation_test_data",
    testonly = True,
    srcs = [
        "//validation/core/integration_test/class_design_implementation/negative_ambiguous_callable_field_differences:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_ambiguous_field_consistent_contention:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_ambiguous_scoped_parameter_overloads:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_class_member_missing:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_class_missing:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_class_missing_with_suggestion:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_class_missing_without_suggestion:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_complete_type_actual_mismatch:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_conflicting_class_redeclaration:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_duplicate_class_entity_implementation_input:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_entity_type_mismatch:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_enum_literal_mismatch:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_enum_literal_missing:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_enum_literal_missing_with_suggestion:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_free_function_missing:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_free_function_overload_mismatch:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_free_function_overloads_missing:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_free_function_parameter_type_mismatch:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_keyword_operator_return_type_mismatch:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_method_mismatch:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_method_missing:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_method_missing_with_suggestion:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_method_modifier_abstract_mismatch:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_method_modifier_const_missing_in_design:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_method_modifier_const_missing_in_implementation:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_method_modifier_mismatch:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_method_modifier_noexcept_mismatch:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_method_modifier_override_mismatch:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_method_modifier_virtual_mismatch:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_method_parameter_count_mismatch:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_method_parameter_low_level_const_mismatch:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_method_parameter_name_mismatch:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_method_parameter_type_mismatch:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_method_parameter_variadic_pack_expansion_mismatch:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_method_visibility_mismatch:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_multiple_design_overloads_compete_for_one_implementation:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_overview_relationship_missing:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_partial_specialization_interface_mismatch:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_partial_specialization_method_template_parameter_mismatch:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_relationship_missing:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_relationship_missing_with_suggestion:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_relationship_type_mismatch:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_scoped_parameter_namespace_mismatch:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_scoped_parameter_reference_kind:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_template_parameter_mismatch:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_template_parameter_pack_mismatch:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_type_alias_mismatch:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_type_alias_missing:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_type_alias_missing_with_suggestion:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_variable_mismatch:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_variable_missing_with_suggestion:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_variable_static_mismatch:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_variable_visibility_mismatch:case_data",
        "//validation/core/integration_test/class_design_implementation/negative_zero_parameter_design_with_parameterized_implementation:case_data",
        "//validation/core/integration_test/class_design_implementation/positive_class_declared_in_multiple_diagrams:case_data",
        "//validation/core/integration_test/class_design_implementation/positive_class_features:case_data",
        "//validation/core/integration_test/class_design_implementation/positive_class_template_forms:case_data",
        "//validation/core/integration_test/class_design_implementation/positive_conversion_operators:case_data",
        "//validation/core/integration_test/class_design_implementation/positive_east_const_types:case_data",
        "//validation/core/integration_test/class_design_implementation/positive_explicit_instantiations:case_data",
        "//validation/core/integration_test/class_design_implementation/positive_free_function_features:case_data",
        "//validation/core/integration_test/class_design_implementation/positive_keyword_operators:case_data",
        "//validation/core/integration_test/class_design_implementation/positive_method_features:case_data",
        "//validation/core/integration_test/class_design_implementation/positive_method_final_features:case_data",
        "//validation/core/integration_test/class_design_implementation/positive_method_inheritance_features:case_data",
        "//validation/core/integration_test/class_design_implementation/positive_method_template_pack_features:case_data",
        "//validation/core/integration_test/class_design_implementation/positive_move_only_function_defined_primary:case_data",
        "//validation/core/integration_test/class_design_implementation/positive_move_only_function_undefined_primary:case_data",
        "//validation/core/integration_test/class_design_implementation/positive_normalized_callable_duplicates:case_data",
        "//validation/core/integration_test/class_design_implementation/positive_overview_and_detail_merge:case_data",
        "//validation/core/integration_test/class_design_implementation/positive_overview_relationship_merge:case_data",
        "//validation/core/integration_test/class_design_implementation/positive_parameter_prefix_matches_multiple_implementation_overloads:case_data",
        "//validation/core/integration_test/class_design_implementation/positive_partial_parameters:case_data",
        "//validation/core/integration_test/class_design_implementation/positive_partial_specializations_share_design_id:case_data",
        "//validation/core/integration_test/class_design_implementation/positive_relationship_diamonds:case_data",
        "//validation/core/integration_test/class_design_implementation/positive_relationship_features:case_data",
        "//validation/core/integration_test/class_design_implementation/positive_return_multiplicities:case_data",
        "//validation/core/integration_test/class_design_implementation/positive_scoped_parameter_overloads:case_data",
        "//validation/core/integration_test/class_design_implementation/positive_scoped_type_names:case_data",
        "//validation/core/integration_test/class_design_implementation/positive_shared_implementation_dependency:case_data",
        "//validation/core/integration_test/class_design_implementation/positive_top_level_const_features:case_data",
        "//validation/core/integration_test/class_design_implementation/positive_unresolved_type_not_int:case_data",
        "//validation/core/integration_test/class_design_implementation/positive_variable_features:case_data",
    ],
)

rust_test(
    name = "class_design_implementation_integration_test",
    srcs = ["class_design_implementation_suite.rs"],
    crate_root = "class_design_implementation_suite.rs",
    data = [
        ":class_design_implementation_test_data",
    ],
    deps = [
        "//validation/core:validation_cli",
        "//validation/core/integration_test:test_framework",
        "@crates_score_tooling//:serde",
        "@crates_score_tooling//:serde_json",
    ],
)
