use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use settings::{gather, options, ReadOptions, SettingsError, SettingsSchema};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tempfile::tempdir;

#[derive(Clone, Debug, Deserialize, Serialize, SettingsSchema)]
struct DataConfig {
    #[settings(arg = "--data-host", env = "DATA_HOST")]
    host: String,
    #[settings(arg = "--data-port", env = "DATA_PORT")]
    port: u16,
}

impl Default for DataConfig {
    fn default() -> Self {
        Self {
            host: "localhost".to_string(),
            port: 5432,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, SettingsSchema)]
struct AppConfig {
    #[settings(arg = "--name", env = "APP_NAME")]
    name: String,
    #[settings(arg = "--created", env = "APP_CREATED")]
    created: DateTime<Utc>,
    #[settings(arg = "--version", env = "APP_VERSION")]
    version: String,
    data: DataConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            name: "default".to_string(),
            created: DateTime::parse_from_rfc3339("2020-01-01T00:00:00.000Z")
                .expect("valid RFC3339")
                .with_timezone(&Utc),
            version: "0".to_string(),
            data: DataConfig::default(),
        }
    }
}

#[test]
fn gather_applies_all_sources_with_expected_precedence() {
    let fixture_dir = fixture_dir();
    let mut config = AppConfig::default();

    let opts = options()
        .with_base_path(fixture_dir.join("simple.yaml"))
        .with_default("name", "default-name")
        .with_args_file_override(vec!["--config-file"])
        .with_env_override(vec!["GO_ENV"])
        .with_env_search_paths(vec![fixture_dir.clone()])
        .with_env_search_pattern("config.%s")
        .with_runtime_args(vec![
            "bin",
            "--config-file",
            fixture_dir.join("config.simple.yml").to_string_lossy().as_ref(),
            "--name=cli-name",
        ])
        .with_runtime_env(HashMap::from([
            ("GO_ENV".to_string(), "pattern".to_string()),
            ("APP_NAME".to_string(), "env-name".to_string()),
        ]));

    gather(opts, &mut config).expect("gather should succeed");

    // Final winner is env var (last layer), matching Go precedence.
    assert_eq!(config.name, "env-name");
    assert_eq!(config.version, "1.1");
}

#[test]
fn gather_supports_both_arg_assignment_forms() {
    let mut config = AppConfig::default();
    let opts_space = options().with_runtime_args(vec!["bin", "--name", "space-style"]);
    gather(opts_space, &mut config).expect("space arg should apply");
    assert_eq!(config.name, "space-style");

    let opts_equals = options().with_runtime_args(vec!["bin", "--name=equals-style"]);
    gather(opts_equals, &mut config).expect("equals arg should apply");
    assert_eq!(config.name, "equals-style");
}

#[test]
fn gather_keeps_value_when_arg_missing_rhs() {
    let mut config = AppConfig::default();
    let opts = options().with_runtime_args(vec!["bin", "--name"]);
    gather(opts, &mut config).expect("missing arg value should be ignored");
    assert_eq!(config.name, "default");
}

#[test]
fn gather_reports_defaults_type_mismatch() {
    let mut config = AppConfig::default();
    let defaults = HashMap::from([("data.port".to_string(), json!("not-a-number"))]);
    let opts = ReadOptions::new().with_defaults_map(defaults, false);
    let err = gather(opts, &mut config).expect_err("defaults mismatch should error");

    assert!(matches!(err, SettingsError::FieldTypeMismatch { .. }));
}

#[test]
fn gather_reports_missing_field_in_defaults() {
    let mut config = AppConfig::default();
    let defaults = HashMap::from([("does.not.exist".to_string(), json!(true))]);
    let opts = ReadOptions::new().with_defaults_map(defaults, false);
    let err = gather(opts, &mut config).expect_err("missing field should error");

    assert!(matches!(err, SettingsError::FieldDoesNotExist { .. }));
}

#[test]
fn gather_reports_unsupported_file_type() {
    let tmp = tempdir().expect("tempdir");
    let toml_path = tmp.path().join("config.toml");
    std::fs::write(&toml_path, "name = 'example'").expect("write toml fixture");

    let mut config = AppConfig::default();
    let opts = options().with_base_path(toml_path);
    let err = gather(opts, &mut config).expect_err("unsupported extension should fail");

    assert!(matches!(err, SettingsError::FileType { .. }));
}

#[test]
fn gather_reports_parse_errors_for_bad_json() {
    let fixture_dir = fixture_dir();
    let mut config = AppConfig::default();
    let opts = options().with_base_path(fixture_dir.join("broken.json"));
    let err = gather(opts, &mut config).expect_err("broken json should fail");

    assert!(matches!(err, SettingsError::FileParse { .. }));
}

#[test]
fn derive_produces_nested_field_bindings() {
    let bindings = AppConfig::field_bindings();
    assert!(bindings.iter().any(|b| b.path == "name" && b.arg.as_deref() == Some("--name")));
    assert!(
        bindings
            .iter()
            .any(|b| b.path == "data.port" && b.env.as_deref() == Some("DATA_PORT"))
    );
}

fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
}
