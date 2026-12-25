use crate::model::{error, multi_select, option_schema, values, Result};
use serde_json::{json, Map, Value};

type Fields = Map<String, Value>;

// Validate against the original declaration, even when replacing an earlier option list.
pub fn validate_patch(fields: &Fields, patch: &Value) -> Result<()> {
    for (key, change) in patch.as_object().ok_or("Expected a parameter patch object")? {
        let field = fields.get(key).ok_or_else(|| format!("Unknown parameter: {key}"))?;
        let change = change.as_object().ok_or("Expected a field patch object")?;
        if change.is_empty() || change.keys().any(|k| !matches!(k.as_str(), "value"|"unset"|"options"|"visible")) {
            return Err(format!("{key}: invalid patch properties"));
        }
        if change.get("unset").is_some_and(|v| v != &Value::Bool(true) || change.contains_key("value")) ||
            change.get("visible").is_some_and(|v| !v.is_boolean()) {
            return Err(format!("{key}: invalid unset or visible flag"));
        }
        if let Some(v) = change.get("value") {
            values(&Map::from_iter([(key.clone(), field.clone())]), &json!({(key):v}), true)?;
        }
        if let Some(options) = change.get("options") {
            let select = field["ui"]["component"].as_str().map_or(field["schema"]["enum"].is_array(), |s| s == "select");
            if !select { return Err(format!("{key}: options require a select field")); }
            let validator = jsonschema::validator_for(option_schema(field)).map_err(error)?;
            let options = options.as_array().ok_or("Expected an options array")?;
            let mut strings = std::collections::HashSet::new();
            let mut others = Vec::new();
            for opt in options {
                let value = opt.get("value").ok_or("Missing option value")?;
                let duplicate = match value.as_str() {
                    Some(s) => !strings.insert(s),
                    None => {
                        let duplicate = others.iter().any(|prev| crate::model::json_equal(prev, value));
                        others.push(value.clone());
                        duplicate
                    }
                };
                if !validator.is_valid(value) || duplicate ||
                    opt.get("label").is_some_and(|v| v.as_str().is_none_or(|s| s.trim().is_empty())) {
                    return Err(format!("{key}: invalid or duplicate option"));
                }
            }
            if let Some(value) = change.get("value") {
                let allowed = |v: &Value| options.iter().any(|opt| crate::model::json_equal(&opt["value"], v));
                let valid = if multi_select(field) {
                    value.as_array().is_some_and(|items| items.iter().all(allowed))
                } else { allowed(value) };
                if !valid { return Err(format!("{key}: selected value is outside the options")); }
            }
        }
    }
    Ok(())
}

pub fn form_fields(fields: &Fields, overrides: &Value) -> Result<Fields> {
    validate_patch(fields, overrides)?;
    let mut effective = fields.clone();
    for (key, field) in &mut effective {
        let change = &overrides[key];
        if change["visible"] == false { field["required"] = json!(false); }
        if let Some(allowed) = field["schema"].as_bool() {
            field["schema"] = if allowed { json!({}) } else { json!({"not":{}}) };
        }
        if change["unset"] == true { field["schema"].as_object_mut().unwrap().remove("default"); }
        let options = change["options"].as_array();
        let dynamic_select = field["ui"]["component"] == "select" && !option_schema(field)["enum"].is_array();
        if options.is_some() || dynamic_select {
            let allowed: Vec<_> = options.into_iter().flatten().map(|opt| &opt["value"]).collect();
            // Restrict each item, leaving the array's own constraints intact.
            let schema = if multi_select(field) { &mut field["schema"]["items"] } else { &mut field["schema"] };
            if allowed.is_empty() {
                schema["not"] = json!({});
            } else {
                schema["enum"] = json!(allowed);
            }
        }
    }
    Ok(effective)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_the_whole_patch_against_declared_fields() {
        let fields: Fields = serde_json::from_value(json!({
            "mode":{"schema":{"type":"string","enum":["a","b"]}},
            "count":{"schema":{"type":"integer","minimum":0}}
        })).unwrap();
        for bad in [
            json!({"mode":{"visible":false},"missing":{"unset":true}}),
            json!({"mode":{"options":[{"value":"c"}]}}),
            json!({"mode":{"options":[{"value":"a"},{"value":"a"}]}}),
            json!({"mode":{"value":"b","options":[{"value":"a"}]}}),
            json!({"count":{"value":-1}}), json!({"count":{"options":[]}}),
            json!({"count":{"value":1,"unset":true}}), json!({"count":{"required":false}})
        ] { assert!(validate_patch(&fields,&bad).is_err(), "{bad}"); }
    }

    #[test]
    fn multi_select_validates_each_dynamic_choice_and_preserves_array_constraints() {
        let fields: Fields = serde_json::from_value(json!({
            "formats":{"ui":{"component":"select","multiple":true},
                       "schema":{"type":"array","items":{"type":"string","enum":["srt","ass","pgs"]},"uniqueItems":true}},
            "dynamic":{"ui":{"component":"select","multiple":true},
                       "schema":{"type":"array","items":{"type":"integer"},"default":[]}}
        })).unwrap();
        let initial = form_fields(&fields, &json!({})).unwrap();
        assert!(values(&initial, &json!({"formats":["srt","ass"]}), true).is_ok());
        assert!(values(&initial, &json!({"dynamic":[1]}), true).is_err());
        let options = json!([{"value":"srt"},{"value":"ass"}]);
        for bad in [
            json!({"formats":{"options":options,"value":["ass","pgs"]}}),
            json!({"formats":{"options":[{"value":"other"}]}}),
            json!({"dynamic":{"options":[{"value":"1"}]}}),
        ] { assert!(validate_patch(&fields, &bad).is_err()); }
        let effective = form_fields(&fields, &json!({
            "formats":{"options":options,"value":["ass","srt"]},
            "dynamic":{"options":[{"value":1}],"value":[1]}
        })).unwrap();
        assert!(values(&effective, &json!({"dynamic":[1],"formats":["ass","srt"]}), true).is_ok());
        assert!(values(&effective, &json!({"formats":["pgs"]}), true).is_err());
        assert!(values(&effective, &json!({"formats":["ass","ass"]}), true).is_err());
        let empty = form_fields(&fields, &json!({"formats":{"options":[],"value":[]}})).unwrap();
        assert!(values(&empty, &json!({"formats":[]}), true).is_ok());
        assert!(values(&empty, &json!({"formats":["srt"]}), true).is_err());
    }

    #[test]
    fn unset_suppresses_defaults_and_hidden_values_still_validate() {
        let fields: Fields = serde_json::from_value(json!({
            "name":{"schema":{"type":["null","string"],"default":"default"},"required":true}
        })).unwrap();
        let effective = form_fields(&fields,&json!({"name":{"visible":false,"unset":true}})).unwrap();
        assert_eq!(values(&effective,&json!({}),true).unwrap(),json!({}));
        assert_eq!(values(&effective,&json!({"name":null}),true).unwrap(),json!({"name":null}));
        assert!(values(&effective,&json!({"name":1}),true).is_err());
    }
}
