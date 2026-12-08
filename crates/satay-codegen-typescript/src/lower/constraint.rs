//! Validation and normalization of schema constraints for TypeScript / Zod v4.

use satay_ir::{ArrayConstraints, NumericConstraints, StringConstraints};

use crate::error::ValidationError;

/// Validates string constraints.
pub(crate) fn validate_string_constraints(
    constraints: &StringConstraints,
    context: &str,
) -> Result<StringConstraints, ValidationError> {
    if let (Some(min), Some(max)) = (constraints.min_length, constraints.max_length)
        && min > max
    {
        return Err(ValidationError::InvalidConstraint {
            context: context.to_owned(),
            reason: format!("minLength ({min}) is greater than maxLength ({max})"),
        });
    }
    Ok(constraints.clone())
}

/// Validates numeric constraints (for integer or floating-point numbers).
pub(crate) fn validate_numeric_constraints(
    constraints: &NumericConstraints,
    is_integer: bool,
    context: &str,
) -> Result<NumericConstraints, ValidationError> {
    if let Some(declared) = &constraints.declared
        && declared.multiple_of.is_some()
    {
        return Err(ValidationError::InvalidConstraint {
            context: context.to_owned(),
            reason: "numeric `multipleOf` is not supported yet".to_owned(),
        });
    }

    if let (Some(min), Some(max)) = (&constraints.minimum, &constraints.maximum) {
        let min_val = min.value.as_f64();
        let max_val = max.value.as_f64();
        if let (Some(lo), Some(hi)) = (min_val, max_val) {
            let empty_range = if min.exclusive || max.exclusive {
                lo >= hi || (is_integer && min.exclusive && max.exclusive && (lo + 1.0) >= hi)
            } else {
                lo > hi
            };
            if empty_range {
                return Err(ValidationError::InvalidConstraint {
                    context: context.to_owned(),
                    reason: format!("numeric range [{lo}, {hi}] is empty"),
                });
            }
        }
    }

    Ok(constraints.clone())
}

/// Validates array length constraints.
pub(crate) fn validate_array_constraints(
    constraints: &ArrayConstraints,
    context: &str,
) -> Result<ArrayConstraints, ValidationError> {
    if constraints.unique_items {
        return Err(ValidationError::InvalidConstraint {
            context: context.to_owned(),
            reason: "array `uniqueItems` is not supported yet".to_owned(),
        });
    }
    if let (Some(min), Some(max)) = (constraints.min_items, constraints.max_items)
        && min > max
    {
        return Err(ValidationError::InvalidConstraint {
            context: context.to_owned(),
            reason: format!("minItems ({min}) is greater than maxItems ({max})"),
        });
    }
    Ok(constraints.clone())
}
