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

use diagnostics::ToolError;
use hierarchy_adapter::{adapt, adapt_designs, adapt_sources, Architecture, Library};

mod class_test;
mod component_test;

const VOCABULARY: &str = r"
package SCOREArchitectureDefinitions {
    abstract part def ArchitectureDesignSCORE;
    abstract part def ArchitectureElementSCORE;
    abstract part def SEooCSCORE :> ArchitectureElementSCORE;
    abstract part def ComponentSCORE :> ArchitectureElementSCORE;
    abstract part def UnitSCORE :> ArchitectureElementSCORE;
    abstract port def ArchitecturePortSCORE;
    abstract port def PublicApiPortSCORE :> ArchitecturePortSCORE;
    abstract port def InternalApiPortSCORE :> ArchitecturePortSCORE;
}";

fn convert(body: &str) -> Result<Architecture, ToolError> {
    let source =
        format!("package Example {{ private import SCOREArchitectureDefinitions::*; {body} }}");
    adapt(
        &source,
        Library::sources(vec![("score.sysml".to_owned(), VOCABULARY.to_owned())]),
        "model.sysml",
    )
}

fn failure(body: &str, message: &str) {
    let error = convert(body)
        .err()
        .expect("Model must be rejected")
        .to_string();
    assert!(error.contains(message), "{error}");
}

#[test]
fn rejects_empty_and_duplicate_source_sets() {
    for (component, api, message) in [
        (Vec::new(), Vec::new(), "Expected at least one SysML source"),
        (
            vec![
                ("model.sysml".to_owned(), "package First {}".to_owned()),
                ("model.sysml".to_owned(), "package Second {}".to_owned()),
            ],
            Vec::new(),
            "Duplicate SysML source filename",
        ),
        (
            Vec::new(),
            vec![
                ("model.sysml".to_owned(), "package API {}".to_owned()),
                ("model.sysml".to_owned(), "package API {}".to_owned()),
            ],
            "Duplicate SysML source filename",
        ),
    ] {
        let error = adapt_designs(
            component,
            api,
            Library::sources(vec![("score.sysml".to_owned(), VOCABULARY.to_owned())]),
        )
        .err()
        .expect("Invalid source set must be rejected")
        .to_string();
        assert!(error.contains(message), "{error}");
    }
}

#[test]
fn rejects_conflicting_contents_for_shared_design_source() {
    let error = adapt_designs(
        vec![("model.sysml".into(), "package A {}".into())],
        vec![("model.sysml".into(), "package B {}".into())],
        Library::sources(vec![("score.sysml".into(), VOCABULARY.into())]),
    )
    .err()
    .expect("Shared filenames must have identical contents");
    assert!(error
        .to_string()
        .contains("Conflicting SysML source contents"));
}

#[test]
fn rejects_parser_recovery_in_secondary_sources() {
    let error = adapt_sources(
        vec![
            (
                "root.sysml".to_owned(),
                "package Example { part system : Types::System; }".to_owned(),
            ),
            (
                "types.sysml".to_owned(),
                "package Types { part def System :> SCOREArchitectureDefinitions::SEooCSCORE {"
                    .to_owned(),
            ),
        ],
        Library::sources(vec![("score.sysml".to_owned(), VOCABULARY.to_owned())]),
    )
    .err()
    .expect("Invalid secondary source must be rejected")
    .to_string();
    assert!(error.contains("types.sysml"), "{error}");
    assert!(error.contains("Failed to parse SysML"), "{error}");
}

#[test]
fn reports_semantic_errors_before_projection_errors() {
    for source in [
        "part def Broken :> Broken;",
        r"
part def Broken :> Broken {
    attribute value;
}
part broken : Broken;
",
    ] {
        let error = convert(source)
            .err()
            .expect("Semantic errors must be reported before projection")
            .to_string();
        assert!(error.contains("Invalid SysML at model.sysml:"), "{error}");
        assert!(error.contains("cannot specialize itself"), "{error}");
    }
}

#[test]
fn rejects_sources_with_no_exportable_usages() {
    for source in [
        "package Empty {}",
        "package Types { part def Unused :> SCOREArchitectureDefinitions::UnitSCORE; }",
    ] {
        let error = adapt(
            source,
            Library::sources(vec![("score.sysml".into(), VOCABULARY.into())]),
            "model.sysml",
        )
        .err()
        .expect("Packages and type definitions alone do not produce architecture nodes")
        .to_string();
        assert!(
            error.contains("no supported architecture elements"),
            "{error}"
        );
    }
}

#[test]
fn resolves_design_groups_together_without_leaking_mapping_roots() {
    let components = r"
package Components {
    private import SCOREArchitectureDefinitions::*;
    port def ComponentOnlyAPI :> InternalApiPortSCORE {
        action def Op;
        out action ignored : Op;
    }
    part unit : Contracts::Unit;
}
";
    let api = r"
package Contracts {
    private import SCOREArchitectureDefinitions::*;
    port def API :> InternalApiPortSCORE {
        action def Op;
        in action GetData : Op;
    }
    part def Unit :> UnitSCORE {
        port api : API;
    }
    part not_exported : Unit;
}
";
    let graph = adapt_designs(
        vec![("components.sysml".into(), components.into())],
        vec![("api.sysml".into(), api.into())],
        Library::sources(vec![("score.sysml".into(), VOCABULARY.into())]),
    )
    .unwrap();
    assert!(graph.components.contains_key("Components.unit"));
    assert!(!graph.components.contains_key("Contracts.not_exported"));
    assert_eq!(
        graph.components["Components.unit"].relations[0].target,
        "Contracts.API"
    );
    assert_eq!(graph.api.entities.len(), 1);
    assert_eq!(graph.api.entities[0].id, "Contracts.API");
    assert_eq!(
        graph.api.entities[0].source_location.file.as_ref(),
        "api.sysml"
    );
}

#[test]
fn runs_only_the_requested_design_mapping() {
    for (component, api) in [
        (
            r"
port def API :> InternalApiPortSCORE {
    action def Op;
    out action call : Op;
}
part def U :> UnitSCORE;
part unit : U;
",
            "",
        ),
        (
            "",
            r"
port def API :> InternalApiPortSCORE {
    action def Op;
    in action call : Op;
}
part def U :> UnitSCORE {
    attribute value;
}
part unit : U;
",
        ),
    ] {
        let sources = |body: &str| {
            if body.is_empty() {
                Vec::new()
            } else {
                vec![(
                    "model.sysml".into(),
                    format!("package Example {{ private import SCOREArchitectureDefinitions::*; {body} }}"),
                )]
            }
        };
        let graph = adapt_designs(
            sources(component),
            sources(api),
            Library::sources(vec![("score.sysml".into(), VOCABULARY.into())]),
        )
        .unwrap();
        assert_eq!(graph.components.is_empty(), component.is_empty());
        assert_eq!(graph.api.entities.is_empty(), api.is_empty());
    }
}

#[test]
fn expands_multiple_top_level_usages_across_sources() {
    let graph = adapt_sources(
        vec![
            (
                "first.sysml".to_owned(),
                r"
package First {
    private import SCOREArchitectureDefinitions::*;
    part def S :> SEooCSCORE;
    part left : S;
}
"
                .to_owned(),
            ),
            (
                "second.sysml".to_owned(),
                r"
package Second {
    part right : First::S;
}
"
                .to_owned(),
            ),
        ],
        Library::sources(vec![("score.sysml".to_owned(), VOCABULARY.to_owned())]),
    )
    .unwrap();
    assert_eq!(graph.components.len(), 4);
    for (id, parent, file) in [
        ("First.left", "First", "first.sysml"),
        ("Second.right", "Second", "second.sysml"),
    ] {
        assert_eq!(graph.components[id].parent_id.as_deref(), Some(parent));
        assert_eq!(graph.components[id].source_location.file.as_ref(), file);
    }
}

#[test]
fn preserves_library_declarations_and_reports_unresolved_library_references() {
    let library = format!(
        r"{VOCABULARY}
package Contracts {{
    private import SCOREArchitectureDefinitions::*;
    port def API :> PublicApiPortSCORE;
    part def Base :> SEooCSCORE {{
        port api : API;
    }}
    part def Unused :> Missing;
}}"
    );
    let source = r"
package Example {
    part system : Contracts::Base;
}
";
    let graph = adapt(
        source,
        Library::sources(vec![("contracts.sysml".into(), library)]),
        "model.sysml",
    )
    .unwrap();
    assert_eq!(
        graph.components["Example.system"]
            .source_location
            .file
            .as_ref(),
        "model.sysml"
    );
    assert_eq!(
        graph.components["Contracts.API"]
            .source_location
            .file
            .as_ref(),
        "contracts.sysml"
    );
    let relation = &graph.components["Example.system"].relations[0];
    assert_eq!(relation.source_location.file.as_ref(), "contracts.sysml");
    assert!(relation.source_location.line > 0);
    assert_eq!(graph.warnings.len(), 1);
    assert!(graph.warnings[0].title().contains("Missing"));
    assert_eq!(
        graph.warnings[0].locations()[0].file.as_ref(),
        "contracts.sysml"
    );
    assert!(graph.warnings[0].locations()[0].line > 0);
}

#[test]
fn existing_validator_accepts_hierarchy_and_rejects_unit_parenting() {
    use component_serializer::ComponentSerializer;
    use std::{env, fs, path::PathBuf};
    use validation::{read_profile_inputs, run_profile, Profile};

    const DEFINITIONS: &str = r"
part def Reader :> UnitSCORE;
part def Controller :> ComponentSCORE {
    part reader : Reader;
}
part def System :> SEooCSCORE {
    part controller : Controller;
}
part def Design :> ArchitectureDesignSCORE {
    part system : System;
}
";

    let output = PathBuf::from(env::var("TEST_TMPDIR").unwrap()).join("adapter-validation");
    fs::create_dir(&output).unwrap();
    let graph_path = output.join("architecture.comd");
    let inputs_path = output.join("inputs.json");
    fs::write(
        &inputs_path,
        serde_json::json!({"component_diagrams": [graph_path]}).to_string(),
    )
    .unwrap();
    let validate = |definitions: &str| {
        let graph = convert(&format!("{definitions} part design : Design;")).unwrap();
        fs::write(
            &graph_path,
            ComponentSerializer::serialize(
                &graph.components,
                graph.name.as_deref(),
                Some("model.sysml"),
            ),
        )
        .unwrap();
        let inputs =
            read_profile_inputs(Profile::ArchitecturalDesign, inputs_path.to_str().unwrap())
                .unwrap();
        let result = run_profile(Profile::ArchitecturalDesign, &inputs).unwrap();
        assert!(result.ran_validator);
        result.result
    };
    assert!(validate(DEFINITIONS).is_empty());
    let result =
        validate(&DEFINITIONS.replace("Controller :> ComponentSCORE", "Controller :> UnitSCORE"));
    assert!(result
        .failures
        .iter()
        .any(|finding| finding.rule() == "component-anchoring.invalid-parent"));
    fs::remove_file(graph_path).unwrap();
    fs::remove_file(inputs_path).unwrap();
    fs::remove_dir(output).unwrap();
}
