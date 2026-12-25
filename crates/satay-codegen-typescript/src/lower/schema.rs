//! Schema lowering from [`satay_ir`] definitions and uses into TypeScript model IR.

use std::collections::{BTreeMap, BTreeSet};

use satay_ir::{
    AdditionalProperties, CompositionKind, CompositionSchema, DecodePolicy, DefinitionId,
    IntegerInterpretation, ObjectSchema, Property, PropertyPolicy, SchemaUse, StringInterpretation,
    StringScalar, StringSchema, TypeExpr,
};

use crate::error::{Error, ValidationError};
use crate::ident::{property_ident, property_ident_from_words, type_ident, unique_ident};
use crate::lower::constraint::{
    validate_array_constraints, validate_numeric_constraints, validate_string_constraints,
};
use crate::model::{
    Component, ComponentKind, DiscriminatedBranch, DiscriminatedUnionModel, EnumModel, Field,
    FieldDecodePolicy, ObjectModel, ParsedIntegerKind, ParsedStringKind, RangeModel, TsType,
};

/// Stateful lowerer for component definitions and inline schema uses.
pub(crate) struct SchemaLowerer<'a> {
    api: &'a satay_ir::Api,
    names: BTreeMap<DefinitionId, String>,
    recursive_defs: BTreeSet<DefinitionId>,
}

impl<'a> SchemaLowerer<'a> {
    /// Reserves collision-free `PascalCase` TypeScript names for all definitions
    /// and detects recursive reference cycles.
    pub(crate) fn new(api: &'a satay_ir::Api) -> Self {
        let mut used = BTreeSet::new();
        let mut names = BTreeMap::new();
        for (id, def) in api.definitions() {
            let candidate = type_ident(&def.source_name);
            let ts_name = unique_ident(candidate, &mut used);
            names.insert(id, ts_name);
        }
        let recursive_defs = find_recursive_definitions(api);
        Self {
            api,
            names,
            recursive_defs,
        }
    }

    /// Lowers all component definitions in allocation order.
    pub(crate) fn lower_components(&mut self) -> Result<Vec<Component>, Error> {
        let mut components = vec![];
        for (id, def) in self.api.definitions() {
            let context = format!("components.schemas.{}", def.source_name);
            let ts_name = self.names[&id].clone();
            let recursive = self.recursive_defs.contains(&id);
            let kind = self.lower_component_kind(id, &def.schema, &context)?;
            components.push(Component {
                source_name: def.source_name.clone(),
                ts_name,
                description: def.schema.annotations.description.clone(),
                recursive,
                kind,
            });
        }
        Ok(components)
    }

    /// Lowers any schema use (property, array item, parameter, body, response) to [`TsType`].
    pub(crate) fn lower_schema_use(
        &mut self,
        schema: &SchemaUse,
        context: &str,
    ) -> Result<TsType, Error> {
        let base = self.lower_type_expr(&schema.ty, schema, context)?;
        if schema.nullable
            && !matches!(base, TsType::Null | TsType::JsonValue | TsType::Nullable(_))
        {
            Ok(TsType::Nullable(Box::new(base)))
        } else {
            Ok(base)
        }
    }

    fn lower_component_kind(
        &mut self,
        id: DefinitionId,
        schema: &SchemaUse,
        context: &str,
    ) -> Result<ComponentKind, Error> {
        if let TypeExpr::Invalid(diag) = &schema.ty {
            return Err(Error::Frontend(diag.clone()));
        }

        if !schema.nullable {
            match &schema.ty {
                TypeExpr::Object(obj) if !obj.properties.is_empty() => {
                    let model = self.lower_object(obj, context)?;
                    return Ok(ComponentKind::Object(model));
                }
                TypeExpr::String(string) => {
                    if let Some(kind) = Self::try_lower_string_component(string, context)? {
                        return Ok(kind);
                    }
                }
                TypeExpr::Composition(comp) => {
                    if let Some(kind) =
                        self.try_lower_composition_component(Some(id), comp, context)?
                    {
                        return Ok(kind);
                    }
                }
                _ => {}
            }
        }

        let ty = self.lower_schema_use(schema, context)?;
        Ok(ComponentKind::Alias(ty))
    }

    fn try_lower_string_component(
        string: &StringSchema,
        context: &str,
    ) -> Result<Option<ComponentKind>, Error> {
        if let Some(values) = &string.enum_values {
            if let Some(const_val) = &string.const_value {
                if !values.contains(const_val) {
                    return Err(ValidationError::UnsupportedSchema {
                        context: context.to_owned(),
                        reason: format!("const value `{const_val}` is not present in sibling enum"),
                    }
                    .into());
                }
                return Ok(Some(ComponentKind::Enum(EnumModel {
                    values: vec![const_val.clone()],
                    open: false,
                })));
            }
            if values.is_empty() {
                return Err(ValidationError::UnsupportedSchema {
                    context: context.to_owned(),
                    reason: "string enum cannot be empty".to_owned(),
                }
                .into());
            }
            return Ok(Some(ComponentKind::Enum(EnumModel {
                values: dedup_preserve_order(values),
                open: false,
            })));
        }

        if let Some(const_val) = &string.const_value {
            return Ok(Some(ComponentKind::Enum(EnumModel {
                values: vec![const_val.clone()],
                open: false,
            })));
        }

        match &string.interpretation {
            StringInterpretation::IntegerRange { bounds, .. } => {
                let bounds = validate_numeric_constraints(bounds, true, context)?;
                return Ok(Some(ComponentKind::Range(RangeModel {
                    integer: true,
                    bounds,
                })));
            }
            StringInterpretation::NumberRange { bounds } => {
                let bounds = validate_numeric_constraints(bounds, false, context)?;
                return Ok(Some(ComponentKind::Range(RangeModel {
                    integer: false,
                    bounds,
                })));
            }
            _ => {}
        }

        Ok(None)
    }

    fn try_lower_composition_component(
        &mut self,
        self_id: Option<DefinitionId>,
        comp: &CompositionSchema,
        context: &str,
    ) -> Result<Option<ComponentKind>, Error> {
        match comp.kind {
            CompositionKind::AllOf => {
                if comp.branches.len() == 1
                    && let TypeExpr::Ref(target) = comp.branches[0].ty
                    && !comp.branches[0].nullable
                    && !self.is_object_definition(target)
                {
                    let ts_name = self.lookup_name(target, context)?;
                    return Ok(Some(ComponentKind::Alias(TsType::Named(ts_name))));
                }
                let mut visiting = BTreeSet::new();
                if let Some(id) = self_id {
                    visiting.insert(id);
                }
                let obj = self.flatten_all_of(comp, &mut visiting, context)?;
                Ok(Some(ComponentKind::Object(obj)))
            }
            CompositionKind::AnyOf | CompositionKind::OneOf => {
                if let Some(discriminator) = &comp.discriminator {
                    let model = self.lower_discriminated_union(comp, discriminator, context)?;
                    return Ok(Some(ComponentKind::DiscriminatedUnion(model)));
                }
                if let Some(open_enum) = Self::try_lower_open_string_enum(comp, context)? {
                    return Ok(Some(ComponentKind::Enum(open_enum)));
                }
                let (branches, has_null) = self.lower_plain_union_branches(comp, context)?;
                if has_null {
                    return Ok(None);
                }
                if branches.len() == 1 {
                    return Ok(Some(ComponentKind::Alias(
                        branches.into_iter().next().expect("checked len == 1"),
                    )));
                }
                Ok(Some(ComponentKind::Union(branches)))
            }
        }
    }

    fn lower_type_expr(
        &mut self,
        expr: &TypeExpr,
        schema: &SchemaUse,
        context: &str,
    ) -> Result<TsType, Error> {
        match expr {
            TypeExpr::Invalid(diag) => Err(Error::Frontend(diag.clone())),
            TypeExpr::String(string) => self.lower_string(string, schema, context),
            TypeExpr::Integer(integer) => Self::lower_integer(integer, schema, context),
            TypeExpr::Number(number) => {
                let constraints =
                    validate_numeric_constraints(&number.constraints, false, context)?;
                Ok(TsType::Number(constraints))
            }
            TypeExpr::Boolean => Ok(TsType::Boolean),
            TypeExpr::Null => Ok(TsType::Null),
            TypeExpr::AnyJson => Ok(TsType::JsonValue),
            TypeExpr::Ref(id) => Ok(TsType::Named(self.lookup_name(*id, context)?)),
            TypeExpr::Array(array) => {
                let constraints = validate_array_constraints(&array.constraints, context)?;
                let item = self.lower_schema_use(&array.items, &format!("{context}[]"))?;
                Ok(TsType::Array {
                    item: Box::new(item),
                    constraints,
                })
            }
            TypeExpr::Object(obj) => self.lower_object_as_type(obj, context),
            TypeExpr::Composition(comp) => self.lower_composition_as_type(comp, context),
        }
    }

    fn lower_string(
        &mut self,
        string: &StringSchema,
        schema: &SchemaUse,
        context: &str,
    ) -> Result<TsType, Error> {
        if let Some(values) = &string.enum_values {
            if let Some(const_val) = &string.const_value {
                if !values.contains(const_val) {
                    return Err(ValidationError::UnsupportedSchema {
                        context: context.to_owned(),
                        reason: format!("const value `{const_val}` is not present in sibling enum"),
                    }
                    .into());
                }
                return Ok(TsType::StringConst(const_val.clone()));
            }
            if values.is_empty() {
                return Err(ValidationError::UnsupportedSchema {
                    context: context.to_owned(),
                    reason: "string enum cannot be empty".to_owned(),
                }
                .into());
            }
            return Ok(TsType::InlineEnum(EnumModel {
                values: dedup_preserve_order(values),
                open: false,
            }));
        }

        if let Some(const_val) = &string.const_value {
            return Ok(TsType::StringConst(const_val.clone()));
        }

        match &string.interpretation {
            StringInterpretation::Plain => {
                if schema.annotations.format.as_deref() == Some("unixtime") {
                    return Ok(TsType::ParsedString(ParsedStringKind::UnixTime));
                }
                let constraints = validate_string_constraints(&string.constraints, context)?;
                if schema.annotations.format.as_deref() == Some("uri") {
                    return Ok(TsType::ParsedString(ParsedStringKind::Url(constraints)));
                }
                Ok(TsType::String(constraints))
            }
            StringInterpretation::Scalar(scalar) => {
                Ok(TsType::ParsedString(lower_string_scalar(*scalar)))
            }
            StringInterpretation::MappedBool(mapping) => Ok(TsType::ParsedString(
                ParsedStringKind::MappedBool(mapping.clone()),
            )),
            StringInterpretation::IntegerRange { bounds, .. } => {
                let bounds = validate_numeric_constraints(bounds, true, context)?;
                Ok(TsType::Range(RangeModel {
                    integer: true,
                    bounds,
                }))
            }
            StringInterpretation::NumberRange { bounds } => {
                let bounds = validate_numeric_constraints(bounds, false, context)?;
                Ok(TsType::Range(RangeModel {
                    integer: false,
                    bounds,
                }))
            }
            StringInterpretation::Coordinates(coords) => {
                let target_id = coords.target();
                let target_def = self.api.definition(target_id).ok_or_else(|| {
                    ValidationError::MissingDefinition {
                        context: context.to_owned(),
                    }
                })?;
                let target_ts_name = self.lookup_name(target_id, context)?;
                let ts_fields = self.resolve_coordinate_fields(
                    target_id,
                    target_def,
                    coords.fields(),
                    context,
                )?;
                Ok(TsType::ParsedString(ParsedStringKind::Coordinates {
                    target_ts_name,
                    wire_fields: coords.fields().clone(),
                    ts_fields,
                    delimiter: coords.delimiter().to_owned(),
                }))
            }
        }
    }

    fn resolve_coordinate_fields(
        &self,
        target_id: DefinitionId,
        target_def: &satay_ir::Definition,
        wire_fields: &[String; 2],
        context: &str,
    ) -> Result<[String; 2], Error> {
        let Some(properties) = self.definition_object_properties(target_id, target_def, context)?
        else {
            return Err(ValidationError::InvalidCoordinates {
                context: context.to_owned(),
                reason: format!(
                    "target `{}` must be an object schema",
                    target_def.source_name
                ),
            }
            .into());
        };
        let mut resolved = Vec::with_capacity(2);
        for wire in wire_fields {
            let prop = properties
                .iter()
                .find(|prop| prop.wire_name == *wire)
                .ok_or_else(|| ValidationError::InvalidCoordinates {
                    context: context.to_owned(),
                    reason: format!(
                        "target `{}` has no property `{wire}`",
                        target_def.source_name
                    ),
                })?;
            let ts_name = match &prop.policy {
                PropertyPolicy::Ignored => {
                    return Err(ValidationError::InvalidCoordinates {
                        context: context.to_owned(),
                        reason: format!(
                            "target `{}` property `{wire}` is ignored",
                            target_def.source_name
                        ),
                    }
                    .into());
                }
                PropertyPolicy::Included {
                    identifier: Some(words),
                    ..
                } => property_ident_from_words(words),
                PropertyPolicy::Included {
                    identifier: None, ..
                } => property_ident(&prop.wire_name),
            };
            resolved.push(ts_name);
        }
        Ok([resolved.remove(0), resolved.remove(0)])
    }

    fn lower_integer(
        integer: &satay_ir::IntegerSchema,
        schema: &SchemaUse,
        context: &str,
    ) -> Result<TsType, Error> {
        match &integer.interpretation {
            IntegerInterpretation::Bool => Ok(TsType::ParsedInteger(ParsedIntegerKind::Bool)),
            IntegerInterpretation::Numeric { .. } => {
                if schema.annotations.format.as_deref() == Some("unixtime") {
                    return Ok(TsType::ParsedInteger(ParsedIntegerKind::UnixTime));
                }
                let constraints =
                    validate_numeric_constraints(&integer.constraints, true, context)?;
                Ok(TsType::Integer(constraints))
            }
        }
    }

    fn lower_object_as_type(&mut self, obj: &ObjectSchema, context: &str) -> Result<TsType, Error> {
        if obj.properties.is_empty() {
            match &obj.additional_properties {
                AdditionalProperties::Allowed => {
                    return Ok(TsType::Map(Box::new(TsType::JsonValue)));
                }
                AdditionalProperties::Schema(value_schema) => {
                    let value_ty = self.lower_schema_use(
                        value_schema,
                        &format!("{context}.additionalProperties"),
                    )?;
                    return Ok(TsType::Map(Box::new(value_ty)));
                }
                AdditionalProperties::Unspecified | AdditionalProperties::Forbidden => {
                    return Err(ValidationError::UnsupportedSchema {
                        context: context.to_owned(),
                        reason: "object has neither `properties` nor a supported `additionalProperties` schema".to_owned(),
                    }
                    .into());
                }
            }
        }
        let model = self.lower_object(obj, context)?;
        Ok(TsType::InlineObject(model))
    }

    fn lower_object(&mut self, obj: &ObjectSchema, context: &str) -> Result<ObjectModel, Error> {
        if let AdditionalProperties::Schema(extra) = &obj.additional_properties
            && let TypeExpr::Invalid(diag) = &extra.ty
        {
            return Err(Error::Frontend(diag.clone()));
        }
        self.lower_properties(&obj.properties, context)
    }

    fn lower_properties(
        &mut self,
        properties: &[Property],
        context: &str,
    ) -> Result<ObjectModel, Error> {
        let mut fields = vec![];
        let mut has_ignored_fields = false;
        let mut seen_ts_names: BTreeMap<String, String> = BTreeMap::new();

        for prop in properties {
            let prop_ctx = format!("{context}.{}", prop.wire_name);
            // Validate even ignored properties so retained diagnostics surface.
            let ty = self.lower_schema_use(&prop.value, &prop_ctx)?;

            let (identifier, decoding) = match &prop.policy {
                PropertyPolicy::Ignored => {
                    has_ignored_fields = true;
                    continue;
                }
                PropertyPolicy::Included {
                    identifier,
                    decoding,
                } => (identifier, decoding),
            };

            let ts_name = match identifier {
                Some(words) => property_ident_from_words(words),
                None => property_ident(&prop.wire_name),
            };

            if let Some(first_property) =
                seen_ts_names.insert(ts_name.clone(), prop.wire_name.clone())
            {
                return Err(ValidationError::DuplicateFieldName {
                    context: context.to_owned(),
                    first_property,
                    second_property: prop.wire_name.clone(),
                    ts_name,
                }
                .into());
            }

            let decoding = match decoding {
                DecodePolicy::PropagateError => FieldDecodePolicy::PropagateError,
                DecodePolicy::ErrorAsAbsent => FieldDecodePolicy::ErrorAsNull,
                DecodePolicy::SentinelAsAbsent(sentinels) => {
                    FieldDecodePolicy::SentinelAsNull(sentinels.values().to_vec())
                }
            };

            fields.push(Field {
                wire_name: prop.wire_name.clone(),
                ts_name,
                description: prop.value.annotations.description.clone(),
                ty,
                required: prop.required,
                decoding,
            });
        }

        Ok(ObjectModel {
            fields,
            has_ignored_fields,
        })
    }

    fn lower_composition_as_type(
        &mut self,
        comp: &CompositionSchema,
        context: &str,
    ) -> Result<TsType, Error> {
        match comp.kind {
            CompositionKind::AllOf => {
                if comp.branches.len() == 1
                    && let TypeExpr::Ref(target) = comp.branches[0].ty
                    && !comp.branches[0].nullable
                    && !self.is_object_definition(target)
                {
                    let ts_name = self.lookup_name(target, context)?;
                    return Ok(TsType::Named(ts_name));
                }
                let mut visiting = BTreeSet::new();
                let obj = self.flatten_all_of(comp, &mut visiting, context)?;
                Ok(TsType::InlineObject(obj))
            }
            CompositionKind::AnyOf | CompositionKind::OneOf => {
                if let Some(discriminator) = &comp.discriminator {
                    let model = self.lower_discriminated_union(comp, discriminator, context)?;
                    return Ok(TsType::InlineDiscriminatedUnion(model));
                }
                if let Some(open_enum) = Self::try_lower_open_string_enum(comp, context)? {
                    return Ok(TsType::InlineEnum(open_enum));
                }
                let (branches, has_null) = self.lower_plain_union_branches(comp, context)?;
                let base = if branches.len() == 1 {
                    branches.into_iter().next().expect("checked len == 1")
                } else {
                    TsType::InlineUnion(branches)
                };
                if has_null
                    && !matches!(base, TsType::Null | TsType::JsonValue | TsType::Nullable(_))
                {
                    Ok(TsType::Nullable(Box::new(base)))
                } else {
                    Ok(base)
                }
            }
        }
    }

    fn flatten_all_of(
        &mut self,
        comp: &CompositionSchema,
        visiting: &mut BTreeSet<DefinitionId>,
        context: &str,
    ) -> Result<ObjectModel, Error> {
        if comp.branches.is_empty() {
            return Err(ValidationError::UnsupportedComposition {
                context: context.to_owned(),
                reason: "allOf must contain at least one branch".to_owned(),
            }
            .into());
        }
        let mut collected = vec![];
        let mut seen_wire_names = BTreeSet::new();
        self.collect_all_of_properties(
            comp,
            visiting,
            &mut collected,
            &mut seen_wire_names,
            context,
        )?;
        self.lower_properties(&collected, context)
    }

    fn definition_object_properties(
        &self,
        target_id: DefinitionId,
        target_def: &satay_ir::Definition,
        context: &str,
    ) -> Result<Option<Vec<Property>>, Error> {
        if let TypeExpr::Invalid(diag) = &target_def.schema.ty {
            return Err(Error::Frontend(diag.clone()));
        }
        if target_def.schema.nullable {
            return Ok(None);
        }
        match &target_def.schema.ty {
            TypeExpr::Object(obj) if !obj.properties.is_empty() => {
                if let AdditionalProperties::Schema(extra) = &obj.additional_properties
                    && let TypeExpr::Invalid(diag) = &extra.ty
                {
                    return Err(Error::Frontend(diag.clone()));
                }
                Ok(Some(obj.properties.clone()))
            }
            TypeExpr::Composition(comp) if comp.kind == CompositionKind::AllOf => {
                if comp.branches.len() == 1
                    && let TypeExpr::Ref(inner_id) = comp.branches[0].ty
                    && !comp.branches[0].nullable
                    && !self.is_object_definition(inner_id)
                {
                    return Ok(None);
                }
                if comp.branches.is_empty() {
                    return Ok(None);
                }
                let mut visiting = BTreeSet::from([target_id]);
                let mut collected = vec![];
                let mut seen = BTreeSet::new();
                self.collect_all_of_properties(
                    comp,
                    &mut visiting,
                    &mut collected,
                    &mut seen,
                    context,
                )?;
                Ok(Some(collected))
            }
            _ => Ok(None),
        }
    }

    fn collect_all_of_properties(
        &self,
        comp: &CompositionSchema,
        visiting: &mut BTreeSet<DefinitionId>,
        out: &mut Vec<Property>,
        seen_wire_names: &mut BTreeSet<String>,
        context: &str,
    ) -> Result<(), Error> {
        if comp.branches.is_empty() {
            return Err(ValidationError::UnsupportedComposition {
                context: context.to_owned(),
                reason: "allOf must contain at least one branch".to_owned(),
            }
            .into());
        }
        for (idx, branch) in comp.branches.iter().enumerate() {
            if let TypeExpr::Invalid(diag) = &branch.ty {
                return Err(Error::Frontend(diag.clone()));
            }
            if branch.nullable {
                return Err(ValidationError::UnsupportedComposition {
                    context: format!("{context}.allOf[{idx}]"),
                    reason: "nullable allOf branch is not supported".to_owned(),
                }
                .into());
            }
            match &branch.ty {
                TypeExpr::Object(obj) if !obj.properties.is_empty() => {
                    push_all_of_object_properties(obj, out, seen_wire_names, context)?;
                }
                TypeExpr::Ref(target) => {
                    let target_def = self.api.definition(*target).ok_or_else(|| {
                        ValidationError::MissingDefinition {
                            context: format!("{context}.allOf[{idx}]"),
                        }
                    })?;
                    if let TypeExpr::Invalid(diag) = &target_def.schema.ty {
                        return Err(Error::Frontend(diag.clone()));
                    }
                    if target_def.schema.nullable {
                        return Err(ValidationError::UnsupportedComposition {
                            context: format!("{context}.allOf[{idx}]"),
                            reason: format!(
                                "nullable allOf target `{}` is not supported",
                                target_def.source_name
                            ),
                        }
                        .into());
                    }
                    if !visiting.insert(*target) {
                        return Err(ValidationError::RecursiveAllOf {
                            context: context.to_owned(),
                            schema: target_def.source_name.clone(),
                        }
                        .into());
                    }
                    match &target_def.schema.ty {
                        TypeExpr::Object(obj) if !obj.properties.is_empty() => {
                            push_all_of_object_properties(obj, out, seen_wire_names, context)?;
                        }
                        TypeExpr::Composition(inner) if inner.kind == CompositionKind::AllOf => {
                            self.collect_all_of_properties(
                                inner,
                                visiting,
                                out,
                                seen_wire_names,
                                context,
                            )?;
                        }
                        _ => {
                            return Err(ValidationError::UnsupportedComposition {
                                context: format!("{context}.allOf[{idx}]"),
                                reason: format!(
                                    "allOf branch `{}` is not an object schema",
                                    target_def.source_name
                                ),
                            }
                            .into());
                        }
                    }
                    visiting.remove(target);
                }
                TypeExpr::Composition(inner) if inner.kind == CompositionKind::AllOf => {
                    self.collect_all_of_properties(inner, visiting, out, seen_wire_names, context)?;
                }
                _ => {
                    return Err(ValidationError::UnsupportedComposition {
                        context: format!("{context}.allOf[{idx}]"),
                        reason: "allOf branch must be a component reference or object schema"
                            .to_owned(),
                    }
                    .into());
                }
            }
        }
        Ok(())
    }

    fn try_lower_open_string_enum(
        comp: &CompositionSchema,
        context: &str,
    ) -> Result<Option<EnumModel>, Error> {
        if comp.kind != CompositionKind::AnyOf || comp.branches.len() < 2 {
            return Ok(None);
        }

        let mut plain_string_count = 0usize;
        let mut enum_values = vec![];
        let mut seen = BTreeSet::new();

        for branch in &comp.branches {
            if branch.nullable || branch.annotations.format.is_some() {
                return Ok(None);
            }
            let TypeExpr::String(string) = &branch.ty else {
                return Ok(None);
            };
            if string.interpretation != StringInterpretation::Plain
                || string.constraints != satay_ir::StringConstraints::default()
            {
                return Ok(None);
            }
            if let Some(values) = &string.enum_values {
                for value in values {
                    if !seen.insert(value.clone()) {
                        return Err(ValidationError::UnsupportedComposition {
                            context: context.to_owned(),
                            reason: format!(
                                "duplicate open string enum value `{value}` across anyOf branches"
                            ),
                        }
                        .into());
                    }
                    enum_values.push(value.clone());
                }
            } else if let Some(const_val) = &string.const_value {
                if !seen.insert(const_val.clone()) {
                    return Err(ValidationError::UnsupportedComposition {
                        context: context.to_owned(),
                        reason: format!(
                            "duplicate open string enum value `{const_val}` across anyOf branches"
                        ),
                    }
                    .into());
                }
                enum_values.push(const_val.clone());
            } else {
                plain_string_count += 1;
            }
        }

        if plain_string_count == 1 && !enum_values.is_empty() {
            Ok(Some(EnumModel {
                values: enum_values,
                open: true,
            }))
        } else {
            Ok(None)
        }
    }

    fn lower_plain_union_branches(
        &mut self,
        comp: &CompositionSchema,
        context: &str,
    ) -> Result<(Vec<TsType>, bool), Error> {
        let mut branches = vec![];
        let mut has_null = false;
        for (idx, branch) in comp.branches.iter().enumerate() {
            if let TypeExpr::Invalid(diag) = &branch.ty {
                return Err(Error::Frontend(diag.clone()));
            }
            if matches!(branch.ty, TypeExpr::Null) {
                has_null = true;
                continue;
            }
            let lowered = self.lower_schema_use(branch, &format!("{context}[{idx}]"))?;
            if let TsType::Nullable(inner) = lowered {
                has_null = true;
                branches.push(*inner);
            } else {
                branches.push(lowered);
            }
        }
        if branches.is_empty() {
            return Err(ValidationError::UnsupportedComposition {
                context: context.to_owned(),
                reason: "union must declare at least one non-null branch".to_owned(),
            }
            .into());
        }
        Ok((branches, has_null))
    }

    fn lower_discriminated_union(
        &self,
        comp: &CompositionSchema,
        discriminator: &satay_ir::Discriminator,
        context: &str,
    ) -> Result<DiscriminatedUnionModel, Error> {
        if comp.branches.is_empty() {
            return Err(ValidationError::InvalidDiscriminator {
                context: context.to_owned(),
                reason: "discriminated union must declare at least one branch".to_owned(),
            }
            .into());
        }

        let explicit_by_target = collect_discriminator_mappings(discriminator, context)?;
        let mut branches = vec![];
        let mut branch_props: Vec<(String, Vec<Property>, bool)> = vec![];
        let mut seen_tags = BTreeSet::new();
        let mut embedded_ts_property: Option<(String, String)> = None;

        for (idx, branch) in comp.branches.iter().enumerate() {
            let branch_ctx = format!("{context}[{idx}]");
            let (target_id, target_def, properties) =
                self.resolve_discriminator_branch(branch, &branch_ctx)?;
            let target_ts_name = self.lookup_name(target_id, context)?;

            let embedded_info = Self::find_embedded_discriminator(
                &properties,
                &target_def.source_name,
                &discriminator.property_name,
                context,
            )?;

            let (tag_value, embedded, literal_tag) = if let Some(info) = embedded_info {
                record_embedded_ts_property(
                    &mut embedded_ts_property,
                    &info.ts_name,
                    &target_def.source_name,
                    &discriminator.property_name,
                    context,
                )?;
                let literal_tag = matches!(info.tag, EmbeddedDiscriminatorTag::Fixed(_));
                let resolved_tag = resolve_embedded_discriminator_tag(
                    info.tag,
                    explicit_by_target.get(&target_id),
                    &discriminator.property_name,
                    &target_def.source_name,
                    context,
                )?;
                (resolved_tag, true, literal_tag)
            } else {
                let tag = explicit_by_target
                    .get(&target_id)
                    .cloned()
                    .unwrap_or_else(|| target_def.source_name.clone());
                (tag, false, true)
            };

            if !seen_tags.insert(tag_value.clone()) {
                return Err(ValidationError::InvalidDiscriminator {
                    context: context.to_owned(),
                    reason: format!("duplicate discriminator value `{tag_value}`"),
                }
                .into());
            }

            branch_props.push((target_def.source_name.clone(), properties, embedded));
            branches.push(DiscriminatedBranch {
                tag_value,
                target_ts_name,
                embedded,
                literal_tag,
            });
        }

        let ts_property = embedded_ts_property.map_or_else(
            || property_ident(&discriminator.property_name),
            |(name, _)| name,
        );
        validate_non_embedded_branches(&branch_props, &ts_property, context)?;

        Ok(DiscriminatedUnionModel {
            wire_property: discriminator.property_name.clone(),
            ts_property,
            branches,
        })
    }

    fn resolve_discriminator_branch(
        &self,
        branch: &SchemaUse,
        branch_ctx: &str,
    ) -> Result<(DefinitionId, &satay_ir::Definition, Vec<Property>), Error> {
        if let TypeExpr::Invalid(diag) = &branch.ty {
            return Err(Error::Frontend(diag.clone()));
        }
        if branch.nullable {
            return Err(ValidationError::InvalidDiscriminator {
                context: branch_ctx.to_owned(),
                reason: "discriminator branch cannot be nullable".to_owned(),
            }
            .into());
        }
        let TypeExpr::Ref(target_id) = branch.ty else {
            return Err(ValidationError::InvalidDiscriminator {
                context: branch_ctx.to_owned(),
                reason: "discriminator branch must be a local component reference".to_owned(),
            }
            .into());
        };
        let target_def =
            self.api
                .definition(target_id)
                .ok_or_else(|| ValidationError::MissingDefinition {
                    context: branch_ctx.to_owned(),
                })?;
        if target_def.schema.nullable {
            return Err(ValidationError::InvalidDiscriminator {
                context: branch_ctx.to_owned(),
                reason: format!(
                    "discriminator branch `{}` cannot be nullable",
                    target_def.source_name
                ),
            }
            .into());
        }
        let Some(properties) =
            self.definition_object_properties(target_id, target_def, branch_ctx)?
        else {
            return Err(ValidationError::InvalidDiscriminator {
                context: branch_ctx.to_owned(),
                reason: format!(
                    "discriminator branch `{}` must be an object schema",
                    target_def.source_name
                ),
            }
            .into());
        };
        Ok((target_id, target_def, properties))
    }

    fn find_embedded_discriminator(
        properties: &[Property],
        source_name: &str,
        wire_property: &str,
        context: &str,
    ) -> Result<Option<EmbeddedDiscriminatorInfo>, Error> {
        let Some(prop) = properties
            .iter()
            .find(|prop| prop.wire_name == wire_property)
        else {
            return Ok(None);
        };

        let ts_name = match &prop.policy {
            PropertyPolicy::Included {
                identifier: Some(words),
                ..
            } => property_ident_from_words(words),
            PropertyPolicy::Included {
                identifier: None, ..
            } => property_ident(&prop.wire_name),
            PropertyPolicy::Ignored => {
                return Err(ValidationError::InvalidDiscriminator {
                    context: context.to_owned(),
                    reason: format!(
                        "discriminator property `{wire_property}` on `{source_name}` cannot be ignored"
                    ),
                }
                .into());
            }
        };

        if prop.value.nullable {
            return Err(ValidationError::InvalidDiscriminator {
                context: context.to_owned(),
                reason: format!(
                    "discriminator property `{wire_property}` on `{source_name}` cannot be nullable"
                ),
            }
            .into());
        }

        let tag = match &prop.value.ty {
            TypeExpr::String(s) => {
                if let Some(const_val) = &s.const_value {
                    EmbeddedDiscriminatorTag::Fixed(const_val.clone())
                } else if let Some(values) = &s.enum_values {
                    let deduped = dedup_preserve_order(values);
                    if deduped.len() == 1 {
                        EmbeddedDiscriminatorTag::Fixed(deduped[0].clone())
                    } else if deduped.is_empty() {
                        return Err(ValidationError::InvalidDiscriminator {
                            context: context.to_owned(),
                            reason: format!(
                                "discriminator property `{wire_property}` on `{source_name}` has an empty enum"
                            ),
                        }
                        .into());
                    } else {
                        EmbeddedDiscriminatorTag::Enum(deduped)
                    }
                } else {
                    EmbeddedDiscriminatorTag::PlainString
                }
            }
            _ => {
                return Err(ValidationError::InvalidDiscriminator {
                    context: context.to_owned(),
                    reason: format!(
                        "discriminator property `{wire_property}` on `{source_name}` must be a string"
                    ),
                }
                .into());
            }
        };

        Ok(Some(EmbeddedDiscriminatorInfo { ts_name, tag }))
    }

    fn is_object_definition(&self, id: DefinitionId) -> bool {
        self.api
            .definition(id)
            .is_some_and(|def| match &def.schema.ty {
                TypeExpr::Object(obj) => !obj.properties.is_empty(),
                TypeExpr::Composition(comp) => comp.kind == CompositionKind::AllOf,
                _ => false,
            })
    }

    fn lookup_name(&self, id: DefinitionId, context: &str) -> Result<String, ValidationError> {
        self.names
            .get(&id)
            .cloned()
            .ok_or_else(|| ValidationError::MissingDefinition {
                context: context.to_owned(),
            })
    }
}

/// Finds all definitions that participate in a reference cycle.
fn find_recursive_definitions(api: &satay_ir::Api) -> BTreeSet<DefinitionId> {
    let mut adj: BTreeMap<DefinitionId, Vec<DefinitionId>> = BTreeMap::new();
    for (id, def) in api.definitions() {
        let mut refs = vec![];
        collect_refs(&def.schema, &mut refs);
        adj.insert(id, refs);
    }

    let mut recursive = BTreeSet::new();
    for (start, _) in api.definitions() {
        let mut visited = BTreeSet::new();
        let mut stack = adj.get(&start).cloned().unwrap_or_default();
        while let Some(node) = stack.pop() {
            if node == start {
                recursive.insert(start);
                break;
            }
            if visited.insert(node)
                && let Some(nexts) = adj.get(&node)
            {
                stack.extend(nexts.iter().copied());
            }
        }
    }
    recursive
}

fn collect_refs(schema: &SchemaUse, out: &mut Vec<DefinitionId>) {
    match &schema.ty {
        TypeExpr::Ref(id) => out.push(*id),
        TypeExpr::Array(arr) => collect_refs(&arr.items, out),
        TypeExpr::Object(obj) => {
            for prop in &obj.properties {
                collect_refs(&prop.value, out);
            }
            if let AdditionalProperties::Schema(extra) = &obj.additional_properties {
                collect_refs(extra, out);
            }
        }
        TypeExpr::Composition(comp) => {
            for branch in &comp.branches {
                collect_refs(branch, out);
            }
        }
        TypeExpr::String(s) => {
            if let StringInterpretation::Coordinates(coords) = &s.interpretation {
                out.push(coords.target());
            }
        }
        _ => {}
    }
}

struct EmbeddedDiscriminatorInfo {
    ts_name: String,
    tag: EmbeddedDiscriminatorTag,
}

enum EmbeddedDiscriminatorTag {
    Fixed(String),
    Enum(Vec<String>),
    PlainString,
}

fn dedup_preserve_order(values: &[String]) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::with_capacity(values.len());
    for value in values {
        if seen.insert(value.as_str()) {
            out.push(value.clone());
        }
    }
    out
}

fn lower_string_scalar(scalar: StringScalar) -> ParsedStringKind {
    match scalar {
        StringScalar::U8
        | StringScalar::U16
        | StringScalar::U32
        | StringScalar::U64
        | StringScalar::I8
        | StringScalar::I16
        | StringScalar::I32
        | StringScalar::I64 => ParsedStringKind::Integer(satay_ir::NumericConstraints::default()),
        StringScalar::F32 | StringScalar::F64 => {
            ParsedStringKind::Number(satay_ir::NumericConstraints::default())
        }
        StringScalar::Bool => ParsedStringKind::Bool,
        StringScalar::Date => ParsedStringKind::Date,
        StringScalar::NaiveDatetime => ParsedStringKind::NaiveDatetime,
        StringScalar::OffsetDatetime => ParsedStringKind::OffsetDatetime,
        StringScalar::Time => ParsedStringKind::Time,
    }
}

fn push_all_of_object_properties(
    obj: &ObjectSchema,
    out: &mut Vec<Property>,
    seen_wire_names: &mut BTreeSet<String>,
    context: &str,
) -> Result<(), Error> {
    if let AdditionalProperties::Schema(extra) = &obj.additional_properties
        && let TypeExpr::Invalid(diag) = &extra.ty
    {
        return Err(Error::Frontend(diag.clone()));
    }
    for prop in &obj.properties {
        if !seen_wire_names.insert(prop.wire_name.clone()) {
            return Err(ValidationError::DuplicateAllOfProperty {
                context: context.to_owned(),
                property: prop.wire_name.clone(),
            }
            .into());
        }
        out.push(prop.clone());
    }
    Ok(())
}

fn collect_discriminator_mappings(
    discriminator: &satay_ir::Discriminator,
    context: &str,
) -> Result<BTreeMap<DefinitionId, String>, Error> {
    let mut explicit_by_target: BTreeMap<DefinitionId, String> = BTreeMap::new();
    for mapping in &discriminator.mappings {
        if explicit_by_target
            .insert(mapping.target, mapping.wire_value.clone())
            .is_some()
        {
            return Err(ValidationError::InvalidDiscriminator {
                context: context.to_owned(),
                reason: format!(
                    "multiple discriminator mappings target the same branch `{}`",
                    mapping.wire_value
                ),
            }
            .into());
        }
    }
    Ok(explicit_by_target)
}

fn record_embedded_ts_property(
    embedded_ts_property: &mut Option<(String, String)>,
    ts_name: &str,
    source_name: &str,
    wire_property: &str,
    context: &str,
) -> Result<(), Error> {
    if let Some((prev_ts_name, prev_source)) = embedded_ts_property {
        if prev_ts_name != ts_name {
            return Err(ValidationError::InvalidDiscriminator {
                context: context.to_owned(),
                reason: format!(
                    "embedded discriminator property `{wire_property}` maps to conflicting TypeScript names `{prev_ts_name}` (on `{prev_source}`) and `{ts_name}` (on `{source_name}`)"
                ),
            }
            .into());
        }
    } else {
        *embedded_ts_property = Some((ts_name.to_owned(), source_name.to_owned()));
    }
    Ok(())
}

fn resolve_embedded_discriminator_tag(
    tag: EmbeddedDiscriminatorTag,
    explicit: Option<&String>,
    wire_property: &str,
    source_name: &str,
    context: &str,
) -> Result<String, Error> {
    match tag {
        EmbeddedDiscriminatorTag::Fixed(embedded_tag) => {
            if let Some(mapped) = explicit
                && mapped != &embedded_tag
            {
                return Err(ValidationError::InvalidDiscriminator {
                    context: context.to_owned(),
                    reason: format!(
                        "mapping `{mapped}` disagrees with embedded discriminator value `{embedded_tag}` on `{source_name}`"
                    ),
                }
                .into());
            }
            Ok(embedded_tag)
        }
        EmbeddedDiscriminatorTag::Enum(allowed) => {
            let Some(mapped) = explicit else {
                return Err(ValidationError::InvalidDiscriminator {
                    context: context.to_owned(),
                    reason: format!(
                        "discriminator property `{wire_property}` on `{source_name}` must be a string const, singleton enum, or have an explicit discriminator mapping"
                    ),
                }
                .into());
            };
            if !allowed.contains(mapped) {
                return Err(ValidationError::InvalidDiscriminator {
                    context: context.to_owned(),
                    reason: format!(
                        "mapping `{mapped}` is not allowed by embedded discriminator enum on `{source_name}`"
                    ),
                }
                .into());
            }
            Ok(mapped.clone())
        }
        EmbeddedDiscriminatorTag::PlainString => {
            let Some(mapped) = explicit else {
                return Err(ValidationError::InvalidDiscriminator {
                    context: context.to_owned(),
                    reason: format!(
                        "discriminator property `{wire_property}` on `{source_name}` must be a string const, singleton enum, or have an explicit discriminator mapping"
                    ),
                }
                .into());
            };
            Ok(mapped.clone())
        }
    }
}

fn validate_non_embedded_branches(
    branch_props: &[(String, Vec<Property>, bool)],
    ts_property: &str,
    context: &str,
) -> Result<(), Error> {
    for (source_name, properties, embedded) in branch_props {
        if *embedded {
            continue;
        }
        for prop in properties {
            let prop_ts_name = match &prop.policy {
                PropertyPolicy::Ignored => continue,
                PropertyPolicy::Included {
                    identifier: Some(words),
                    ..
                } => property_ident_from_words(words),
                PropertyPolicy::Included {
                    identifier: None, ..
                } => property_ident(&prop.wire_name),
            };
            if prop_ts_name == ts_property {
                return Err(ValidationError::InvalidDiscriminator {
                    context: context.to_owned(),
                    reason: format!(
                        "non-embedded branch `{source_name}` property `{}` collides with discriminator TypeScript property `{ts_property}`",
                        prop.wire_name
                    ),
                }
                .into());
            }
        }
    }
    Ok(())
}
