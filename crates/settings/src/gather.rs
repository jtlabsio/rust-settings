use crate::errors::SettingsError;
use crate::options::ReadOptions;
use crate::schema::{FieldBinding, FieldKind, SettingsSchema};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

const SETTINGS_EXT: [&str; 4] = [".yml", ".yaml", ".json", ""];

pub fn gather<T>(opts: ReadOptions, out: &mut T) -> Result<(), SettingsError>
where
    T: SettingsSchema,
{
    let mut current = serde_json::to_value(&*out).map_err(|e| SettingsError::TypeDiscovery {
        kind: format!("serialize error: {e}"),
    })?;

    if !matches!(current, Value::Object(_)) {
        return Err(SettingsError::TypeDiscovery {
            kind: "non-struct".to_string(),
        });
    }

    let bindings = T::field_bindings();
    let field_map = field_map(&bindings);
    let args = opts.runtime_args();
    let env = opts.runtime_env();

    let mut args_map: HashMap<String, String> = HashMap::new();
    let mut vars_map: HashMap<String, String> = HashMap::new();

    for binding in &bindings {
        if let Some(arg) = &binding.arg {
            args_map.insert(arg.clone(), binding.path.clone());
        }
        if let Some(var) = &binding.env {
            vars_map.insert(var.clone(), binding.path.clone());
        }
    }

    // Explicit maps are applied after derive metadata for better override ergonomics.
    args_map.extend(opts.args_map.clone());
    vars_map.extend(opts.vars_map.clone());

    if let Some(base_path) = opts.base_path.clone() {
        read_base_settings(&base_path, &mut current)?;
    }

    apply_defaults_map(&field_map, &opts.defaults_map, &mut current)?;
    search_for_arg_overrides(&opts.args_file_override, &args, &mut current)?;
    search_for_env_overrides(
        &opts.env_override,
        &opts.env_search_paths,
        opts.env_search_pattern.as_deref(),
        &env,
        &mut current,
    )?;
    apply_args(&field_map, &args_map, &args, &mut current)?;
    apply_vars(&field_map, &vars_map, &env, &mut current)?;

    let next: T = serde_json::from_value(current).map_err(|e| SettingsError::FieldSetWithDetail {
        field: "out".to_string(),
        kind: "struct",
        detail: e.to_string(),
    })?;
    *out = next;

    Ok(())
}

fn field_map(bindings: &[FieldBinding]) -> HashMap<String, FieldBinding> {
    let mut out = HashMap::new();
    for binding in bindings {
        out.insert(binding.path.clone(), binding.clone());
    }
    out
}

fn apply_args(
    fields: &HashMap<String, FieldBinding>,
    args_map: &HashMap<String, String>,
    args: &[String],
    target: &mut Value,
) -> Result<(), SettingsError> {
    for (arg, field_path) in args_map {
        if let Some(value) = lookup_arg_value(args, arg) {
            set_field_value(fields, target, field_path, &value, "Args")?;
        }
    }
    Ok(())
}

fn apply_vars(
    fields: &HashMap<String, FieldBinding>,
    vars_map: &HashMap<String, String>,
    env: &HashMap<String, String>,
    target: &mut Value,
) -> Result<(), SettingsError> {
    for (var, field_path) in vars_map {
        if let Some(value) = env.get(var) {
            if value.is_empty() {
                continue;
            }
            set_field_value(fields, target, field_path, value, "Vars")?;
        }
    }
    Ok(())
}

fn apply_defaults_map(
    fields: &HashMap<String, FieldBinding>,
    defaults: &HashMap<String, Value>,
    target: &mut Value,
) -> Result<(), SettingsError> {
    for (field_path, value) in defaults {
        let Some(binding) = fields.get(field_path) else {
            return Err(SettingsError::FieldDoesNotExist {
                override_type: "DefaultsMap",
                field: field_path.clone(),
            });
        };

        if !matches_kind(binding.kind, value) {
            return Err(SettingsError::FieldTypeMismatch {
                field: field_path.clone(),
                expected: binding.kind.type_name(),
                received: value_kind_name(value),
            });
        }

        set_json_path(target, field_path, value.clone());
    }
    Ok(())
}

fn read_base_settings(path: &Path, target: &mut Value) -> Result<(), SettingsError> {
    let metadata = fs::metadata(path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            SettingsError::FileRead {
                path: path.to_path_buf(),
                description: e.to_string(),
            }
        } else {
            SettingsError::FileRead {
                path: path.to_path_buf(),
                description: e.to_string(),
            }
        }
    })?;

    if metadata.is_dir() {
        return Err(SettingsError::FileRead {
            path: path.to_path_buf(),
            description: "is a directory".to_string(),
        });
    }

    let file_value = unmarshal_file(path)?;
    merge_values(target, file_value);
    Ok(())
}

fn read_override_file(path: &Path, target: &mut Value) -> Result<(), SettingsError> {
    let metadata = fs::metadata(path).map_err(|e| SettingsError::FileRead {
        path: path.to_path_buf(),
        description: e.to_string(),
    })?;

    if metadata.is_dir() {
        return Err(SettingsError::FileRead {
            path: path.to_path_buf(),
            description: "is a directory".to_string(),
        });
    }

    let file_value = unmarshal_file(path)?;
    merge_values(target, file_value);
    Ok(())
}

fn search_for_arg_overrides(
    flags: &[String],
    args: &[String],
    target: &mut Value,
) -> Result<(), SettingsError> {
    if flags.is_empty() {
        return Ok(());
    }

    for flag in flags {
        if let Some(path) = lookup_arg_value(args, flag) {
            read_override_file(Path::new(&path), target)?;
        }
    }
    Ok(())
}

fn search_for_env_overrides(
    vars: &[String],
    search_paths: &[PathBuf],
    file_pattern: Option<&str>,
    env: &HashMap<String, String>,
    target: &mut Value,
) -> Result<(), SettingsError> {
    if vars.is_empty() || search_paths.is_empty() {
        return Ok(());
    }

    for var in vars {
        let Some(env_name) = env.get(var) else {
            continue;
        };
        if env_name.is_empty() {
            continue;
        }

        for prefix in search_paths {
            let stem = if let Some(pattern) = file_pattern {
                prefix.join(pattern.replace("%s", env_name))
            } else {
                prefix.join(env_name)
            };

            if extension_search(&stem, target)? {
                break;
            }
        }
    }

    Ok(())
}

fn extension_search(stem: &Path, target: &mut Value) -> Result<bool, SettingsError> {
    for ext in SETTINGS_EXT {
        let candidate = if ext.is_empty() {
            stem.to_path_buf()
        } else {
            PathBuf::from(format!("{}{}", stem.to_string_lossy(), ext))
        };

        if fs::metadata(&candidate).is_err() {
            continue;
        }

        read_override_file(&candidate, target)?;
        return Ok(true);
    }

    Ok(false)
}

fn lookup_arg_value(args: &[String], arg: &str) -> Option<String> {
    let total = args.len();
    for (i, raw) in args.iter().enumerate() {
        let arg_len = arg.len();
        if raw.len() > arg_len && raw.starts_with(arg) && raw.as_bytes().get(arg_len) == Some(&b'=') {
            return Some(clean_arg_value(&raw[arg_len..]));
        }

        if raw == arg && i < total.saturating_sub(1) {
            return Some(clean_arg_value(&args[i + 1]));
        }
    }
    None
}

fn clean_arg_value(value: &str) -> String {
    if value.is_empty() {
        return value.to_string();
    }

    let mut out = value.to_string();
    if out.starts_with('=') {
        out = out[1..].to_string();
    }

    if out.len() >= 2 {
        let starts_single = out.starts_with('\'') && out.ends_with('\'');
        let starts_double = out.starts_with('"') && out.ends_with('"');
        if starts_single || starts_double {
            out = out[1..out.len() - 1].to_string();
        }
    }

    out
}

fn set_field_value(
    fields: &HashMap<String, FieldBinding>,
    target: &mut Value,
    field_path: &str,
    incoming: &str,
    source: &'static str,
) -> Result<(), SettingsError> {
    let Some(binding) = fields.get(field_path) else {
        return Err(SettingsError::FieldDoesNotExist {
            override_type: source,
            field: field_path.to_string(),
        });
    };

    let parsed = parse_string_value(binding.kind, incoming).map_err(|detail| {
        SettingsError::FieldSetWithDetail {
            field: field_path.to_string(),
            kind: binding.kind.type_name(),
            detail,
        }
    })?;

    set_json_path(target, field_path, parsed);
    Ok(())
}

fn parse_string_value(kind: FieldKind, value: &str) -> Result<Value, String> {
    match kind {
        FieldKind::Bool => value.parse::<bool>().map(Value::Bool).map_err(|e| e.to_string()),
        FieldKind::I8 => parse_i(value).and_then(|v| i8::try_from(v).map_err(|e| e.to_string())).map(|v| Value::from(v as i64)),
        FieldKind::I16 => parse_i(value).and_then(|v| i16::try_from(v).map_err(|e| e.to_string())).map(|v| Value::from(v as i64)),
        FieldKind::I32 => parse_i(value).and_then(|v| i32::try_from(v).map_err(|e| e.to_string())).map(|v| Value::from(v as i64)),
        FieldKind::I64 => parse_i(value).map(Value::from),
        FieldKind::Isize => parse_i(value)
            .and_then(|v| isize::try_from(v).map_err(|e| e.to_string()))
            .map(|v| Value::from(v as i64)),
        FieldKind::U8 => parse_u(value).and_then(|v| u8::try_from(v).map_err(|e| e.to_string())).map(|v| Value::from(v as u64)),
        FieldKind::U16 => parse_u(value).and_then(|v| u16::try_from(v).map_err(|e| e.to_string())).map(|v| Value::from(v as u64)),
        FieldKind::U32 => parse_u(value).and_then(|v| u32::try_from(v).map_err(|e| e.to_string())).map(|v| Value::from(v as u64)),
        FieldKind::U64 => parse_u(value).map(Value::from),
        FieldKind::Usize => parse_u(value)
            .and_then(|v| usize::try_from(v).map_err(|e| e.to_string()))
            .map(|v| Value::from(v as u64)),
        FieldKind::F32 => parse_f(value).map(|v| Value::from(v as f32)),
        FieldKind::F64 => parse_f(value).map(Value::from),
        FieldKind::String => Ok(Value::String(value.to_string())),
        FieldKind::DateTimeRfc3339 => chrono::DateTime::parse_from_rfc3339(value)
            .map(|v| Value::String(v.to_rfc3339()))
            .map_err(|e| e.to_string()),
        FieldKind::VecBool => parse_vec(value, |s| s.parse::<bool>().map(Value::Bool).map_err(|e| e.to_string())),
        FieldKind::VecI8 => parse_vec(value, |s| parse_i(s).and_then(|v| i8::try_from(v).map_err(|e| e.to_string())).map(|v| Value::from(v as i64))),
        FieldKind::VecI16 => parse_vec(value, |s| parse_i(s).and_then(|v| i16::try_from(v).map_err(|e| e.to_string())).map(|v| Value::from(v as i64))),
        FieldKind::VecI32 => parse_vec(value, |s| parse_i(s).and_then(|v| i32::try_from(v).map_err(|e| e.to_string())).map(|v| Value::from(v as i64))),
        FieldKind::VecI64 => parse_vec(value, |s| parse_i(s).map(Value::from)),
        FieldKind::VecIsize => parse_vec(value, |s| parse_i(s).and_then(|v| isize::try_from(v).map_err(|e| e.to_string())).map(|v| Value::from(v as i64))),
        FieldKind::VecU8 => parse_vec(value, |s| parse_u(s).and_then(|v| u8::try_from(v).map_err(|e| e.to_string())).map(|v| Value::from(v as u64))),
        FieldKind::VecU16 => parse_vec(value, |s| parse_u(s).and_then(|v| u16::try_from(v).map_err(|e| e.to_string())).map(|v| Value::from(v as u64))),
        FieldKind::VecU32 => parse_vec(value, |s| parse_u(s).and_then(|v| u32::try_from(v).map_err(|e| e.to_string())).map(|v| Value::from(v as u64))),
        FieldKind::VecU64 => parse_vec(value, |s| parse_u(s).map(Value::from)),
        FieldKind::VecUsize => parse_vec(value, |s| parse_u(s).and_then(|v| usize::try_from(v).map_err(|e| e.to_string())).map(|v| Value::from(v as u64))),
        FieldKind::VecF32 => parse_vec(value, |s| parse_f(s).map(|v| Value::from(v as f32))),
        FieldKind::VecF64 => parse_vec(value, |s| parse_f(s).map(Value::from)),
        FieldKind::VecString => Ok(Value::Array(
            split_csv(value).into_iter().map(|v| Value::String(v.to_string())).collect(),
        )),
        FieldKind::Unsupported => Err("unsupported field type".to_string()),
    }
}

fn parse_i(value: &str) -> Result<i64, String> {
    value.parse::<i64>().map_err(|e| e.to_string())
}

fn parse_u(value: &str) -> Result<u64, String> {
    value.parse::<u64>().map_err(|e| e.to_string())
}

fn parse_f(value: &str) -> Result<f64, String> {
    value.parse::<f64>().map_err(|e| e.to_string())
}

fn parse_vec<F>(value: &str, parser: F) -> Result<Value, String>
where
    F: Fn(&str) -> Result<Value, String>,
{
    let mut out = Vec::new();
    for part in split_csv(value) {
        out.push(parser(part)?);
    }
    Ok(Value::Array(out))
}

fn split_csv(input: &str) -> Vec<&str> {
    input.split(',').map(str::trim).collect()
}

fn set_json_path(root: &mut Value, field_path: &str, value: Value) {
    let mut cursor = root;
    let segments: Vec<&str> = field_path.split('.').collect();
    for segment in segments.iter().take(segments.len().saturating_sub(1)) {
        let obj = as_object_mut(cursor);
        cursor = obj
            .entry((*segment).to_string())
            .or_insert_with(|| Value::Object(Map::new()));
    }

    if let Some(last) = segments.last() {
        as_object_mut(cursor).insert((*last).to_string(), value);
    }
}

fn as_object_mut(value: &mut Value) -> &mut Map<String, Value> {
    if !value.is_object() {
        *value = Value::Object(Map::new());
    }
    value.as_object_mut().expect("value converted to object")
}

fn merge_values(target: &mut Value, overlay: Value) {
    match (target, overlay) {
        (Value::Object(target_map), Value::Object(source_map)) => {
            for (key, source_value) in source_map {
                match target_map.get_mut(&key) {
                    Some(target_value) => merge_values(target_value, source_value),
                    None => {
                        target_map.insert(key, source_value);
                    }
                }
            }
        }
        (target_slot, source_value) => {
            *target_slot = source_value;
        }
    }
}

fn unmarshal_file(path: &Path) -> Result<Value, SettingsError> {
    let file_type = determine_file_type(path)?;
    let bytes = fs::read(path).map_err(|e| SettingsError::FileRead {
        path: path.to_path_buf(),
        description: e.to_string(),
    })?;

    match file_type {
        "yaml" => serde_yaml::from_slice::<Value>(&bytes).map_err(|e| SettingsError::FileParse {
            path: path.to_path_buf(),
            description: e.to_string(),
        }),
        "json" => serde_json::from_slice::<Value>(&bytes).map_err(|e| SettingsError::FileParse {
            path: path.to_path_buf(),
            description: e.to_string(),
        }),
        _ => unreachable!(),
    }
}

fn determine_file_type(path: &Path) -> Result<&'static str, SettingsError> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();

    match ext.as_str() {
        "yml" | "yaml" => Ok("yaml"),
        "json" => Ok("json"),
        _ => Err(SettingsError::FileType {
            path: path.to_path_buf(),
            extension: format!(".{ext}"),
        }),
    }
}

fn matches_kind(kind: FieldKind, value: &Value) -> bool {
    match kind {
        FieldKind::Bool => value.is_boolean(),
        FieldKind::I8 | FieldKind::I16 | FieldKind::I32 | FieldKind::I64 | FieldKind::Isize => {
            value.as_i64().is_some()
        }
        FieldKind::U8 | FieldKind::U16 | FieldKind::U32 | FieldKind::U64 | FieldKind::Usize => {
            value.as_u64().is_some()
        }
        FieldKind::F32 | FieldKind::F64 => value.as_f64().is_some(),
        FieldKind::String => value.is_string(),
        FieldKind::DateTimeRfc3339 => value
            .as_str()
            .map(|s| chrono::DateTime::parse_from_rfc3339(s).is_ok())
            .unwrap_or(false),
        FieldKind::VecBool => array_matches(value, Value::is_boolean),
        FieldKind::VecI8
        | FieldKind::VecI16
        | FieldKind::VecI32
        | FieldKind::VecI64
        | FieldKind::VecIsize => array_matches(value, |v| v.as_i64().is_some()),
        FieldKind::VecU8
        | FieldKind::VecU16
        | FieldKind::VecU32
        | FieldKind::VecU64
        | FieldKind::VecUsize => array_matches(value, |v| v.as_u64().is_some()),
        FieldKind::VecF32 | FieldKind::VecF64 => array_matches(value, |v| v.as_f64().is_some()),
        FieldKind::VecString => array_matches(value, Value::is_string),
        FieldKind::Unsupported => false,
    }
}

fn array_matches<F>(value: &Value, predicate: F) -> bool
where
    F: Fn(&Value) -> bool,
{
    value
        .as_array()
        .map(|arr| arr.iter().all(predicate))
        .unwrap_or(false)
}

fn value_kind_name(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "bool",
        Value::Number(n) => {
            if n.is_i64() {
                "int"
            } else if n.is_u64() {
                "uint"
            } else {
                "float"
            }
        }
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}
