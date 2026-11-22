use std::{fs, io::Write as _, path::Path};

use serde_yaml::{Mapping, Value};

pub fn deep_merge(default: &Value, custom: &Value) -> Value {
    match (default, custom) {
        (Value::Mapping(default), Value::Mapping(custom)) => {
            let mut merged = default.clone();
            for (key, custom_value) in custom {
                let value = match merged.get(key) {
                    Some(default_value) => deep_merge(default_value, custom_value),
                    None => custom_value.clone(),
                };
                merged.insert(key.clone(), value);
            }
            Value::Mapping(merged)
        }
        (_, custom) => custom.clone(),
    }
}

pub fn difference(default: &Value, current: &Value) -> Option<Value> {
    if default == current {
        return None;
    }
    match (default, current) {
        (Value::Mapping(default), Value::Mapping(current)) => {
            let mut changed = Mapping::new();
            for (key, current_value) in current {
                let difference = match default.get(key) {
                    Some(default_value) => difference(default_value, current_value),
                    None => Some(current_value.clone()),
                };
                if let Some(value) = difference {
                    changed.insert(key.clone(), value);
                }
            }
            (!changed.is_empty()).then_some(Value::Mapping(changed))
        }
        (_, current) => Some(current.clone()),
    }
}

pub fn prune_empty(value: Value) -> Option<Value> {
    match value {
        Value::Null => None,
        Value::String(value) if value.is_empty() => None,
        Value::Sequence(values) => {
            let values = values
                .into_iter()
                .filter_map(prune_empty)
                .collect::<Vec<_>>();
            (!values.is_empty()).then_some(Value::Sequence(values))
        }
        Value::Mapping(values) => {
            let values = values
                .into_iter()
                .filter_map(|(key, value)| prune_empty(value).map(|value| (key, value)))
                .collect::<Mapping>();
            (!values.is_empty()).then_some(Value::Mapping(values))
        }
        value => Some(value),
    }
}

pub fn value_at<'a>(root: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.')
        .try_fold(root, |value, key| value.as_mapping()?.get(key))
}

pub fn set_value_at(root: &mut Value, path: &str, value: Value, unknown_message: &str) {
    let mut keys = path.split('.');
    let last = keys.next_back().expect("setting path cannot be empty");
    let mut current = root;
    for key in keys {
        current = current
            .as_mapping_mut()
            .and_then(|mapping| mapping.get_mut(key))
            .unwrap_or_else(|| panic!("{unknown_message}: {path}"));
    }
    current
        .as_mapping_mut()
        .unwrap_or_else(|| panic!("invalid setting parent: {path}"))
        .insert(Value::from(last), value);
}

/// Removes a value from the tree.
///
/// A path that is not in the tree is ignored: removing an option that is not there is not an
/// error, the tree simply does not have it.
pub fn remove_value_at(root: &mut Value, path: &str) {
    let mut current = root;
    let mut parts = path.split('.').peekable();
    while let Some(part) = parts.next() {
        let Some(mapping) = current.as_mapping_mut() else {
            return;
        };
        if parts.peek().is_none() {
            mapping.remove(Value::from(part));
            return;
        }
        let Some(next) = mapping.get_mut(Value::from(part)) else {
            return;
        };
        current = next;
    }
}

pub fn scalar_text(value: &Value) -> String {
    match value {
        Value::String(value) => value.clone(),
        Value::Number(value) => value.to_string(),
        _ => panic!("list items must be scalar"),
    }
}

pub fn parse_list(value: &str, numeric: bool, path: &str) -> Result<Vec<Value>, String> {
    value
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            if numeric {
                line.parse::<f64>()
                    .ok()
                    .filter(|number| number.is_finite())
                    .map(Value::from)
                    .ok_or_else(|| format!("{path} 包含无效数字：{line}"))
            } else {
                Ok(Value::from(line))
            }
        })
        .collect()
}

pub fn empty_mapping() -> Value {
    Value::Mapping(Mapping::new())
}

pub fn atomic_write(path: &Path, contents: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| "configuration path has no parent".to_string())?;
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let temporary = path.with_extension("yaml.tmp");
    let result = (|| {
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt as _;
            options.mode(0o600);
        }
        let mut file = options
            .open(&temporary)
            .map_err(|error| error.to_string())?;
        file.write_all(contents)
            .map_err(|error| error.to_string())?;
        file.sync_all().map_err(|error| error.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            fs::set_permissions(&temporary, fs::Permissions::from_mode(0o600))
                .map_err(|error| error.to_string())?;
        }
        fs::rename(&temporary, path).map_err(|error| error.to_string())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}
