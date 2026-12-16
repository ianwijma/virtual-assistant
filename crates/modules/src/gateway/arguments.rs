//! Check 1: the arguments of a call against the tool's parameters.
//!
//! What a person approves is what runs. So a call is refused before it asks
//! when an argument is unknown, of the wrong type or out of range, and a
//! missing argument with a default gets that default written in: the approval
//! then shows the value the tool will really use.

use serde_json::{Map, Value};

/// The arguments as the tool will use them, or why they are refused, in one line.
///
/// It reads the parts of a JSON schema the tools use: `type` (one name or a
/// list), `properties`, `additionalProperties`, `required`, `default`,
/// `enum`, `minimum`, `maximum` and `items`. A schema without `type` or
/// `properties`, such as `{}`, accepts any value. An object with
/// `properties` is closed unless `additionalProperties` opens it. A null for
/// an argument that is not required, and does not take null, counts as left
/// out. A whole number such as `10.0` counts as an integer, and a text that
/// differs from an allowed value only in case gets the allowed spelling.
pub(super) fn checked_arguments(schema: &Value, arguments: &Value) -> Result<Value, String> {
    // A model that gives no arguments at all gives an empty object.
    let arguments = match arguments {
        Value::Null if schema["type"] == "object" => Value::Object(Map::new()),
        other => other.clone(),
    };
    checked_value(schema, arguments, "the arguments")
}

fn checked_value(schema: &Value, value: Value, name: &str) -> Result<Value, String> {
    let kinds = schema_types(schema);
    let value = whole_number_as_integer(&kinds, value);
    if !kinds.is_empty() && !kinds.iter().any(|kind| has_type(&value, kind)) {
        return Err(format!("{name} must be of the type {}", kinds.join(" or ")));
    }
    let value = match schema["enum"].as_array() {
        Some(allowed) if !allowed.contains(&value) => allowed_spelling(allowed, &value)
            .ok_or_else(|| {
                let spellings = allowed
                    .iter()
                    .map(Value::to_string)
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("{name} is not one of the allowed values: {spellings}")
            })?,
        _ => value,
    };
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
    // Closed unless the schema opens it with `additionalProperties`, so a
    // built-in tool never runs with an argument nobody approved.
    let extra = &schema["additionalProperties"];
    let open = extra == &Value::Bool(true) || extra.is_object();
    if !open && let Some(unknown) = values.keys().find(|key| !properties.contains_key(*key)) {
        return Err(format!("`{unknown}` in {name} is not known to this tool"));
    }
    let required = schema["required"].as_array().cloned().unwrap_or_default();
    // A model may give null for an argument it leaves out: it is left out,
    // unless the argument takes null as a value of its own.
    values.retain(|key, value| {
        !value.is_null()
            || required.iter().any(|needed| needed == key.as_str())
            || properties
                .get(key)
                .is_some_and(|property| schema_types(property).contains(&"null"))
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
        // An extra argument of an open object follows its schema, if any.
        static ANY: Value = Value::Null;
        let property = properties
            .get(&key)
            .unwrap_or(if extra.is_object() { extra } else { &ANY });
        let value = checked_value(property, value, &format!("the argument `{key}`"))?;
        checked.insert(key, value);
    }
    Ok(checked)
}

/// The types a schema allows: one name or a list such as `["string", "null"]`.
fn schema_types(schema: &Value) -> Vec<&str> {
    match &schema["type"] {
        Value::String(kind) => vec![kind.as_str()],
        Value::Array(kinds) => kinds.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    }
}

/// A whole number written with a decimal point, such as `10.0`, as the
/// integer it is, where only an integer and not any number is allowed.
fn whole_number_as_integer(kinds: &[&str], value: Value) -> Value {
    if !kinds.contains(&"integer") || kinds.contains(&"number") {
        return value;
    }
    match value.as_f64() {
        Some(number)
            if !(value.is_i64() || value.is_u64())
                && number.fract() == 0.0
                && number.abs() <= 9_007_199_254_740_992.0 =>
        {
            #[allow(clippy::cast_possible_truncation)]
            Value::from(number as i64)
        }
        _ => value,
    }
}

/// The allowed spelling of a text that differs from it only in case, as
/// "mon" for "Mon".
fn allowed_spelling(allowed: &[Value], value: &Value) -> Option<Value> {
    let text = value.as_str()?;
    allowed
        .iter()
        .find(|spelling| {
            spelling
                .as_str()
                .is_some_and(|spelling| spelling.eq_ignore_ascii_case(text))
        })
        .cloned()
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
