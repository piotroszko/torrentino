use sea_orm_migration::prelude::*;

const CONFIG_KEY_LENGTH: u32 = 160;

#[derive(DeriveIden)]
enum AppConfig {
    Table,
    Key,
    Value,
    UpdatedAt,
}

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m20261228_000001_create_app_config"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_table(
                Table::create()
                    .table(AppConfig::Table)
                    .if_not_exists()
                    .col(
                        ColumnDef::new(AppConfig::Key)
                            .string_len(CONFIG_KEY_LENGTH)
                            .not_null()
                            .primary_key(),
                    )
                    .col(ColumnDef::new(AppConfig::Value).text().not_null())
                    .col(
                        ColumnDef::new(AppConfig::UpdatedAt)
                            .big_integer()
                            .not_null(),
                    )
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .drop_table(Table::drop().table(AppConfig::Table).to_owned())
            .await
    }
}
