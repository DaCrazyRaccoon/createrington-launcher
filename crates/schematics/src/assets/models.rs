use std::collections::BTreeMap;

use serde_json::Value;

use super::{follow, full_id, MAX_PARENTS};

/// The models the viewer draws for one set of a blockstate's properties, picked as deepslate's `getModelVariants` picks them, so a mesh is built for exactly the model the window asks for: with `variants`, the first key in the JSON's order whose every `key=value` holds (`""` holds for every state), else each multipart piece whose `when` holds; the first option of a weighted list. Nothing when deepslate would fail on the blockstate.
pub(super) fn models_for(state: &Value, properties: &BTreeMap<String, String>) -> Vec<String> {
    let entries: Vec<&Value> = if let Some(variants) = state.get("variants") {
        variants
            .as_object()
            .into_iter()
            .flatten()
            .find(|(key, _)| key_holds(key, properties))
            .map(|(_, entry)| entry)
            .into_iter()
            .collect()
    } else {
        let mut applied = Vec::new();
        for piece in state
            .get("multipart")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let holds = match piece.get("when") {
                Some(when) => when_holds(when, properties),
                None => Some(true),
            };
            match holds {
                Some(true) => applied.extend(piece.get("apply")),
                Some(false) => {}
                None => return Vec::new(),
            }
        }
        applied
    };
    entries
        .into_iter()
        .filter_map(|entry| {
            let first = match entry {
                Value::Array(options) => options.first()?,
                other => other,
            };
            first.get("model")?.as_str().map(str::to_owned)
        })
        .collect()
}

/// Whether every `key=value` of a variant key holds, as deepslate reads one: a pair without a value holds when the state lacks that property.
fn key_holds(key: &str, properties: &BTreeMap<String, String>) -> bool {
    key.split(',').all(|pair| {
        let mut sides = pair.split('=');
        let name = sides.next().unwrap_or_default();
        properties.get(name).map(String::as_str) == sides.next()
    })
}

/// Whether a multipart `when` holds, as deepslate reads one, or `None` where deepslate would fail on it (a value that is not a string, read before any condition fails).
fn when_holds(when: &Value, properties: &BTreeMap<String, String>) -> Option<bool> {
    let conditions = when.as_object()?;
    if let Some(any) = conditions.get("OR").and_then(Value::as_array) {
        for when in any {
            if when_holds(when, properties)? {
                return Some(true);
            }
        }
        return Some(false);
    }
    if let Some(all) = conditions.get("AND").and_then(Value::as_array) {
        for when in all {
            if !when_holds(when, properties)? {
                return Some(false);
            }
        }
        return Some(true);
    }
    for (name, wanted) in conditions {
        let found = properties.get(name);
        if !wanted
            .as_str()?
            .split('|')
            .any(|option| Some(option) == found.map(String::as_str))
        {
            return Some(false);
        }
    }
    Some(true)
}

pub(super) fn models_of_blockstate(state: &Value) -> Vec<String> {
    let variants = state
        .get("variants")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|variants| variants.values());
    let parts = state
        .get("multipart")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|part| part.get("apply"));
    variants
        .chain(parts)
        .flat_map(|entry| match entry {
            Value::Array(options) => options.iter().collect(),
            other => vec![other],
        })
        .filter_map(|variant| variant.get("model")?.as_str().map(str::to_owned))
        .collect()
}

pub(super) fn textures_of_model(model: &Value) -> Vec<String> {
    model
        .get("textures")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|textures| textures.values())
        .filter_map(|value| match value {
            Value::String(id) => Some(id.as_str()),
            Value::Object(sprite) => sprite.get("sprite")?.as_str(),
            _ => None,
        })
        .filter(|id| !id.starts_with('#'))
        .map(full_id)
        .collect()
}

/// A model with what it takes from its parents: the texture names, the child's winning, and the first elements up the chain.
pub(super) struct Flattened {
    pub(super) textures: BTreeMap<String, String>,
    pub(super) elements: Option<Vec<Value>>,
}

pub(super) fn flattened(model: &str, models: &BTreeMap<String, Value>) -> Option<Flattened> {
    let mut textures: BTreeMap<String, String> = BTreeMap::new();
    let mut elements = None;
    models.get(&full_id(model))?;
    let mut at = Some(full_id(model));
    for _ in 0..MAX_PARENTS {
        let Some(json) = at.take().and_then(|id| models.get(&id)) else {
            break;
        };
        if let Some(own) = json.get("textures").and_then(Value::as_object) {
            for (key, value) in own {
                let text = match value {
                    Value::String(text) => Some(text.as_str()),
                    Value::Object(sprite) => sprite.get("sprite").and_then(Value::as_str),
                    _ => None,
                };
                if let Some(text) = text {
                    textures
                        .entry(key.clone())
                        .or_insert_with(|| text.to_owned());
                }
            }
        }
        if elements.is_none() {
            elements = json.get("elements").and_then(Value::as_array).cloned();
        }
        at = json.get("parent").and_then(Value::as_str).map(full_id);
    }
    Some(Flattened { textures, elements })
}

/// Every texture the model and its parents name, `#` references left out.
pub(crate) fn model_textures(model: &str, models: &BTreeMap<String, Value>) -> Vec<String> {
    flattened(model, models)
        .map(|model| {
            model
                .textures
                .into_values()
                .filter(|id| !id.starts_with('#'))
                .map(|id| full_id(&id))
                .collect()
        })
        .unwrap_or_default()
}

/// The textures of the faces of a whole cube the model draws, its own or a parent's, once every `#` reference is followed. `None` when it draws no whole cube.
pub(crate) fn cube_textures(model: &str, models: &BTreeMap<String, Value>) -> Option<Vec<String>> {
    let Flattened { textures, elements } = flattened(model, models)?;
    let cube = elements?.into_iter().find(|element| {
        let corner = |key: &str, value: f64| {
            element
                .get(key)
                .and_then(Value::as_array)
                .is_some_and(|point| {
                    point.len() == 3 && point.iter().all(|v| v.as_f64() == Some(value))
                })
        };
        corner("from", 0.0) && corner("to", 16.0) && element.get("rotation").is_none()
    })?;
    let faces = cube.get("faces").and_then(Value::as_object)?;
    if faces.len() < 6 {
        return None;
    }
    faces
        .values()
        .map(|face| follow(face.get("texture")?.as_str()?, &textures))
        .collect()
}

/// Every model a block's blockstate names, in all its variants and parts.
pub(crate) fn block_models(state: &Value) -> Vec<String> {
    models_of_blockstate(state)
}
