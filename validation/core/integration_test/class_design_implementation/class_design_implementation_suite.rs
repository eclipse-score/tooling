// *******************************************************************************
// Copyright (c) 2026 Contributors to the Eclipse Foundation
//
// See the NOTICE file(s) distributed with this work for additional
// information regarding copyright ownership.
//
// This program and the accompanying materials are made available under the
// terms of the Apache License Version 2.0 which is available at
// <https://www.apache.org/licenses/LICENSE-2.0>
//
// SPDX-License-Identifier: Apache-2.0
// *******************************************************************************

use test_framework::{
    assert_cli_result, collect_case_fbs_files, load_expected_yaml_fixture, normalize_yaml_result,
    run_validation_profile, CliRunResult,
};

const SUITE_DIR: &str = "class_design_implementation";

fn run_case_from_cli(
    case_dir: &str,
    design_class_fbs_paths: &[String],
    implementation_class_fbs_paths: &[String],
) -> CliRunResult {
    run_validation_profile(
        &format!("class_design_implementation_{case_dir}"),
        "unit",
        serde_json::json!({
            "design_classes": design_class_fbs_paths,
            "implementation_classes": implementation_class_fbs_paths,
        }),
    )
}

fn assert_case(case_dir: &str) {
    let expected = load_expected_yaml_fixture(SUITE_DIR, case_dir);
    let design_class_fbs_paths = collect_case_fbs_files(SUITE_DIR, case_dir, "unit_design_class");
    let implementation_class_fbs_paths =
        collect_case_fbs_files(SUITE_DIR, case_dir, "unit_implementation_class");

    let result = if !design_class_fbs_paths.is_empty() && !implementation_class_fbs_paths.is_empty()
    {
        run_case_from_cli(
            case_dir,
            &design_class_fbs_paths,
            &implementation_class_fbs_paths,
        )
    } else {
        panic!(
            "missing generated FBS fixtures for {case_dir}: expected at least one unit_design_class/*.fbs.bin and unit_implementation_class/*.fbs.bin",
        );
    };

    let result = normalize_yaml_result(result);
    assert_cli_result(case_dir, &expected, &result);
}

#[test]
fn positive_namespace_using() {
    assert_case("positive_namespace_using");
}

#[test]
fn negative_namespace_using_type_mismatch() {
    assert_case("negative_namespace_using_type_mismatch");
}

#[test]
fn negative_namespace_using_scope() {
    assert_case("negative_namespace_using_scope");
}

#[test]
fn negative_namespace_using_design_conflict() {
    assert_case("negative_namespace_using_design_conflict");
}

#[test]
fn negative_namespace_using_template_parameter_mismatch() {
    assert_case("negative_namespace_using_template_parameter_mismatch");
}

#[test]
fn positive_keyword_operators() {
    assert_case("positive_keyword_operators");
}

#[test]
fn negative_keyword_operator_return_type_mismatch() {
    assert_case("negative_keyword_operator_return_type_mismatch");
}

#[test]
fn positive_conversion_operators() {
    assert_case("positive_conversion_operators");
}

#[test]
fn positive_return_multiplicities() {
    assert_case("positive_return_multiplicities");
}

#[test]
fn positive_class_features() {
    assert_case("positive_class_features");
}

#[test]
fn positive_normalized_callable_duplicates() {
    assert_case("positive_normalized_callable_duplicates");
}

#[test]
fn positive_free_function_features() {
    assert_case("positive_free_function_features");
}

#[test]
fn positive_partial_parameters() {
    assert_case("positive_partial_parameters");
}

#[test]
fn negative_complete_type_actual_mismatch() {
    assert_case("negative_complete_type_actual_mismatch");
}

#[test]
fn positive_default_template_actual_omission() {
    assert_case("positive_default_template_actual_omission");
}

#[test]
fn positive_structured_template_actual_omission() {
    assert_case("positive_structured_template_actual_omission");
}

#[test]
fn negative_unsupported_template_actual_mismatch() {
    assert_case("negative_unsupported_template_actual_mismatch");
}

#[test]
fn positive_parameter_prefix_matches_multiple_implementation_overloads() {
    assert_case("positive_parameter_prefix_matches_multiple_implementation_overloads");
}

#[test]
fn positive_scoped_type_names() {
    assert_case("positive_scoped_type_names");
}

#[test]
fn positive_east_const_types() {
    assert_case("positive_east_const_types");
}

#[test]
fn positive_scoped_parameter_overloads() {
    assert_case("positive_scoped_parameter_overloads");
}

#[test]
fn negative_namespace_substring_type_mismatch() {
    assert_case("negative_namespace_substring_type_mismatch");
}

#[test]
fn negative_scoped_parameter_namespace_mismatch() {
    assert_case("negative_scoped_parameter_namespace_mismatch");
}

#[test]
fn negative_scoped_parameter_reference_kind() {
    assert_case("negative_scoped_parameter_reference_kind");
}

#[test]
fn negative_ambiguous_callable_field_differences() {
    assert_case("negative_ambiguous_callable_field_differences");
}

#[test]
fn negative_ambiguous_field_consistent_contention() {
    assert_case("negative_ambiguous_field_consistent_contention");
}

#[test]
fn negative_ambiguous_scoped_parameter_overloads() {
    assert_case("negative_ambiguous_scoped_parameter_overloads");
}

#[test]
fn negative_multiple_design_overloads_compete_for_one_implementation() {
    assert_case("negative_multiple_design_overloads_compete_for_one_implementation");
}

#[test]
fn negative_zero_parameter_design_with_parameterized_implementation() {
    assert_case("negative_zero_parameter_design_with_parameterized_implementation");
}

#[test]
fn positive_shared_implementation_dependency() {
    assert_case("positive_shared_implementation_dependency");
}

#[test]
fn positive_method_features() {
    assert_case("positive_method_features");
}

#[test]
fn positive_namespace_package_forms() {
    assert_case("positive_namespace_package_forms");
}

#[test]
fn positive_method_final_features() {
    assert_case("positive_method_final_features");
}

// #[test]
// fn positive_method_template_pack_features() {
//     assert_case("positive_method_template_pack_features");
// }

#[test]
fn positive_overview_and_detail_merge() {
    assert_case("positive_overview_and_detail_merge");
}

#[test]
fn positive_overview_relationship_merge() {
    assert_case("positive_overview_relationship_merge");
}

#[test]
fn positive_relationship_features() {
    assert_case("positive_relationship_features");
}

#[test]
fn positive_relationship_diamonds() {
    assert_case("positive_relationship_diamonds");
}

#[test]
fn positive_variable_features() {
    assert_case("positive_variable_features");
}

#[test]
fn positive_top_level_const_features() {
    assert_case("positive_top_level_const_features");
}

#[test]
fn positive_unresolved_type_not_int() {
    assert_case("positive_unresolved_type_not_int");
}

#[test]
fn positive_method_inheritance_features() {
    assert_case("positive_method_inheritance_features");
}

#[test]
fn negative_class_missing() {
    assert_case("negative_class_missing");
}

#[test]
fn negative_class_member_missing() {
    assert_case("negative_class_member_missing");
}

#[test]
fn negative_class_missing_with_suggestion() {
    assert_case("negative_class_missing_with_suggestion");
}

#[test]
fn negative_class_missing_without_suggestion() {
    assert_case("negative_class_missing_without_suggestion");
}

#[test]
fn negative_type_alias_missing_with_suggestion() {
    assert_case("negative_type_alias_missing_with_suggestion");
}

#[test]
fn negative_variable_missing_with_suggestion() {
    assert_case("negative_variable_missing_with_suggestion");
}

#[test]
fn negative_method_missing_with_suggestion() {
    assert_case("negative_method_missing_with_suggestion");
}

#[test]
fn negative_enum_literal_missing_with_suggestion() {
    assert_case("negative_enum_literal_missing_with_suggestion");
}

#[test]
fn negative_relationship_missing_with_suggestion() {
    assert_case("negative_relationship_missing_with_suggestion");
}

#[test]
fn negative_conflicting_class_redeclaration() {
    assert_case("negative_conflicting_class_redeclaration");
}

#[test]
fn positive_class_declared_in_multiple_diagrams() {
    assert_case("positive_class_declared_in_multiple_diagrams");
}

#[test]
fn positive_partial_specializations_share_design_id() {
    assert_case("positive_partial_specializations_share_design_id");
}

#[test]
fn negative_duplicate_class_entity_implementation_input() {
    assert_case("negative_duplicate_class_entity_implementation_input");
}

#[test]
fn negative_duplicate_class_id_case() {
    assert_case("negative_duplicate_class_id_case");
}

#[test]
fn negative_entity_type_mismatch() {
    assert_case("negative_entity_type_mismatch");
}

#[test]
fn negative_variable_mismatch() {
    assert_case("negative_variable_mismatch");
}

#[test]
fn negative_variable_static_mismatch() {
    assert_case("negative_variable_static_mismatch");
}

#[test]
fn negative_variable_visibility_mismatch() {
    assert_case("negative_variable_visibility_mismatch");
}

#[test]
fn negative_method_missing() {
    assert_case("negative_method_missing");
}

#[test]
fn negative_free_function_missing() {
    assert_case("negative_free_function_missing");
}

#[test]
fn negative_free_function_parameter_type_mismatch() {
    assert_case("negative_free_function_parameter_type_mismatch");
}

#[test]
fn negative_free_function_overload_mismatch() {
    assert_case("negative_free_function_overload_mismatch");
}

#[test]
fn negative_free_function_overloads_missing() {
    assert_case("negative_free_function_overloads_missing");
}

#[test]
fn negative_method_mismatch() {
    assert_case("negative_method_mismatch");
}

#[test]
fn negative_method_modifier_mismatch() {
    assert_case("negative_method_modifier_mismatch");
}

#[test]
fn negative_method_modifier_const_missing_in_design() {
    assert_case("negative_method_modifier_const_missing_in_design");
}

#[test]
fn negative_method_modifier_const_missing_in_implementation() {
    assert_case("negative_method_modifier_const_missing_in_implementation");
}

#[test]
fn negative_method_modifier_override_mismatch() {
    assert_case("negative_method_modifier_override_mismatch");
}

#[test]
fn negative_method_modifier_virtual_mismatch() {
    assert_case("negative_method_modifier_virtual_mismatch");
}

#[test]
fn negative_method_modifier_abstract_mismatch() {
    assert_case("negative_method_modifier_abstract_mismatch");
}

#[test]
fn negative_method_modifier_noexcept_mismatch() {
    assert_case("negative_method_modifier_noexcept_mismatch");
}

#[test]
fn negative_method_parameter_count_mismatch() {
    assert_case("negative_method_parameter_count_mismatch");
}

#[test]
fn negative_method_parameter_low_level_const_mismatch() {
    assert_case("negative_method_parameter_low_level_const_mismatch");
}

#[test]
fn negative_method_parameter_name_mismatch() {
    assert_case("negative_method_parameter_name_mismatch");
}

#[test]
fn negative_method_parameter_type_mismatch() {
    assert_case("negative_method_parameter_type_mismatch");
}

#[test]
fn negative_method_parameter_variadic_pack_expansion_mismatch() {
    assert_case("negative_method_parameter_variadic_pack_expansion_mismatch");
}

#[test]
fn negative_method_visibility_mismatch() {
    assert_case("negative_method_visibility_mismatch");
}

#[test]
fn negative_relationship_missing() {
    assert_case("negative_relationship_missing");
}

#[test]
fn negative_overview_relationship_missing() {
    assert_case("negative_overview_relationship_missing");
}

#[test]
fn negative_group_not_cpp_namespace() {
    assert_case("negative_group_not_cpp_namespace");
}

#[test]
fn negative_relationship_type_mismatch() {
    assert_case("negative_relationship_type_mismatch");
}

#[test]
fn negative_type_alias_missing() {
    assert_case("negative_type_alias_missing");
}

#[test]
fn negative_type_alias_mismatch() {
    assert_case("negative_type_alias_mismatch");
}

#[test]
fn negative_enum_literal_missing() {
    assert_case("negative_enum_literal_missing");
}

#[test]
fn negative_enum_literal_mismatch() {
    assert_case("negative_enum_literal_mismatch");
}

#[test]
fn negative_template_missing_in_design() {
    assert_case("negative_template_missing_in_design");
}

#[test]
fn negative_template_parameter_mismatch() {
    assert_case("negative_template_parameter_mismatch");
}

#[test]
fn negative_template_parameter_pack_mismatch() {
    assert_case("negative_template_parameter_pack_mismatch");
}

#[test]
fn positive_class_template_forms() {
    assert_case("positive_class_template_forms");
}

#[test]
fn positive_explicit_instantiations() {
    assert_case("positive_explicit_instantiations");
}

#[test]
fn negative_partial_specialization_interface_mismatch() {
    assert_case("negative_partial_specialization_interface_mismatch");
}

#[test]
fn negative_partial_specialization_method_template_parameter_mismatch() {
    assert_case("negative_partial_specialization_method_template_parameter_mismatch");
}

#[test]
fn positive_move_only_function_undefined_primary() {
    assert_case("positive_move_only_function_undefined_primary");
}

#[test]
fn positive_move_only_function_defined_primary() {
    assert_case("positive_move_only_function_defined_primary");
}

#[test]
fn negative_alias_target_substitution() {
    assert_case("negative_alias_target_substitution");
}
