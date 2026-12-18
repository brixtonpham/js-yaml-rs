#![cfg_attr(not(feature = "napi-bindings"), forbid(unsafe_code))]
#![deny(unsafe_code)]

use rayon::prelude::*;
use serde::Deserialize;
use serde_json::{Map as JsonMap, Value as JsonValue};
use serde_yaml_ng::{Deserializer, Value as YamlValue};

const DEFAULT_MAX_DEPTH: usize = 128;
const DEFAULT_MAX_NODES: usize = 250_000;

#[derive(Debug, Clone, Copy)]
pub struct LoadOptions {
    pub allow_proto: bool,
    pub max_depth: usize,
    pub max_nodes: usize,
}

impl Default for LoadOptions {
    fn default() -> Self {
        Self {
            allow_proto: false,
            max_depth: DEFAULT_MAX_DEPTH,
            max_nodes: DEFAULT_MAX_NODES,
        }
    }
}

fn is_proto_key(key: &str) -> bool {
    matches!(key, "__proto__" | "constructor" | "prototype")
}

fn push_json_escaped(out: &mut String, s: &str) {
    out.push('"');
    let bytes = s.as_bytes();
    let mut start = 0;
    for (i, &b) in bytes.iter().enumerate() {
        let esc = match b {
            b'"' => Some("\\\""),
            b'\\' => Some("\\\\"),
            b'\x08' => Some("\\b"),
            b'\x0c' => Some("\\f"),
            b'\n' => Some("\\n"),
            b'\r' => Some("\\r"),
            b'\t' => Some("\\t"),
            0x00..=0x1f => None,
            _ => continue,
        };
        if i > start {
            out.push_str(&s[start..i]);
        }
        if let Some(seq) = esc {
            out.push_str(seq);
        } else {
            use std::fmt::Write;
            let _ = write!(out, "\\u{b:04x}");
        }
        start = i + 1;
    }
    if start < bytes.len() {
        out.push_str(&s[start..]);
    }
    out.push('"');
}

fn write_yaml_as_json(
    value: &YamlValue,
    opts: LoadOptions,
    depth: usize,
    nodes: &mut usize,
    out: &mut String,
) -> Result<(), String> {
    if depth > opts.max_depth {
        return Err(format!(
            "YAML nesting depth exceeds limit ({})",
            opts.max_depth
        ));
    }
    *nodes += 1;
    if *nodes > opts.max_nodes {
        return Err(format!(
            "YAML node count exceeds safety limit ({})",
            opts.max_nodes
        ));
    }
    match value {
        YamlValue::Null => out.push_str("null"),
        YamlValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        YamlValue::Number(n) => {
            if let Some(i) = n.as_i64() {
                use std::fmt::Write;
                let _ = write!(out, "{i}");
            } else if let Some(u) = n.as_u64() {
                use std::fmt::Write;
                let _ = write!(out, "{u}");
            } else if let Some(f) = n.as_f64() {
                if !f.is_finite() {
                    return Err("non-finite float cannot be represented in JSON".to_string());
                }
                let s = serde_json::to_string(&f).map_err(|e| e.to_string())?;
                out.push_str(&s);
            } else {
                out.push_str("null");
            }
        }
        YamlValue::String(s) => push_json_escaped(out, s),
        YamlValue::Sequence(seq) => {
            out.push('[');
            for (idx, item) in seq.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                write_yaml_as_json(item, opts, depth + 1, nodes, out)?;
            }
            out.push(']');
        }
        YamlValue::Mapping(map) => {
            out.push('{');
            let mut first = true;
            for (k, v) in map {
                let key_cow: std::borrow::Cow<'_, str> = match k {
                    YamlValue::String(s) => std::borrow::Cow::Borrowed(s.as_str()),
                    YamlValue::Null => std::borrow::Cow::Borrowed("null"),
                    YamlValue::Bool(true) => std::borrow::Cow::Borrowed("true"),
                    YamlValue::Bool(false) => std::borrow::Cow::Borrowed("false"),
                    YamlValue::Number(n) => std::borrow::Cow::Owned(n.to_string()),
                    other => std::borrow::Cow::Owned(
                        serde_yaml_ng::to_string(other)
                            .unwrap_or_default()
                            .trim()
                            .to_string(),
                    ),
                };
                if !opts.allow_proto && is_proto_key(&key_cow) {
                    continue;
                }
                if !first {
                    out.push(',');
                }
                first = false;
                push_json_escaped(out, &key_cow);
                out.push(':');
                write_yaml_as_json(v, opts, depth + 1, nodes, out)?;
            }
            out.push('}');
        }
        YamlValue::Tagged(tagged) => {
            write_yaml_as_json(&tagged.value, opts, depth + 1, nodes, out)?;
        }
    }
    Ok(())
}

fn is_blank_or_comment_only(input: &str) -> bool {
    input.lines().all(|line| {
        let trimmed = line.trim();
        trimmed.is_empty() || trimmed.starts_with('#')
    })
}

pub fn load_to_json(input: &str, opts: LoadOptions) -> Result<Option<String>, String> {
    if input.trim().is_empty() {
        return Ok(None);
    }
    let mut docs = Deserializer::from_str(input);
    let Some(first_doc) = docs.next() else {
        return Ok(None);
    };
    let mut val = YamlValue::deserialize(first_doc).map_err(|e| e.to_string())?;
    if docs.next().is_some() {
        return Err("expected a single document in the stream, but found more".to_string());
    }
    val.apply_merge().map_err(|e| e.to_string())?;
    let mut nodes = 0;
    let mut out = String::with_capacity(input.len());
    write_yaml_as_json(&val, opts, 0, &mut nodes, &mut out)?;
    Ok(Some(out))
}

pub fn load_all_to_json(input: &str, opts: LoadOptions) -> Result<String, String> {
    if is_blank_or_comment_only(input) {
        return Ok("[]".to_string());
    }
    let mut out = String::with_capacity(input.len() + 2);
    out.push('[');
    let mut first = true;
    let mut nodes = 0;
    for doc in Deserializer::from_str(input) {
        let mut val = YamlValue::deserialize(doc).map_err(|e| e.to_string())?;
        val.apply_merge().map_err(|e| e.to_string())?;
        if !first {
            out.push(',');
        }
        first = false;
        write_yaml_as_json(&val, opts, 0, &mut nodes, &mut out)?;
    }
    out.push(']');
    Ok(out)
}

pub fn load_batch_to_json(
    inputs: &[String],
    opts: LoadOptions,
) -> Result<Vec<Option<String>>, String> {
    inputs
        .par_iter()
        .map(|doc| load_to_json(doc, opts))
        .collect()
}

fn sort_json_keys(val: JsonValue) -> JsonValue {
    match val {
        JsonValue::Array(arr) => JsonValue::Array(arr.into_iter().map(sort_json_keys).collect()),
        JsonValue::Object(map) => {
            let mut entries: Vec<(String, JsonValue)> = map
                .into_iter()
                .map(|(k, v)| (k, sort_json_keys(v)))
                .collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            let mut sorted = JsonMap::with_capacity(entries.len());
            for (k, v) in entries {
                sorted.insert(k, v);
            }
            JsonValue::Object(sorted)
        }
        other => other,
    }
}

pub fn dump_from_json(json_input: &str, sort_keys: bool) -> Result<String, String> {
    let parsed: JsonValue = serde_json::from_str(json_input).map_err(|e| e.to_string())?;
    let normalized = if sort_keys {
        sort_json_keys(parsed)
    } else {
        parsed
    };
    serde_yaml_ng::to_string(&normalized).map_err(|e| e.to_string())
}

#[cfg(feature = "napi-bindings")]
mod napi_api {
    use super::*;
    use napi::bindgen_prelude::*;
    use napi_derive::napi;

    #[napi(object)]
    pub struct JsLoadOptions {
        pub allow_proto: Option<bool>,
        pub max_depth: Option<u32>,
        pub max_nodes: Option<u32>,
    }

    impl JsLoadOptions {
        fn into_core(self) -> LoadOptions {
            LoadOptions {
                allow_proto: self.allow_proto.unwrap_or(false),
                max_depth: self.max_depth.map_or(DEFAULT_MAX_DEPTH, |v| v as usize),
                max_nodes: self.max_nodes.map_or(DEFAULT_MAX_NODES, |v| v as usize),
            }
        }
    }

    #[napi]
    pub fn load_json(input: String, options: Option<JsLoadOptions>) -> Result<Option<String>> {
        let opts = options.map(JsLoadOptions::into_core).unwrap_or_default();
        load_to_json(&input, opts).map_err(Error::from_reason)
    }

    #[napi]
    pub fn load_all_json(input: String, options: Option<JsLoadOptions>) -> Result<String> {
        let opts = options.map(JsLoadOptions::into_core).unwrap_or_default();
        load_all_to_json(&input, opts).map_err(Error::from_reason)
    }

    #[napi]
    pub fn load_batch_json(
        inputs: Vec<String>,
        options: Option<JsLoadOptions>,
    ) -> Result<Vec<Option<String>>> {
        let opts = options.map(JsLoadOptions::into_core).unwrap_or_default();
        load_batch_to_json(&inputs, opts).map_err(Error::from_reason)
    }

    #[napi]
    pub fn dump_json(json_input: String, sort_keys: Option<bool>) -> Result<String> {
        dump_from_json(&json_input, sort_keys.unwrap_or(false)).map_err(Error::from_reason)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_single_document_and_resolves_merges() {
        let yaml = "defaults: &def\n  retries: 3\nservice:\n  <<: *def\n  name: api\n";
        let out = load_to_json(yaml, LoadOptions::default()).unwrap().unwrap();
        let v: JsonValue = serde_json::from_str(&out).unwrap();
        assert_eq!(v["service"]["retries"], 3);
        assert_eq!(v["service"]["name"], "api");
    }

    #[test]
    fn rejects_multi_document_in_load_and_accepts_in_load_all() {
        let yaml = "a: 1\n---\nb: 2\n";
        assert!(load_to_json(yaml, LoadOptions::default()).is_err());
        let all = load_all_to_json(yaml, LoadOptions::default()).unwrap();
        let v: JsonValue = serde_json::from_str(&all).unwrap();
        assert_eq!(v.as_array().unwrap().len(), 2);
        assert_eq!(v[0]["a"], 1);
        assert_eq!(v[1]["b"], 2);
    }

    #[test]
    fn strips_prototype_pollution_keys_by_default() {
        let yaml = "__proto__:\n  admin: true\nconstructor:\n  evil: 1\nsafe: ok\n";
        let out = load_to_json(yaml, LoadOptions::default()).unwrap().unwrap();
        let v: JsonValue = serde_json::from_str(&out).unwrap();
        let obj = v.as_object().unwrap();
        assert!(!obj.contains_key("__proto__"));
        assert!(!obj.contains_key("constructor"));
        assert_eq!(obj["safe"], "ok");
    }

    #[test]
    fn dumps_with_optional_sorted_keys() {
        let yaml = dump_from_json(r#"{"z":1,"a":2}"#, true).unwrap();
        let a_pos = yaml.find("a:").unwrap();
        let z_pos = yaml.find("z:").unwrap();
        assert!(a_pos < z_pos);
    }
}
