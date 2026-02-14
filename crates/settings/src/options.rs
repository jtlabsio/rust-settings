use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Clone, Debug, Default)]
pub struct ReadOptions {
    pub(crate) args_file_override: Vec<String>,
    pub(crate) args_map: HashMap<String, String>,
    pub(crate) base_path: Option<PathBuf>,
    pub(crate) defaults_map: HashMap<String, Value>,
    pub(crate) env_override: Vec<String>,
    pub(crate) env_search_paths: Vec<PathBuf>,
    pub(crate) env_search_pattern: Option<String>,
    pub(crate) vars_map: HashMap<String, String>,
    pub(crate) runtime_args: Option<Vec<String>>,
    pub(crate) runtime_env: Option<HashMap<String, String>>,
}

pub fn options() -> ReadOptions {
    ReadOptions::new()
}

impl ReadOptions {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn env_default(mut self) -> Self {
        self.env_override.push("GO_ENV".to_string());
        self.env_search_paths.push(PathBuf::from("./"));
        self.env_search_paths.push(PathBuf::from("./config"));
        self.env_search_paths.push(PathBuf::from("./settings"));
        self
    }

    pub fn with_base_path(mut self, path: impl Into<PathBuf>) -> Self {
        self.base_path = Some(path.into());
        self
    }

    pub fn with_arg(mut self, arg: impl Into<String>, field_path: impl Into<String>) -> Self {
        self.args_map.insert(arg.into(), field_path.into());
        self
    }

    pub fn with_args_map(mut self, map: HashMap<String, String>, rewrite: bool) -> Self {
        if rewrite {
            self.args_map = map;
        } else {
            self.args_map.extend(map);
        }
        self
    }

    pub fn with_args_file_override(mut self, args: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.args_file_override.extend(args.into_iter().map(Into::into));
        self
    }

    pub fn with_default<V: Serialize>(mut self, field_path: impl Into<String>, value: V) -> Self {
        if let Ok(value) = serde_json::to_value(value) {
            self.defaults_map.insert(field_path.into(), value);
        }
        self
    }

    pub fn with_defaults_map(mut self, map: HashMap<String, Value>, rewrite: bool) -> Self {
        if rewrite {
            self.defaults_map = map;
        } else {
            self.defaults_map.extend(map);
        }
        self
    }

    pub fn with_env_override(mut self, vars: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.env_override.extend(vars.into_iter().map(Into::into));
        self
    }

    pub fn with_env_search_paths(mut self, paths: impl IntoIterator<Item = impl Into<PathBuf>>) -> Self {
        self.env_search_paths.extend(paths.into_iter().map(Into::into));
        self
    }

    pub fn with_env_search_pattern(mut self, pattern: impl Into<String>) -> Self {
        self.env_search_pattern = Some(pattern.into());
        self
    }

    pub fn with_var(mut self, var: impl Into<String>, field_path: impl Into<String>) -> Self {
        self.vars_map.insert(var.into(), field_path.into());
        self
    }

    pub fn with_vars_map(mut self, map: HashMap<String, String>, rewrite: bool) -> Self {
        if rewrite {
            self.vars_map = map;
        } else {
            self.vars_map.extend(map);
        }
        self
    }

    pub fn with_runtime_args(mut self, args: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.runtime_args = Some(args.into_iter().map(Into::into).collect());
        self
    }

    pub fn with_runtime_env(mut self, env: HashMap<String, String>) -> Self {
        self.runtime_env = Some(env);
        self
    }

    pub(crate) fn runtime_args(&self) -> Vec<String> {
        self.runtime_args.clone().unwrap_or_else(|| std::env::args().collect())
    }

    pub(crate) fn runtime_env(&self) -> HashMap<String, String> {
        self.runtime_env.clone().unwrap_or_else(|| std::env::vars().collect())
    }
}
