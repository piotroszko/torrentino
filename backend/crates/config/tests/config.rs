use sea_orm::{ConnectOptions, Database};
use sea_orm_migration::MigratorTrait;
use torrentino_config::{ConfigDefinition, ConfigError, ConfigService};
use torrentino_migration::Migrator;

async fn database() -> sea_orm::DatabaseConnection {
    let mut options = ConnectOptions::new("sqlite::memory:".to_owned());
    options
        .max_connections(1)
        .min_connections(1)
        .sqlx_logging(false);
    Database::connect(options).await.unwrap()
}

#[tokio::test]
async fn persists_defaults_updates_and_reloads_typed_values() {
    const DEFINITIONS: &[ConfigDefinition] = &[
        ConfigDefinition::string("test.label", "starter"),
        ConfigDefinition::boolean("test.enabled", "false"),
    ];
    let database = database().await;
    Migrator::up(&database, None).await.unwrap();
    let service = ConfigService::bootstrap(database.clone(), DEFINITIONS, 16)
        .await
        .unwrap();
    assert_eq!(service.get_string("test.label").await.unwrap(), "starter");
    service.set("test.label", "ready").await.unwrap();
    service.set("test.enabled", "true").await.unwrap();
    assert_eq!(service.get_string("test.label").await.unwrap(), "ready");
    assert!(service.get_bool("test.enabled").await.unwrap());

    let reloaded = ConfigService::bootstrap(database, DEFINITIONS, 16)
        .await
        .unwrap();
    assert_eq!(reloaded.get_string("test.label").await.unwrap(), "ready");
}

#[tokio::test]
async fn rejects_unknown_keys_and_invalid_values() {
    const DEFINITIONS: &[ConfigDefinition] = &[ConfigDefinition::integer("test.limit", "7")];
    let database = database().await;
    Migrator::up(&database, None).await.unwrap();
    let service = ConfigService::bootstrap(database, DEFINITIONS, 16)
        .await
        .unwrap();
    assert!(matches!(
        service.set("test.limit", "not-an-integer").await,
        Err(ConfigError::InvalidValue { .. })
    ));
    assert!(matches!(
        service.get("unknown.key").await,
        Err(ConfigError::UnknownKey(_))
    ));
    assert_eq!(service.get_i64("test.limit").await.unwrap(), 7);
}
