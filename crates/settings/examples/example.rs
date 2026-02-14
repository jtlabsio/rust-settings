use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use settings::{gather, options, SettingsSchema};

#[derive(Debug, Deserialize, Serialize, SettingsSchema)]
struct Data {
    #[settings(arg = "--data-host", env = "DATA_HOST")]
    host: String,
    #[settings(arg = "--data-port", env = "DATA_PORT")]
    port: u16,
}

#[derive(Debug, Deserialize, Serialize, SettingsSchema)]
struct Config {
    #[settings(arg = "--name", env = "APP_NAME")]
    name: String,
    #[settings(arg = "--created", env = "APP_CREATED")]
    created: DateTime<Utc>,
    data: Data,
}

fn main() -> Result<(), settings::SettingsError> {
    let mut config = Config {
        name: "default-name".to_string(),
        created: DateTime::parse_from_rfc3339("2020-01-01T00:00:00.000Z")
            .expect("valid datetime")
            .with_timezone(&Utc),
        data: Data {
            host: "localhost".to_string(),
            port: 5432,
        },
    };

    let opts = options()
        .with_base_path("./defaults.yaml")
        .with_default("data.port", 3306_u16)
        .with_args_file_override(vec!["--config-file"])
        .with_env_override(vec!["GO_ENV"])
        .with_env_search_paths(vec!["./", "./config"])
        .with_env_search_pattern("config.%s");

    gather(opts, &mut config)?;
    println!("{config:#?}");
    Ok(())
}
