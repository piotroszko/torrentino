#![allow(clippy::multiple_crate_versions)]

use sea_orm_migration::prelude::*;

mod m20261228_000001_create_app_config;
use sea_orm_migration::sea_orm::{DatabaseConnection, DbErr};

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![Box::new(m20261228_000001_create_app_config::Migration)]
    }
}

/// # Errors
/// Returns the database error reported while applying pending migrations.
pub async fn up(connection: &DatabaseConnection) -> Result<(), DbErr> {
    Migrator::up(connection, None).await
}
