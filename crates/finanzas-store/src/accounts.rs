use crate::{Database, DbError};
use sqlx::error::ErrorKind;

#[derive(Debug, PartialEq)]
pub struct Account {
    pub id: i64,
    pub entity_id: i64,
    pub alias: String,
    pub kind: String,
    pub currency: String,
    pub last4: Option<String>,
    pub mailbox: Option<String>,
}

/// An account to register, already validated and normalized.
#[derive(Debug, PartialEq)]
pub struct NewAccount {
    pub entity_id: i64,
    pub alias: String,
    pub kind: String,
    pub currency: String,
    pub last4: Option<String>,
    pub mailbox: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum CreateAccountError {
    #[error("Esa entidad ya no existe. Elegí otra.")]
    UnknownEntity,
    #[error("Esa entidad ya tiene una cuenta con ese alias.")]
    AliasTaken,
    #[error("Esa entidad ya tiene una cuenta con el mismo tipo, moneda y últimos 4 dígitos.")]
    AccountTaken,
    #[error(transparent)]
    Database(#[from] DbError),
}

/// An `accounts` row, in the order the listing selects its columns.
type Row = (
    i64,
    i64,
    String,
    String,
    String,
    Option<String>,
    Option<String>,
);

impl Database {
    /// Registers the account. The table constraints decide whether its entity exists and
    /// whether it repeats another one, so simultaneous requests cannot both succeed.
    pub async fn create_account(&self, account: NewAccount) -> Result<Account, CreateAccountError> {
        let pool = self.pool().await?;
        let id = sqlx::query_scalar(
            "INSERT INTO accounts \
             (entity_id, alias, alias_key, kind, currency, last4, mailbox) \
             VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
        )
        .bind(account.entity_id)
        .bind(&account.alias)
        .bind(account.alias.to_lowercase())
        .bind(&account.kind)
        .bind(&account.currency)
        .bind(&account.last4)
        .bind(&account.mailbox)
        .fetch_one(&pool)
        .await
        .map_err(insert_error)?;
        Ok(Account {
            id,
            entity_id: account.entity_id,
            alias: account.alias,
            kind: account.kind,
            currency: account.currency,
            last4: account.last4,
            mailbox: account.mailbox,
        })
    }

    pub async fn list_accounts(&self) -> Result<Vec<Account>, DbError> {
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT id, entity_id, alias, kind, currency, last4, mailbox \
             FROM accounts ORDER BY id",
        )
        .fetch_all(&self.pool().await?)
        .await?;
        let account = |(id, entity_id, alias, kind, currency, last4, mailbox)| Account {
            id,
            entity_id,
            alias,
            kind,
            currency,
            last4,
            mailbox,
        };
        Ok(rows.into_iter().map(account).collect())
    }
}

fn insert_error(error: sqlx::Error) -> CreateAccountError {
    let violation = error
        .as_database_error()
        .map(|cause| (cause.kind(), cause.constraint()));
    match violation {
        Some((ErrorKind::ForeignKeyViolation, _)) => CreateAccountError::UnknownEntity,
        Some((ErrorKind::UniqueViolation, Some("accounts_alias"))) => {
            CreateAccountError::AliasTaken
        }
        Some((ErrorKind::UniqueViolation, Some("accounts_identity"))) => {
            CreateAccountError::AccountTaken
        }
        _ => CreateAccountError::Database(error.into()),
    }
}
