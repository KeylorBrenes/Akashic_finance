use sqlx::{PgPool, postgres::PgPoolOptions};
use std::time::Duration;
use tokio::sync::Mutex;

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("Falló la conexión o la consulta: {0}")]
    Connection(#[from] sqlx::Error),
    #[error("Falló la migración: {0}")]
    Migration(#[from] sqlx::migrate::MigrateError),
}

pub struct Database {
    url: String,
    pool: Mutex<Option<PgPool>>,
}

impl Database {
    pub fn new(url: String) -> Self {
        Self {
            url,
            pool: Mutex::new(None),
        }
    }

    pub async fn check(&self) -> Result<(), DbError> {
        let pool = self.pool().await?;
        sqlx::query("SELECT 1").execute(&pool).await?;
        Ok(())
    }

    /// The connected and migrated pool. The lock only covers its initialization, which a
    /// later call tries again if it fails.
    pub(crate) async fn pool(&self) -> Result<PgPool, DbError> {
        let mut slot = self.pool.lock().await;
        if let Some(active) = slot.as_ref() {
            return Ok(active.clone());
        }
        let connected = PgPoolOptions::new()
            .acquire_timeout(Duration::from_secs(2))
            .connect(&self.url)
            .await?;
        sqlx::migrate!("../../migrations").run(&connected).await?;
        Ok(slot.insert(connected).clone())
    }
}

#[cfg(test)]
mod tests {
    use super::DbError;
    use sqlx::migrate::MigrateError;

    #[test]
    fn la_migracion_muestra_su_causa() {
        let causa = MigrateError::VersionMissing(1);
        let esperado = format!("Falló la migración: {causa}");
        assert_eq!(DbError::Migration(causa).to_string(), esperado);
    }
}
