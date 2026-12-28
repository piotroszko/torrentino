#![allow(clippy::multiple_crate_versions)]

mod entity;

use std::collections::HashMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use entity::{ActiveModel, Column, Entity};
use sea_orm::sea_query::OnConflict;
use sea_orm::{DatabaseConnection, EntityTrait, Set};
use torrentino_cache::backends::quick_cache::QuickCache;
use torrentino_cache::{CacheAside, CacheError};

const CONFIG_CACHE_TTL: Duration = Duration::from_secs(300);
pub const DEFAULT_CACHE_CAPACITY: usize = 512;
const KEY_APP_NAME: &str = "app.name";
const KEY_BIND_ADDR: &str = "server.bind_addr";

pub const DEFAULT_DEFINITIONS: &[ConfigDefinition] = &[
    ConfigDefinition::string(KEY_APP_NAME, "Torrentino"),
    ConfigDefinition::string(KEY_BIND_ADDR, "127.0.0.1:8787"),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConfigKind {
    Boolean,
    Integer,
    Float,
    String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ConfigDefinition {
    pub key: &'static str,
    pub default: &'static str,
    pub kind: ConfigKind,
}

impl ConfigDefinition {
    #[must_use]
    pub const fn boolean(key: &'static str, default: &'static str) -> Self {
        Self {
            key,
            default,
            kind: ConfigKind::Boolean,
        }
    }

    #[must_use]
    pub const fn integer(key: &'static str, default: &'static str) -> Self {
        Self {
            key,
            default,
            kind: ConfigKind::Integer,
        }
    }

    #[must_use]
    pub const fn float(key: &'static str, default: &'static str) -> Self {
        Self {
            key,
            default,
            kind: ConfigKind::Float,
        }
    }

    #[must_use]
    pub const fn string(key: &'static str, default: &'static str) -> Self {
        Self {
            key,
            default,
            kind: ConfigKind::String,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ConfigValue {
    Boolean(bool),
    Integer(i64),
    Float(f64),
    String(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ConfigError {
    Database(String),
    Cache(String),
    UnknownKey(String),
    InvalidValue { key: String, value: String },
    TypeMismatch { key: String, expected: &'static str },
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Database(message) => write!(formatter, "configuration database error: {message}"),
            Self::Cache(message) => write!(formatter, "configuration cache error: {message}"),
            Self::UnknownKey(key) => write!(formatter, "unknown configuration key '{key}'"),
            Self::InvalidValue { key, value } => {
                write!(
                    formatter,
                    "invalid value for configuration key '{key}': {value}"
                )
            }
            Self::TypeMismatch { key, expected } => {
                write!(formatter, "configuration key '{key}' is not {expected}")
            }
        }
    }
}

impl std::error::Error for ConfigError {}

#[derive(Clone)]
pub struct ConfigService {
    database: DatabaseConnection,
    definitions: HashMap<&'static str, ConfigDefinition>,
    cache: CacheAside<String, ConfigValue, ConfigError>,
}

impl ConfigService {
    /// # Errors
    /// Returns an error when definitions are invalid or cannot be persisted.
    pub async fn bootstrap(
        database: DatabaseConnection,
        definitions: &[ConfigDefinition],
        cache_capacity: usize,
    ) -> Result<Self, ConfigError> {
        let mut known = HashMap::with_capacity(definitions.len());
        for definition in definitions {
            parse_value(definition, definition.default)?;
            if known.insert(definition.key, *definition).is_some() {
                return Err(ConfigError::InvalidValue {
                    key: definition.key.to_owned(),
                    value: String::from("duplicate definition"),
                });
            }
        }
        for definition in known.values() {
            if Entity::find_by_id(definition.key)
                .one(&database)
                .await
                .map_err(|error| ConfigError::Database(error.to_string()))?
                .is_some()
            {
                continue;
            }
            let active = ActiveModel {
                key: Set(definition.key.to_owned()),
                value: Set(definition.default.to_owned()),
                updated_at: Set(now_seconds()),
            };
            Entity::insert(active)
                .on_conflict(OnConflict::column(Column::Key).do_nothing().to_owned())
                .exec(&database)
                .await
                .map_err(|error| ConfigError::Database(error.to_string()))?;
        }
        Ok(Self {
            database,
            definitions: known,
            cache: CacheAside::new(QuickCache::new(cache_capacity.max(1))),
        })
    }

    /// # Errors
    /// Returns an error when the key is unknown or its row cannot be loaded.
    pub async fn get(&self, key: &str) -> Result<ConfigValue, ConfigError> {
        let definition = self
            .definitions
            .get(key)
            .copied()
            .ok_or_else(|| ConfigError::UnknownKey(key.to_owned()))?;
        let database = self.database.clone();
        let cache_key = key.to_owned();
        self.cache
            .get_or_load(cache_key.clone(), CONFIG_CACHE_TTL, move || async move {
                let row = Entity::find_by_id(cache_key.clone())
                    .one(&database)
                    .await
                    .map_err(|error| ConfigError::Database(error.to_string()))?;
                let raw = row.map_or_else(|| definition.default.to_owned(), |model| model.value);
                parse_value(&definition, &raw)
            })
            .await
    }

    /// # Errors
    /// Returns an error when the key is unknown, the value is invalid, or the database write fails.
    pub async fn set(&self, key: &str, value: &str) -> Result<(), ConfigError> {
        let definition = self
            .definitions
            .get(key)
            .copied()
            .ok_or_else(|| ConfigError::UnknownKey(key.to_owned()))?;
        parse_value(&definition, value)?;
        let active = ActiveModel {
            key: Set(key.to_owned()),
            value: Set(value.to_owned()),
            updated_at: Set(now_seconds()),
        };
        Entity::insert(active)
            .on_conflict(
                OnConflict::column(Column::Key)
                    .update_columns([Column::Value, Column::UpdatedAt])
                    .to_owned(),
            )
            .exec(&self.database)
            .await
            .map_err(|error| ConfigError::Database(error.to_string()))?;
        self.cache
            .invalidate(&key.to_owned())
            .await
            .map_err(|error: CacheError| ConfigError::Cache(error.to_string()))
    }

    /// # Errors
    /// Returns an error when the key is unknown or is not a boolean value.
    pub async fn get_bool(&self, key: &str) -> Result<bool, ConfigError> {
        match self.get(key).await? {
            ConfigValue::Boolean(value) => Ok(value),
            _ => Err(type_mismatch(key, "a boolean")),
        }
    }

    /// # Errors
    /// Returns an error when the key is unknown or is not an integer value.
    pub async fn get_i64(&self, key: &str) -> Result<i64, ConfigError> {
        match self.get(key).await? {
            ConfigValue::Integer(value) => Ok(value),
            _ => Err(type_mismatch(key, "an integer")),
        }
    }

    /// # Errors
    /// Returns an error when the key is unknown or is not a float value.
    pub async fn get_f64(&self, key: &str) -> Result<f64, ConfigError> {
        match self.get(key).await? {
            ConfigValue::Float(value) => Ok(value),
            _ => Err(type_mismatch(key, "a float")),
        }
    }

    /// # Errors
    /// Returns an error when the key is unknown or is not a string value.
    pub async fn get_string(&self, key: &str) -> Result<String, ConfigError> {
        match self.get(key).await? {
            ConfigValue::String(value) => Ok(value),
            _ => Err(type_mismatch(key, "a string")),
        }
    }
}

fn parse_value(definition: &ConfigDefinition, value: &str) -> Result<ConfigValue, ConfigError> {
    match definition.kind {
        ConfigKind::Boolean => value
            .parse::<bool>()
            .map(ConfigValue::Boolean)
            .map_err(|_| invalid_value(definition.key, value)),
        ConfigKind::Integer => value
            .parse::<i64>()
            .map(ConfigValue::Integer)
            .map_err(|_| invalid_value(definition.key, value)),
        ConfigKind::Float => value
            .parse::<f64>()
            .map(ConfigValue::Float)
            .map_err(|_| invalid_value(definition.key, value)),
        ConfigKind::String => Ok(ConfigValue::String(value.to_owned())),
    }
}

fn invalid_value(key: &str, value: &str) -> ConfigError {
    ConfigError::InvalidValue {
        key: key.to_owned(),
        value: value.to_owned(),
    }
}

fn type_mismatch(key: &str, expected: &'static str) -> ConfigError {
    ConfigError::TypeMismatch {
        key: key.to_owned(),
        expected,
    }
}

fn now_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| {
            i64::try_from(duration.as_secs()).unwrap_or(i64::MAX)
        })
}
