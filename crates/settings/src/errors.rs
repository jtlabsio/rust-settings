use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SettingsError {
    #[error("field specified in override ({override_type}) does not exist in the target out struct: {field}")]
    FieldDoesNotExist {
        override_type: &'static str,
        field: String,
    },

    #[error("type mismatch for field {field}: expected {expected} but value is {received}")]
    FieldTypeMismatch {
        field: String,
        expected: &'static str,
        received: &'static str,
    },

    #[error("unable to set the value of a field in settings: {field} (type: {kind})")]
    FieldSet { field: String, kind: &'static str },

    #[error("unable to set the value of a field in settings: {field} (type: {kind}): {detail}")]
    FieldSetWithDetail {
        field: String,
        kind: &'static str,
        detail: String,
    },

    #[error("unable to parse settings file ({path}): {description}")]
    FileParse { path: PathBuf, description: String },

    #[error("unable to read settings file ({path}): {description}")]
    FileRead { path: PathBuf, description: String },

    #[error("unrecognized settings file extension ({path}): {extension}")]
    FileType { path: PathBuf, extension: String },

    #[error("out cannot be nil")]
    OutCannotBeNil,

    #[error("unable to detect fields for non-struct type: {kind}")]
    TypeDiscovery { kind: String },
}
