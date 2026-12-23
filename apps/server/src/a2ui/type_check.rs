//! A component's values against its schema in the catalogue.
//!
//! The compiler checks names and required properties, not types. This walks the
//! components from `root`, so that a value bound inside a list's template is
//! read from each entry of the list.

use std::cell::Cell;
use std::collections::{BTreeSet, HashMap, HashSet};

use a2ui_express::schema::{Catalog, SymbolKind};
use serde_json::{Map, Value};

use super::address_check;
use super::catalogue::Catalogues;

/// How much a card may draw: each component and each value inside its lists and
/// objects (options, tabs), every reuse and every entry of a list counted. A
/// list of a hundred rows of a dozen components with a few values each, far
/// more than a card in a chat holds, stays below it.
const DRAWN_LIMIT: u64 = 10_000;

/// A component's own count: itself and what its lists and objects hold.
fn weight(component: &Value) -> u64 {
    fn held(value: &Value) -> u64 {
        match value {
            Value::Array(list) => list.iter().map(|entry| 1 + held(entry)).sum(),
            Value::Object(map) => map.values().map(|entry| 1 + held(entry)).sum(),
            _ => 0,
        }
    }
    let properties = component.as_object().into_iter().flatten();
    1 + properties.map(|(_, value)| held(value)).sum::<u64>()
}

/// Every keyword the checker understands, those that only annotate included. A
/// test fails when a catalogue file holds another.
#[cfg(test)]
pub(super) const KNOWN_KEYWORDS: &[&str] = &[
    "$ref",
    "additionalProperties",
    "allOf",
    "anyOf",
    "const",
    "default",
    "description",
    "discriminator",
    "enum",
    "format",
    "if",
    "items",
    "maxItems",
    "maximum",
    "minItems",
    "minimum",
    "not",
    "oneOf",
    "properties",
    "required",
    "requiresUserActivation",
    "returnType",
    "then",
    "title",
    "type",
    "unevaluatedProperties",
];

/// What the walk learned besides the types.
#[derive(Default)]
pub(super) struct CheckedComponents {
    pub(super) action_names: BTreeSet<String>,
    pub(super) uses_addresses: bool,
}

/// The data a component is drawn with.
#[derive(Clone, Copy)]
pub(super) struct Data<'a> {
    /// The whole data model.
    pub(super) model: &'a Value,
    /// Where a relative path starts: an entry of a list, or the whole model.
    pub(super) entry: Option<&'a Value>,
}

impl<'a> Data<'a> {
    /// The first value at a binding's path, when there is one.
    pub(super) fn first_value(&self, path: &str) -> Option<&'a Value> {
        if path.starts_with('/') {
            self.model.pointer(path.trim_end_matches('/'))
        } else if path.is_empty() {
            self.entry
        } else {
            self.entry?.pointer(&format!("/{path}"))
        }
    }
}

/// A component another one names, and the list its template is drawn for.
type Child = (String, Option<String>);

/// A component with the list entry it is drawn for, or the list itself.
type Drawing<'a> = (&'a str, Option<*const Value>);

/// Check every component, and collect the names of the card's actions.
pub(super) fn check_components(
    catalogues: &Catalogues,
    components: &Map<String, Value>,
    data_model: &Value,
) -> Result<CheckedComponents, String> {
    let mut walk = Walk {
        catalogues,
        components,
        data_model,
        checked: CheckedComponents::default(),
        drawn: HashMap::new(),
        drawn_lists: HashMap::new(),
        read: 0,
        open: HashSet::new(),
    };
    address_check::check_data(data_model, &mut walk.checked)?;
    walk.draw("root", Some(data_model))?;
    // What `root` does not lead to is sent too, so it is checked too.
    let reached: HashSet<&str> = walk.drawn.keys().map(|(id, _)| *id).collect();
    for id in components.keys() {
        if !reached.contains(id.as_str()) {
            walk.draw(id, Some(data_model))?;
        }
    }
    Ok(walk.checked)
}

/// The components as a device draws them: one that is named twice, or repeated
/// for the entries of a list, is drawn each time. Each is checked and counted
/// once for the data it is drawn with, and the counts are added up, so the
/// work does not multiply as the drawing does.
struct Walk<'a> {
    catalogues: &'a Catalogues,
    components: &'a Map<String, Value>,
    data_model: &'a Value,
    checked: CheckedComponents,
    /// How many components one component draws, itself included.
    drawn: HashMap<Drawing<'a>, u64>,
    /// How many a template draws over a whole list.
    drawn_lists: HashMap<Drawing<'a>, u64>,
    /// What was read so far: the work the server itself does.
    read: u64,
    /// The components being drawn, to stop at one that holds itself.
    open: HashSet<&'a str>,
}

impl<'a> Walk<'a> {
    fn draw(&mut self, id: &str, entry: Option<&'a Value>) -> Result<u64, String> {
        let Some((id, component)) = self.components.get_key_value(id) else {
            return Err(format!("Component '{id}' is named and not there."));
        };
        let id = id.as_str();
        let drawing = (id, entry.map(std::ptr::from_ref));
        if let Some(count) = self.drawn.get(&drawing) {
            return Ok(*count);
        }
        // Everything read is drawn, so reading this much is too much. Stopped
        // before the component is checked, which bounds the server's own work.
        let own = weight(component);
        self.read = self.read.saturating_add(own);
        if self.read > DRAWN_LIMIT {
            return Err(too_many_drawn());
        }
        if !self.open.insert(id) {
            return Err(format!("Component '{id}' is inside itself."));
        }
        let data = Data {
            model: self.data_model,
            entry,
        };
        let mut children = Vec::new();
        let room = DRAWN_LIMIT - self.read;
        let bound = check_component(self.catalogues, id, component, data, room, &mut children)?;
        self.read = self.read.saturating_add(bound);
        if self.read > DRAWN_LIMIT {
            return Err(too_many_drawn());
        }
        address_check::check_component(component, data, &mut self.checked)?;
        if let Some(name) = component["action"]["event"]["name"].as_str() {
            self.checked.action_names.insert(name.to_string());
        }
        let mut count = own.saturating_add(bound);
        for (child, template) in children {
            let below = match template {
                None => self.draw(&child, entry)?,
                Some(path) => match data.first_value(&path) {
                    Some(list @ Value::Array(entries)) => self.draw_list(&child, list, entries)?,
                    // Nothing to draw yet: only the literal values are read.
                    None => self.draw(&child, None)?,
                    Some(_) => {
                        return Err(format!(
                            "Component '{id}' draws a list from a value that is not a list."
                        ));
                    }
                },
            };
            count = count.saturating_add(below);
            if count > DRAWN_LIMIT {
                return Err(too_many_drawn());
            }
        }
        self.open.remove(id);
        self.drawn.insert(drawing, count);
        Ok(count)
    }

    fn draw_list(
        &mut self,
        id: &str,
        list: &'a Value,
        entries: &'a [Value],
    ) -> Result<u64, String> {
        // An empty list draws nothing, and its template is still checked.
        if entries.is_empty() {
            self.draw(id, None)?;
            return Ok(0);
        }
        let Some((key, _)) = self.components.get_key_value(id) else {
            return Err(format!("Component '{id}' is named and not there."));
        };
        let drawing = (key.as_str(), Some(std::ptr::from_ref(list)));
        if let Some(count) = self.drawn_lists.get(&drawing) {
            return Ok(*count);
        }
        let mut count = 0u64;
        for entry in entries {
            count = count.saturating_add(self.draw(id, Some(entry))?);
            if count > DRAWN_LIMIT {
                return Err(too_many_drawn());
            }
        }
        self.drawn_lists.insert(drawing, count);
        Ok(count)
    }
}

fn too_many_drawn() -> String {
    format!("The card draws too many components and values: {DRAWN_LIMIT} at most. Show less.")
}

fn check_component(
    catalogues: &Catalogues,
    id: &str,
    component: &Value,
    data: Data<'_>,
    room: u64,
    children: &mut Vec<Child>,
) -> Result<u64, String> {
    let name = component["component"].as_str().unwrap_or_default();
    let set = catalogues.compiler.catalogs();
    let catalog = match component["@catalogId"].as_str() {
        Some(catalog_id) => set.get(catalog_id),
        None => set
            .catalogs()
            .iter()
            .find(|catalog| catalog.component(name).is_some()),
    };
    let found = catalog.and_then(|catalog| Some((catalog, catalog.component(name)?)));
    let Some((catalog, declared)) = found else {
        return Err(format!("Component '{name}' is not defined."));
    };
    let checker = Checker {
        catalogues,
        data,
        room,
        bound: Cell::new(0),
    };
    checker
        .check(
            component,
            declared.schema(),
            Document::Catalogue(catalog),
            children,
        )
        .map_err(|mistake| format!("Component '{id}' ({name}): {mistake}"))?;
    Ok(checker.bound.get())
}

/// A value and the values inside it, counted no further than `limit`.
fn size(value: &Value, limit: u64) -> u64 {
    let mut counted = 1;
    let held: Box<dyn Iterator<Item = &Value>> = match value {
        Value::Array(list) => Box::new(list.iter()),
        Value::Object(map) => Box::new(map.values()),
        _ => return counted,
    };
    for entry in held {
        if counted > limit {
            break;
        }
        counted += size(entry, limit - counted.min(limit));
    }
    counted
}

/// The document a `#/...` reference points into.
#[derive(Clone, Copy)]
enum Document<'a> {
    Catalogue(&'a Catalog),
    CommonTypes(&'a Catalog),
}

impl<'a> Document<'a> {
    fn catalog(self) -> &'a Catalog {
        match self {
            Document::Catalogue(catalog) | Document::CommonTypes(catalog) => catalog,
        }
    }

    /// The schema a reference names, the document it is in, and its own name.
    fn resolve<'r>(self, reference: &'r str) -> Option<(&'a Value, Document<'a>, &'r str)> {
        let (file, pointer) = reference.split_once('#')?;
        let document = match file {
            "" => self,
            file if file.ends_with("common_types.json") => Document::CommonTypes(self.catalog()),
            _ => return None,
        };
        let root = match document {
            Document::Catalogue(catalog) => catalog.document(),
            Document::CommonTypes(catalog) => catalog.common_types(),
        };
        let name = pointer.rsplit('/').next()?;
        Some((root.pointer(pointer)?, document, name))
    }
}

/// The path of a binding: a map that holds `@path` and nothing else.
pub(super) fn binding_path(value: &Value) -> Option<&str> {
    let map = value.as_object()?;
    (map.len() == 1).then(|| map.get("@path")?.as_str())?
}

struct Checker<'a> {
    catalogues: &'a Catalogues,
    data: Data<'a>,
    /// How much of the card's count is left for bound values.
    room: u64,
    /// The size of the bound values checked so far.
    bound: Cell<u64>,
}

impl Checker<'_> {
    fn check(
        &self,
        value: &Value,
        schema: &Value,
        document: Document<'_>,
        children: &mut Vec<Child>,
    ) -> Result<(), String> {
        let Some(schema) = schema.as_object() else {
            return Ok(());
        };
        if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
            self.check_reference(value, reference, document, children)?;
        }
        if let Some(kinds) = schema.get("type") {
            let allowed: Vec<&str> = match kinds {
                Value::String(kind) => vec![kind],
                Value::Array(kinds) => kinds.iter().filter_map(Value::as_str).collect(),
                _ => Vec::new(),
            };
            if !allowed.iter().any(|kind| has_type(value, kind)) {
                return Err(format!(
                    "a value must be of the type {}",
                    allowed.join(" or ")
                ));
            }
        }
        if let Some(expected) = schema.get("const")
            && expected != value
        {
            return Err(format!("a value must be {expected}"));
        }
        if let Some(allowed) = schema.get("enum").and_then(Value::as_array)
            && !allowed.contains(value)
        {
            let allowed: Vec<String> = allowed.iter().map(Value::to_string).collect();
            return Err(format!("a value must be one of {}", allowed.join(", ")));
        }
        if let Some(number) = value.as_f64() {
            if let Some(minimum) = schema.get("minimum").and_then(Value::as_f64)
                && number < minimum
            {
                return Err(format!("a number must be at least {minimum}"));
            }
            if let Some(maximum) = schema.get("maximum").and_then(Value::as_f64)
                && number > maximum
            {
                return Err(format!("a number must be at most {maximum}"));
            }
        }
        if let Some(list) = value.as_array() {
            if let Some(least) = schema.get("minItems").and_then(Value::as_u64)
                && (list.len() as u64) < least
            {
                return Err(format!("a list must hold at least {least}"));
            }
            if let Some(most) = schema.get("maxItems").and_then(Value::as_u64)
                && (list.len() as u64) > most
            {
                return Err(format!("a list must hold at most {most} here"));
            }
            if let Some(entry_schema) = schema.get("items") {
                for entry in list {
                    self.check(entry, entry_schema, document, children)?;
                }
            }
        }
        if let Some(map) = value.as_object() {
            self.check_map(map, schema, document, children)?;
        }
        if let Some(all) = schema.get("allOf").and_then(Value::as_array) {
            for branch in all {
                self.check(value, branch, document, children)?;
            }
        }
        // `oneOf` is read as `anyOf`: the branches of a date differ only in a
        // `format`, which is not checked, so all of them hold.
        for keyword in ["anyOf", "oneOf"] {
            if let Some(branches) = schema.get(keyword).and_then(Value::as_array) {
                self.check_any(value, branches, document, children)?;
            }
        }
        if let Some(refused) = schema.get("not")
            && self
                .check(value, refused, document, &mut Vec::new())
                .is_ok()
        {
            return Err("a value is not allowed here".to_string());
        }
        if let (Some(condition), Some(then)) = (schema.get("if"), schema.get("then"))
            && self
                .check(value, condition, document, &mut Vec::new())
                .is_ok()
        {
            self.check(value, then, document, children)?;
        }
        Ok(())
    }

    fn check_reference(
        &self,
        value: &Value,
        reference: &str,
        document: Document<'_>,
        children: &mut Vec<Child>,
    ) -> Result<(), String> {
        // A function call is checked against the function it names, which the
        // common types leave to `catalog.json`.
        if reference.ends_with("/FunctionCall") {
            return self.check_call(value, document.catalog(), children);
        }
        let Some((schema, target, name)) = document.resolve(reference) else {
            return Err("the catalogue holds a reference that leads nowhere".to_string());
        };
        self.check(value, schema, target, children)?;
        match (name, value) {
            ("Child", Value::String(id)) => children.push((id.clone(), None)),
            ("ChildList", Value::Array(ids)) => children.extend(
                ids.iter()
                    .filter_map(Value::as_str)
                    .map(|id| (id.to_string(), None)),
            ),
            ("ChildList", Value::Object(template)) => {
                if let (Some(id), Some(path)) = (
                    template.get("componentId").and_then(Value::as_str),
                    template.get("path").and_then(Value::as_str),
                ) {
                    children.push((id.to_string(), Some(path.to_string())));
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn check_call(
        &self,
        value: &Value,
        catalog: &Catalog,
        children: &mut Vec<Child>,
    ) -> Result<(), String> {
        let Some(name) = value["@call"].as_str() else {
            return Err("a value must be a function call".to_string());
        };
        // The one function of the protocol itself, `@index`.
        if name.starts_with('@') {
            let schema = &catalog.common_types()["$defs"]["IndexSystemFunction"];
            return self.check(value, schema, Document::CommonTypes(catalog), children);
        }
        let set = self.catalogues.compiler.catalogs();
        let catalog_id = value.get("catalogId");
        let resolved = set
            .resolve(SymbolKind::Function, name, catalog_id)
            .map_err(|error| error.to_string())?;
        let function = resolved
            .catalog
            .function(name)
            .ok_or_else(|| format!("function '{name}' is not defined"))?;
        self.check(
            value,
            function.schema(),
            Document::Catalogue(resolved.catalog),
            children,
        )
        .map_err(|mistake| format!("function '{name}': {mistake}"))
    }

    /// One branch must hold. A binding passes where one of them takes it, and
    /// its first value must then hold in one of the others.
    fn check_any(
        &self,
        value: &Value,
        branches: &[Value],
        document: Document<'_>,
        children: &mut Vec<Child>,
    ) -> Result<(), String> {
        let mut first_mistake = None;
        let mut held = false;
        for branch in branches {
            let mut found = Vec::new();
            match self.check(value, branch, document, &mut found) {
                Ok(()) => {
                    children.append(&mut found);
                    held = true;
                    break;
                }
                Err(mistake) => {
                    first_mistake.get_or_insert(mistake);
                }
            }
        }
        if !held {
            return Err(first_mistake.unwrap_or_else(|| "a value fits no form".to_string()));
        }
        let mut literal = branches
            .iter()
            .filter(|branch| {
                let reference = branch["$ref"].as_str().unwrap_or_default();
                !reference.ends_with("/DataBinding") && !reference.ends_with("/FunctionCall")
            })
            .peekable();
        if let Some(returns) = self.return_type(value, document.catalog()) {
            // Only a check's condition takes a call and no literal: it is
            // true or false.
            let fits = if literal.peek().is_none() {
                matches!(returns, "boolean" | "validationResult" | "any")
            } else {
                literal.any(|branch| returns_fit(returns, branch.get("type")))
            };
            return fits
                .then_some(())
                .ok_or_else(|| format!("a function that returns {returns} does not fit here"));
        }
        let first_value = binding_path(value).and_then(|path| self.data.first_value(path));
        let Some(first_value) = first_value else {
            return Ok(());
        };
        // A short binding can name a long value, again for every draw: its
        // size is counted before it is checked.
        let left = self.room.saturating_sub(self.bound.get());
        self.bound
            .set(self.bound.get().saturating_add(size(first_value, left)));
        if self.bound.get() > self.room {
            return Err(too_many_drawn());
        }
        if literal.peek().is_none()
            || literal.any(|branch| {
                self.check(first_value, branch, document, &mut Vec::new())
                    .is_ok()
            })
        {
            Ok(())
        } else {
            Err("the first value of a binding has the wrong type".to_string())
        }
    }

    /// What the function a value calls says it returns.
    fn return_type<'c>(&'c self, value: &Value, catalog: &'c Catalog) -> Option<&'c str> {
        let name = value["@call"].as_str()?;
        if name.starts_with('@') {
            return catalog.common_types()["$defs"]["IndexSystemFunction"]["returnType"].as_str();
        }
        self.catalogues
            .compiler
            .catalogs()
            .resolve(SymbolKind::Function, name, value.get("catalogId"))
            .ok()?
            .catalog
            .function(name)?
            .return_type()
    }

    fn check_map(
        &self,
        map: &Map<String, Value>,
        schema: &Map<String, Value>,
        document: Document<'_>,
        children: &mut Vec<Child>,
    ) -> Result<(), String> {
        if let Some(required) = schema.get("required").and_then(Value::as_array) {
            for name in required.iter().filter_map(Value::as_str) {
                if !map.contains_key(name) {
                    return Err(format!("'{name}' is missing"));
                }
            }
        }
        let properties = schema.get("properties").and_then(Value::as_object);
        for (name, property) in properties.into_iter().flatten() {
            if let Some(value) = map.get(name) {
                self.check(value, property, document, children)
                    .map_err(|mistake| format!("'{name}': {mistake}"))?;
            }
        }
        if let Some(extra) = schema.get("additionalProperties") {
            for (name, value) in map {
                if properties.is_some_and(|properties| properties.contains_key(name)) {
                    continue;
                }
                if extra == &Value::Bool(false) {
                    return Err(format!("'{name}' is not known here"));
                }
                self.check(value, extra, document, children)?;
            }
        }
        if schema.get("unevaluatedProperties") == Some(&Value::Bool(false)) {
            let mut known = HashSet::new();
            declared_properties(schema, document, &mut known);
            if let Some(name) = map.keys().find(|name| !known.contains(name.as_str())) {
                return Err(format!("'{name}' is not known here"));
            }
        }
        Ok(())
    }
}

/// The properties a schema and the schemas it is made of declare.
fn declared_properties<'a>(
    schema: &'a Map<String, Value>,
    document: Document<'a>,
    known: &mut HashSet<&'a str>,
) {
    if let Some(properties) = schema.get("properties").and_then(Value::as_object) {
        known.extend(properties.keys().map(String::as_str));
    }
    if let Some(reference) = schema.get("$ref").and_then(Value::as_str)
        && let Some((target, target_document, _)) = document.resolve(reference)
        && let Some(target) = target.as_object()
    {
        declared_properties(target, target_document, known);
    }
    for keyword in ["allOf", "anyOf", "oneOf"] {
        let branches = schema.get(keyword).and_then(Value::as_array);
        for branch in branches.into_iter().flatten().filter_map(Value::as_object) {
            declared_properties(branch, document, known);
        }
    }
}

/// Whether a function's return type fits a slot of this schema `type`. A slot
/// without one takes anything, and a check's result counts as true or false.
fn returns_fit(returns: &str, slot: Option<&Value>) -> bool {
    let fits = |kind: &str| {
        returns == "any" || returns == kind || (kind == "boolean" && returns == "validationResult")
    };
    match slot {
        Some(Value::String(kind)) => fits(kind),
        Some(Value::Array(kinds)) => kinds.iter().filter_map(Value::as_str).any(fits),
        _ => returns != "void",
    }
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
        _ => false,
    }
}
