use crate::error::CapabilityError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Typed parameter kinds. `Path` values are additionally constrained to
/// relative, traversal-free paths.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "type", content = "values")]
pub enum ParamType {
    String,
    Integer,
    Boolean,
    Enum(Vec<String>),
    Path,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[serde(deny_unknown_fields)]
pub struct ParamSchema {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: ParamType,
    pub required: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<ParamValue>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "type", content = "value")]
pub enum ParamValue {
    String(String),
    Integer(i64),
    Boolean(bool),
}

pub type TypedParams = BTreeMap<String, ParamValue>;

fn valid_path(value: &str) -> bool {
    !value.is_empty()
        && !value.starts_with('/')
        && !value.contains('\\')
        && !value.contains(':')
        && !value.starts_with('~')
        && !value.split('/').any(|seg| seg == "..")
}

fn value_matches(kind: &ParamType, value: &ParamValue) -> bool {
    match (kind, value) {
        (ParamType::String, ParamValue::String(_)) => true,
        (ParamType::Integer, ParamValue::Integer(_)) => true,
        (ParamType::Boolean, ParamValue::Boolean(_)) => true,
        (ParamType::Enum(options), ParamValue::String(s)) => options.iter().any(|o| o == s),
        (ParamType::Path, ParamValue::String(s)) => valid_path(s),
        _ => false,
    }
}

/// Validate raw arguments against a schema. Unknown arguments are denied,
/// missing required arguments are denied, defaults are filled in.
pub fn validate_params(
    schema: &[ParamSchema],
    args: &TypedParams,
) -> Result<TypedParams, CapabilityError> {
    let mut out = TypedParams::new();
    for param in schema {
        match args.get(&param.name) {
            Some(value) => {
                if !value_matches(&param.kind, value) {
                    return Err(CapabilityError::InvalidParams(format!(
                        "{}: expected {:?}, got {:?}",
                        param.name, param.kind, value
                    )));
                }
                out.insert(param.name.clone(), value.clone());
            }
            None => match (&param.default, param.required) {
                (Some(default), _) => {
                    if !value_matches(&param.kind, default) {
                        return Err(CapabilityError::InvalidParams(format!(
                            "{}: invalid default in schema",
                            param.name
                        )));
                    }
                    out.insert(param.name.clone(), default.clone());
                }
                (None, true) => {
                    return Err(CapabilityError::InvalidParams(format!(
                        "{}: required",
                        param.name
                    )))
                }
                (None, false) => {}
            },
        }
    }
    for key in args.keys() {
        if !schema.iter().any(|p| &p.name == key) {
            return Err(CapabilityError::InvalidParams(format!(
                "{key}: unknown argument"
            )));
        }
    }
    Ok(out)
}

pub fn param_str<'a>(params: &'a TypedParams, name: &str) -> Option<&'a str> {
    match params.get(name) {
        Some(ParamValue::String(s)) => Some(s),
        _ => None,
    }
}

pub fn param_i64(params: &TypedParams, name: &str) -> Option<i64> {
    match params.get(name) {
        Some(ParamValue::Integer(i)) => Some(*i),
        _ => None,
    }
}

pub fn param_bool(params: &TypedParams, name: &str) -> Option<bool> {
    match params.get(name) {
        Some(ParamValue::Boolean(b)) => Some(*b),
        _ => None,
    }
}
