use std::fmt::Debug;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{PgPool, postgres::PgRow, prelude::FromRow, types::Json};
use tracing::info;
use utoipa::ToSchema;
use uuid::Uuid;
mod hostname;
pub use hostname::*;

use crate::{
    database::prelude::*,
    repository::{RepositoryName, Visibility},
    storage::StorageName,
};

pub trait RepositoryDBType: for<'r> FromRow<'r, PgRow> + Unpin + Send + Sync {
    fn columns() -> Vec<&'static str>;
    fn format_columns(prefix: Option<&str>) -> String {
        if let Some(prefix) = prefix {
            Self::columns()
                .iter()
                .map(|column| format!("{}.`{}`", prefix, column))
                .collect::<Vec<String>>()
                .join(", ")
        } else {
            Self::columns().join(", ")
        }
    }
}
#[derive(Debug, Clone, Serialize, FromRow, ToSchema, Deserialize)]

pub struct DBRepositoryWithStorageName {
    pub id: Uuid,
    pub storage_id: Uuid,
    pub storage_name: StorageName,
    pub name: RepositoryName,
    pub repository_type: String,
    pub visibility: Visibility,
    pub active: bool,
    #[sqlx(try_from = "jiff_sqlx::Timestamp")]
    #[schema(value_type = String, format = DateTime)]
    pub updated_at: jiff::Timestamp,
    #[sqlx(try_from = "jiff_sqlx::Timestamp")]
    #[schema(value_type = String, format = DateTime)]
    pub created_at: jiff::Timestamp,
}
impl DBRepositoryWithStorageName {
    pub async fn get_all(database: &PgPool) -> Result<Vec<Self>, sqlx::Error> {
        let repositories = sqlx::query_as(
            r#"SELECT r.id, r.storage_id, s.name AS storage_name, r.name, r.repository_type, r.visibility, r.active, r.created_at, r.updated_at
                FROM repositories r INNER JOIN storages s ON s.id = r.storage_id"#,
        )
        .fetch_all(database)
        .await?;
        Ok(repositories)
    }
    pub async fn get_by_id(id: Uuid, database: &PgPool) -> Result<Option<Self>, sqlx::Error> {
        let repository = sqlx::query_as(
            r#"SELECT r.id, r.storage_id, s.name AS storage_name, r.name, r.repository_type, r.visibility, r.active, r.created_at, r.updated_at
                FROM repositories r INNER JOIN storages s ON s.id = r.storage_id WHERE r.id = $1"#,
        )
        .bind(id)
        .fetch_optional(database)
        .await?;
        Ok(repository)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromRow, ToSchema, TableType)]
#[table(name = "repositories")]
pub struct DBRepository {
    pub id: Uuid,
    pub storage_id: Uuid,
    pub name: RepositoryName,
    pub repository_type: String,
    pub visibility: Visibility,
    pub active: bool,
    #[sqlx(try_from = "jiff_sqlx::Timestamp")]
    #[schema(value_type = String, format = DateTime)]
    pub updated_at: jiff::Timestamp,
    #[sqlx(try_from = "jiff_sqlx::Timestamp")]
    #[schema(value_type = String, format = DateTime)]
    pub created_at: jiff::Timestamp,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromRow)]
pub struct RepositoryLookup {
    pub storage_id: Uuid,
    pub repository_id: Uuid,
}
impl DBRepository {
    /// Renames a repository, and updates its visibility if asked.
    ///
    /// There was no update path at all — a repository's name was fixed at creation, which is
    /// #506's first item. The name is part of every artifact URL, so this is not a cosmetic
    /// change: anything already pointing at the old name stops resolving, and the caller is
    /// responsible for warning about that.
    ///
    /// Uniqueness is enforced by `unique_repository_name_per_storage`, so a concurrent rename to
    /// the same name fails on the constraint rather than being lost.
    #[instrument(skip(database))]
    pub async fn update_details(
        id: Uuid,
        name: Option<&RepositoryName>,
        visibility: Option<Visibility>,
        active: Option<bool>,
        database: &PgPool,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            r#"UPDATE repositories
               SET name = COALESCE($2, name),
                   visibility = COALESCE($3, visibility),
                   active = COALESCE($4, active),
                   updated_at = NOW()
               WHERE id = $1"#,
        )
        .bind(id)
        .bind(name)
        .bind(visibility)
        .bind(active)
        .execute(database)
        .await?;
        Ok(())
    }

    pub async fn get_active_by_id(
        id: Uuid,
        database: &PgPool,
    ) -> Result<Option<bool>, sqlx::Error> {
        let is_active = sqlx::query_scalar(r#"SELECT active FROM repositories WHERE id = $1"#)
            .bind(id)
            .fetch_optional(database)
            .await?;
        Ok(is_active)
    }
    pub async fn get_all(database: &PgPool) -> Result<Vec<Self>, sqlx::Error> {
        let repositories = sqlx::query_as("SELECT * FROM repositories")
            .fetch_all(database)
            .await?;
        Ok(repositories)
    }
    pub async fn get_id_from_storage_and_name(
        storage_name: impl AsRef<str>,
        repository_name: impl AsRef<str>,
        database: &PgPool,
    ) -> Result<Option<RepositoryLookup>, sqlx::Error> {
        let id = sqlx::query_as(
            r#"SELECT r.id AS repository_id, s.id AS storage_id FROM repositories r FULL OUTER JOIN storages s ON s.id = r.storage_id WHERE s.name = $1 AND r.name = $2"#,
        )
        .bind(storage_name.as_ref())
        .bind(repository_name.as_ref())
        .fetch_optional(database)
        .await?;
        Ok(id)
    }
    pub async fn get_by_id(id: Uuid, database: &PgPool) -> Result<Option<Self>, sqlx::Error> {
        let repository =
            sqlx::query_as::<_, DBRepository>("SELECT * FROM repositories WHERE id = $1")
                .bind(id)
                .fetch_optional(database)
                .await?;
        Ok(repository)
    }

    pub async fn does_name_exist_for_storage(
        storage_id: Uuid,
        name: impl AsRef<str>,
        database: &PgPool,
    ) -> Result<bool, sqlx::Error> {
        let result: i64 = sqlx::query_scalar(
            r#"SELECT COUNT(*) FROM repositories WHERE storage_id = $1 AND name = $2"#,
        )
        .bind(storage_id)
        .bind(name.as_ref())
        .fetch_one(database)
        .await?;
        info!(
            "Found {} repositories with the name {} for storage {}",
            result,
            name.as_ref(),
            storage_id
        );
        Ok(result != 0)
    }
    pub async fn generate_uuid(database: &PgPool) -> Result<Uuid, sqlx::Error> {
        let mut uuid = Uuid::new_v4();
        while sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM storages WHERE id = $1;")
            .bind(uuid)
            .fetch_one(database)
            .await?
            > 0
        {
            uuid = Uuid::new_v4();
        }
        Ok(uuid)
    }
    pub async fn delete_by_id(id: Uuid, database: &PgPool) -> Result<(), sqlx::Error> {
        sqlx::query("DELETE FROM repositories WHERE id = $1")
            .bind(id)
            .execute(database)
            .await?;
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, FromRow, Default)]
pub struct DBRepositoryConfig<T> {
    pub id: i32,
    /// The Repository ID that this config belongs to.
    pub repository_id: Uuid,
    /// The Repository Config Key. This is the key that used to identify a config type.
    pub key: String,
    /// The Repository Config Value. This is the value that is stored for the key.
    pub value: Json<T>,
    #[sqlx(try_from = "jiff_sqlx::Timestamp")]
    pub updated_at: jiff::Timestamp,
    #[sqlx(try_from = "jiff_sqlx::Timestamp")]
    pub created_at: jiff::Timestamp,
}
pub type GenericDBRepositoryConfig = DBRepositoryConfig<Value>;
impl DBRepositoryConfig<Value> {
    /// Writes a config value, replacing any value already stored under the same key.
    ///
    /// Generic over the executor so this can run inside a transaction — creating a repository
    /// writes the repository row and each of its configs, and those have to land together.
    ///
    /// A single upsert rather than select-then-insert-or-update: the old form could have two
    /// concurrent writers both observe "no row" and race on the `unique_repository_config_key`
    /// constraint, with one of them failing on what looks like an ordinary write.
    pub async fn add_or_update<'c, E>(
        uuid: Uuid,
        key: String,
        value: Value,
        database: E,
    ) -> Result<(), sqlx::Error>
    where
        E: sqlx::Executor<'c, Database = Postgres>,
    {
        sqlx::query(
            r#"INSERT INTO repository_configs (repository_id, key, value)
               VALUES ($1, $2, $3)
               ON CONFLICT (repository_id, key)
               DO UPDATE SET value = EXCLUDED.value, updated_at = NOW()"#,
        )
        .bind(uuid)
        .bind(&key)
        .bind(Json(value))
        .execute(database)
        .await?;
        Ok(())
    }
}

impl<T: for<'a> Deserialize<'a> + Unpin + Send + 'static> DBRepositoryConfig<T> {
    #[tracing::instrument(skip(database, key), fields(key = key.as_ref()))]
    pub async fn get_config(
        uuid: Uuid,
        key: impl AsRef<str>,
        database: &PgPool,
    ) -> Result<Option<Self>, sqlx::Error> {
        let config = sqlx::query_as::<_, DBRepositoryConfig<T>>(
            r#"SELECT * FROM repository_configs WHERE repository_id = $1 AND key = $2"#,
        )
        .bind(uuid)
        .bind(key.as_ref())
        .fetch_optional(database)
        .await?;
        Ok(config)
    }
}

#[derive(Debug, Clone, Serialize, FromRow, ToSchema, Deserialize)]
pub struct DBRepositoryNames {
    /// The repository ID
    pub repository_id: Uuid,
    /// The repository name
    pub repository_name: RepositoryName,
    /// The storage ID
    pub storage_id: Uuid,
    /// The storage name
    pub storage_name: StorageName,
}
impl From<DBRepositoryNamesWithVisibility> for DBRepositoryNames {
    fn from(value: DBRepositoryNamesWithVisibility) -> Self {
        Self {
            repository_id: value.repository_id,
            repository_name: value.repository_name,
            storage_id: value.storage_id,
            storage_name: value.storage_name,
        }
    }
}
#[derive(Debug, Clone, Serialize, FromRow, ToSchema, Deserialize)]
pub struct DBRepositoryNamesWithVisibility {
    /// The repository ID
    pub repository_id: Uuid,
    /// The repository name
    pub repository_name: RepositoryName,
    /// The visibility of the repository
    pub visibility: Visibility,
    /// The storage ID
    pub storage_id: Uuid,
    /// The storage name
    pub storage_name: StorageName,
}

impl DBRepositoryNamesWithVisibility {
    pub async fn get_by_id(id: Uuid, database: &PgPool) -> Result<Option<Self>, sqlx::Error> {
        let repository = sqlx::query_as(
            r#"SELECT   r.id AS repository_id,
                            r.name AS repository_name,
                            r.visibility AS visibility,
                            s.id AS storage_id,
                            s.name AS storage_name
                FROM repositories r INNER JOIN storages s ON s.id = r.storage_id WHERE r.id = $1"#,
        )
        .bind(id)
        .fetch_optional(database)
        .await?;
        Ok(repository)
    }
}
