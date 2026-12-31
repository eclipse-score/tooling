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

use resolver_traits::{DiagramResolver, DiagramSource, GroupResolveError};
use sequence_logic::SequenceTree;
use sequence_parser::SeqPumlDocument;

use crate::error::SequenceResolverError;
use crate::lifecycle_validator::validate_lifecycle_consistency;
use crate::participant_table::{build_participant_table, declared_participants, ParticipantTable};
use crate::statement_resolver::build_sequence_tree;

/// Resolver for sequence diagrams.
///
/// `resolve` builds the participant table and sequence logic tree, then
/// validates lifecycle consistency before assembling the final `SequenceTree`.
/// The resolver stores no per-document state, so the same instance can resolve
/// multiple documents safely.
#[derive(Default)]
pub struct SequenceResolver;

impl SequenceResolver {
    fn resolve_with_peers(
        document: &SeqPumlDocument,
        peers: &[&ParticipantTable],
    ) -> Result<SequenceTree, SequenceResolverError> {
        let table = build_participant_table(&document.statements, peers)?;
        let root = build_sequence_tree(&document.statements, &table)?;
        validate_lifecycle_consistency(&root, &table.participants)?;

        Ok(SequenceTree {
            source: None,
            name: document.name.clone(),
            participants: table.participants,
            root,
        })
    }
}

impl DiagramResolver for SequenceResolver {
    type Document = SeqPumlDocument;
    type Output = SequenceTree;
    type Error = SequenceResolverError;

    fn resolve(&mut self, document: &SeqPumlDocument) -> Result<SequenceTree, Self::Error> {
        Self::resolve_with_peers(document, &[])
    }

    /// Resolves the files of one view together: a participant a file references
    /// but does not declare resolves to the explicit declaration in another
    /// file. Statements, lifecycle checks and the output stay per file.
    fn resolve_group(
        documents: &[DiagramSource<'_, SeqPumlDocument>],
    ) -> Result<Vec<SequenceTree>, GroupResolveError<Self::Error>> {
        let declared: Vec<ParticipantTable> = documents
            .iter()
            .map(|document| {
                declared_participants(&document.document.statements)
                    .map_err(|source| GroupResolveError::in_file(document.name, source))
            })
            .collect::<Result<_, _>>()?;

        documents
            .iter()
            .enumerate()
            .map(|(index, document)| {
                let peers: Vec<&ParticipantTable> = declared
                    .iter()
                    .enumerate()
                    .filter(|(peer_index, _)| *peer_index != index)
                    .map(|(_, table)| table)
                    .collect();

                Self::resolve_with_peers(document.document, &peers)
                    .map_err(|source| GroupResolveError::in_file(document.name, source))
            })
            .collect()
    }
}

#[cfg(test)]
mod sequence_resolver_tests {
    use super::SequenceResolver;
    use crate::SequenceResolverError;
    use diagnostics::ToFinding;
    use parser_core::common_ast::{Arrow, ArrowDecor, ArrowLine};
    use parser_core::DiagramParser;
    use resolver_traits::DiagramResolver;
    use sequence_logic::{MessageKind, Node, SourceLocation};
    use sequence_parser::sequence_ast::{
        Message, MessageEndpoint, ParticipantIdentifier, SeqPumlDocument, Statement,
    };

    fn solid_arrow() -> Arrow {
        Arrow {
            left: None,
            line: ArrowLine {
                raw: "-".to_string(),
            },
            middle: None,
            right: Some(ArrowDecor {
                raw: ">".to_string(),
            }),
        }
    }

    fn dummy_source_location() -> SourceLocation {
        SourceLocation::new("test.puml", 0)
    }

    fn message_endpoint(name: &str) -> MessageEndpoint {
        MessageEndpoint::Participant(ParticipantIdentifier {
            display_name: name.to_string(),
            alias: None,
        })
    }

    fn make_call(from: &str, to: &str, label: &str) -> Statement {
        Statement::Message(Message {
            left: message_endpoint(from),
            arrow: solid_arrow(),
            right: message_endpoint(to),
            suffix: None,
            description: Some(label.to_string()),
            source_location: dummy_source_location(),
        })
    }

    /// SequenceResolver must implement DiagramResolver — compile-time check.
    #[test]
    fn test_implements_diagram_resolver_trait() {
        fn assert_is_diagram_resolver<R: DiagramResolver>() {}
        assert_is_diagram_resolver::<SequenceResolver>();
    }

    /// An empty diagram produces an empty SequenceTree.
    #[test]
    fn test_empty_document_yields_empty_tree() {
        let mut resolver = SequenceResolver;
        let doc = SeqPumlDocument {
            name: Some("empty".to_string()),
            statements: vec![],
        };
        let tree = resolver.resolve(&doc).expect("must not fail");
        assert!(tree.root.items.is_empty());
        assert_eq!(tree.name.as_deref(), Some("empty"));
    }

    /// resolve must be callable multiple times without carrying state from a previous call.
    #[test]
    fn test_resolver_is_stateless_across_calls() {
        let stmts = vec![make_call("A", "B", "ping")];
        let doc1 = SeqPumlDocument {
            name: Some("first".to_string()),
            statements: stmts.clone(),
        };
        let doc2 = SeqPumlDocument {
            name: Some("second".to_string()),
            statements: stmts,
        };

        let mut resolver = SequenceResolver;
        let tree1 = resolver.resolve(&doc1).unwrap();
        let tree2 = resolver.resolve(&doc2).unwrap();

        assert_eq!(tree1.root.items.len(), tree2.root.items.len());
    }

    fn resolve_text(body: &str) -> Result<sequence_logic::SequenceTree, SequenceResolverError> {
        let source = format!("@startuml\n{body}\n@enduml\n");
        let path = std::rc::Rc::new(std::path::PathBuf::from("labels.puml"));
        let doc = sequence_parser::PumlSequenceParser
            .parse_file(&path, &source, puml_utils::LogLevel::Error)
            .unwrap();
        SequenceResolver.resolve(&doc)
    }

    #[test]
    fn invalid_labels_fail_with_source_location_and_finding() {
        for statement in [
            "A -> B : Foo(x,)",
            "A ->> B : cb(x,,y)",
            "A ->> B : free text",
            "A -> B ** : Box<T,>::Run()",
            "A -> B !! : Foo(x,)",
        ] {
            let error =
                resolve_text(&format!("A -> B : Valid\n{statement}\nA -> B : Later")).unwrap_err();
            let SequenceResolverError::InvalidMessageLabel {
                label,
                source_location,
                ..
            } = &error
            else {
                panic!("unexpected error: {error:?}");
            };
            assert!(!label.is_empty());
            assert_eq!(source_location.file.as_ref(), "labels.puml");
            assert_eq!(source_location.line, 3);
            assert!(error.to_string().contains("expected a complete call label"));
            let finding = error.to_finding();
            assert_eq!(finding.rule(), "sequence-resolver.invalid-message-label");
            assert_eq!(finding.locations(), &[source_location.clone()]);
        }
    }

    #[test]
    fn return_and_dashed_reply_preserve_labels() {
        for (text, method) in [
            ("Data*", ""),
            ("free text", ""),
            ("Foo(x,)", ""),
            ("MakeResult(value)", "MakeResult"),
        ] {
            for statement in [format!("return {text}"), format!("B --> A : {text}")] {
                let tree = resolve_text(&format!("A -> B ++ : Valid\n{statement}")).unwrap();
                let reply = tree
                    .root
                    .items
                    .iter()
                    .find_map(|node| match node {
                        Node::Interaction(interaction)
                            if interaction.kind == MessageKind::Reply =>
                        {
                            Some(interaction)
                        }
                        _ => None,
                    })
                    .expect("reply must exist");
                assert_eq!(reply.sender.as_deref(), Some("B"));
                assert_eq!(reply.receiver.as_deref(), Some("A"));
                let label = &reply.message;
                assert_eq!(label.raw_label, text);
                assert_eq!(label.method_name, method);
            }
        }
    }
}
