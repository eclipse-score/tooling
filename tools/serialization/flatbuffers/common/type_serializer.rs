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

use common_types::{QualifiedTypeName, TypeArgument, TypeDescription, TypeExpr, TypeNameSegment};
use flatbuffers::FlatBufferBuilder;
use type_fbs::type_description as fb;

pub struct TypeSerializer;

impl TypeSerializer {
    pub fn serialize_type_description<'a>(
        builder: &mut FlatBufferBuilder<'a>,
        description: &TypeDescription,
    ) -> flatbuffers::WIPOffset<fb::TypeDescription<'a>> {
        let raw_text = builder.create_string(&description.raw_text);
        let expression = description
            .expression
            .as_ref()
            .map(|expression| Self::serialize_type_expr(builder, expression));
        fb::TypeDescription::create(
            builder,
            &fb::TypeDescriptionArgs {
                raw_text: Some(raw_text),
                expression,
            },
        )
    }

    fn serialize_type_expr<'a>(
        builder: &mut FlatBufferBuilder<'a>,
        expression: &TypeExpr,
    ) -> flatbuffers::WIPOffset<fb::TypeExpr<'a>> {
        let (value_type, value) = match expression {
            TypeExpr::Builtin(name) => {
                let name = builder.create_string(name);
                let value =
                    fb::BuiltinType::create(builder, &fb::BuiltinTypeArgs { name: Some(name) });
                (fb::TypeExprValue::BuiltinType, value.as_union_value())
            }
            TypeExpr::NamedType(name) => {
                let name = Self::serialize_qualified_type_name(builder, name);
                let value = fb::NamedType::create(builder, &fb::NamedTypeArgs { name: Some(name) });
                (fb::TypeExprValue::NamedType, value.as_union_value())
            }
            TypeExpr::Template { name, arguments } => {
                let name = Self::serialize_qualified_type_name(builder, name);
                let arguments = Self::serialize_type_arguments(builder, arguments);
                let value = fb::TemplateType::create(
                    builder,
                    &fb::TemplateTypeArgs {
                        name: Some(name),
                        arguments: Some(arguments),
                    },
                );
                (fb::TypeExprValue::TemplateType, value.as_union_value())
            }
            TypeExpr::Array { element, size } => {
                let element = Self::serialize_type_expr(builder, element);
                let size = size.as_ref().map(|size| builder.create_string(size));
                let value = fb::ArrayType::create(
                    builder,
                    &fb::ArrayTypeArgs {
                        element: Some(element),
                        size,
                    },
                );
                (fb::TypeExprValue::ArrayType, value.as_union_value())
            }
            TypeExpr::Function {
                return_type,
                parameter_types,
                is_variadic,
                is_noexcept,
            } => {
                let return_type = Self::serialize_type_expr(builder, return_type);
                let parameter_offsets: Vec<_> = parameter_types
                    .iter()
                    .map(|ty| Self::serialize_type_expr(builder, ty))
                    .collect();
                let parameter_types = builder.create_vector(&parameter_offsets);
                let value = fb::FunctionType::create(
                    builder,
                    &fb::FunctionTypeArgs {
                        return_type: Some(return_type),
                        parameter_types: Some(parameter_types),
                        is_variadic: *is_variadic,
                        is_noexcept: *is_noexcept,
                    },
                );
                (fb::TypeExprValue::FunctionType, value.as_union_value())
            }
            TypeExpr::Pointer(inner) => {
                let inner = Self::serialize_type_expr(builder, inner);
                let value =
                    fb::PointerType::create(builder, &fb::PointerTypeArgs { inner: Some(inner) });
                (fb::TypeExprValue::PointerType, value.as_union_value())
            }
            TypeExpr::Reference(inner) => {
                let inner = Self::serialize_type_expr(builder, inner);
                let value = fb::ReferenceType::create(
                    builder,
                    &fb::ReferenceTypeArgs { inner: Some(inner) },
                );
                (fb::TypeExprValue::ReferenceType, value.as_union_value())
            }
            TypeExpr::RValueReference(inner) => {
                let inner = Self::serialize_type_expr(builder, inner);
                let value = fb::RValueReferenceType::create(
                    builder,
                    &fb::RValueReferenceTypeArgs { inner: Some(inner) },
                );
                (
                    fb::TypeExprValue::RValueReferenceType,
                    value.as_union_value(),
                )
            }
            TypeExpr::Const(inner) => {
                let inner = Self::serialize_type_expr(builder, inner);
                let value =
                    fb::ConstType::create(builder, &fb::ConstTypeArgs { inner: Some(inner) });
                (fb::TypeExprValue::ConstType, value.as_union_value())
            }
            TypeExpr::Volatile(inner) => {
                let inner = Self::serialize_type_expr(builder, inner);
                let value =
                    fb::VolatileType::create(builder, &fb::VolatileTypeArgs { inner: Some(inner) });
                (fb::TypeExprValue::VolatileType, value.as_union_value())
            }
        };
        fb::TypeExpr::create(
            builder,
            &fb::TypeExprArgs {
                value_type,
                value: Some(value),
            },
        )
    }

    pub fn serialize_qualified_type_name<'a>(
        builder: &mut FlatBufferBuilder<'a>,
        name: &QualifiedTypeName,
    ) -> flatbuffers::WIPOffset<fb::QualifiedTypeName<'a>> {
        let segment_offsets: Vec<_> = name
            .segments
            .iter()
            .map(|segment| {
                let (name, arguments) = match segment {
                    TypeNameSegment::Identifier(name) => (name, None),
                    TypeNameSegment::Template { name, arguments } => (
                        name,
                        Some(Self::serialize_type_arguments(builder, arguments)),
                    ),
                };
                let name = builder.create_string(name);
                fb::TypeNameSegment::create(
                    builder,
                    &fb::TypeNameSegmentArgs {
                        name: Some(name),
                        arguments,
                    },
                )
            })
            .collect();
        let segments = builder.create_vector(&segment_offsets);
        fb::QualifiedTypeName::create(
            builder,
            &fb::QualifiedTypeNameArgs {
                segments: Some(segments),
                is_global: name.is_global,
            },
        )
    }

    fn serialize_type_arguments<'a>(
        builder: &mut FlatBufferBuilder<'a>,
        arguments: &[TypeArgument],
    ) -> flatbuffers::WIPOffset<
        flatbuffers::Vector<'a, flatbuffers::ForwardsUOffset<fb::TypeArgument<'a>>>,
    > {
        let offsets: Vec<_> = arguments
            .iter()
            .map(|argument| {
                let (value_type, value) = match argument {
                    TypeArgument::Type(expression) => (
                        fb::TypeArgumentValue::TypeExpr,
                        Self::serialize_type_expr(builder, expression).as_union_value(),
                    ),
                    TypeArgument::Value(text) => {
                        let text = builder.create_string(text);
                        let value = fb::TemplateValue::create(
                            builder,
                            &fb::TemplateValueArgs { text: Some(text) },
                        );
                        (fb::TypeArgumentValue::TemplateValue, value.as_union_value())
                    }
                };
                fb::TypeArgument::create(
                    builder,
                    &fb::TypeArgumentArgs {
                        value_type,
                        value: Some(value),
                    },
                )
            })
            .collect();
        builder.create_vector(&offsets)
    }
}
