//! Check 1: the arguments of a call against the tool's parameters.
//!
//! What a person approves is what runs. So a call is refused before it asks
//! when an argument is unknown, of the wrong type or out of range, and a
//! missing argument with a default gets that default written in: the approval
//! then shows the value the tool will really use.

use serde_json::{Map, Value};

/// The arguments as the tool will use them, or why they are refused, in one line.
///
/// It reads the parts of a JSON schema the tools use: `type`, `properties`,
/// `required`, `default`, `enum`, `minimum`, `maximum` and `items`. A schema
/// without `type` or `properties`, such as `{}`, accepts any value. A null for
/// an argument that is not required counts as left out.
pub(super) fn checked_arguments(schema: &Value, arguments: &Value) -> Result<Value, String> {
    // A model that gives no arguments at all gives an empty object.
    let arguments = match arguments {
        Value::Null if schema["type"] == "object" => Value::Object(Map::new()),
        other => other.clone(),
    };
    checked_value(schema, arguments, "the arguments")
}

fn checked_value(schema: &Value, value: Value, name: &str) -> Result<Value, String> {
    if let Some(kind) = schema["type"].as_str()
        && !has_type(&value, kind)
    {
        return Err(format!("{name} must be of the type {kind}"));
    }
    if let Some(allowed) = schema["enum"].as_array()
        && !allowed.contains(&value)
    {
        return Err(format!("{name} is not one of the allowed values"));
    }
    if let Some(number) = value.as_f64() {
        if let Some(minimum) = schema["minimum"].as_f64()
            && number < minimum
        {
            return Err(format!("{name} must be at least {minimum}"));
        }
        if let Some(maximum) = schema["maximum"].as_f64()
            && number > maximum
        {
            return Err(format!("{name} must be at most {maximum}"));
        }
    }
    match value {
        Value::Object(values) if schema["properties"].is_object() => {
            checked_object(schema, values, name).map(Value::Object)
        }
        Value::Array(items) if schema["items"].is_object() => items
            .into_iter()
            .enumerate()
            .map(|(index, item)| {
                checked_value(&schema["items"], item, &format!("{name}[{}]", index + 1))
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Value::Array),
        other => Ok(other),
    }
}

fn checked_object(
    schema: &Value,
    mut values: Map<String, Value>,
    name: &str,
) -> Result<Map<String, Value>, String> {
    let properties = schema["properties"]
        .as_object()
        .cloned()
        .unwrap_or_default();
    if let Some(unknown) = values.keys().find(|key| !properties.contains_key(*key)) {
        return Err(format!("`{unknown}` in {name} is not known to this tool"));
    }
    let required = schema["required"].as_array().cloned().unwrap_or_default();
    // A model may give null for an argument it leaves out: it is left out.
    values.retain(|key, value| {
        !value.is_null() || required.iter().any(|needed| needed == key.as_str())
    });
    for (key, property) in &properties {
        if values.contains_key(key) {
            continue;
        }
        if let Some(default) = property.get("default") {
            values.insert(key.clone(), default.clone());
        } else if required.iter().any(|needed| needed == key) {
            return Err(format!("the argument `{key}` is missing"));
        }
    }
    let mut checked = Map::new();
    for (key, value) in values {
        let property = &properties[&key];
        let value = checked_value(property, value, &format!("the argument `{key}`"))?;
        checked.insert(key, value);
    }
    Ok(checked)
}

fn has_type(value: &Value, kind: &str) -> bool {
    match kind {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "boolean" => value.is_boolean(),
        "null" => value.is_null(),
        "number" => value.is_number(),
        "integer" => value.is_i64() || value.is_u64(),
        _ => true,
    }
}
