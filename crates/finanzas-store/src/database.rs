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
        let mut pool = self.pool.lock().await;
        let active = match pool.as_ref() {
            Some(active) => active,
            None => {
                let connected = PgPoolOptions::new()
                    .acquire_timeout(Duration::from_secs(2))
                    .connect(&self.url)
                    .await?;
                sqlx::migrate!("../../migrations").run(&connected).await?;
                pool.insert(connected)
            }
        };
        sqlx::query("SELECT 1").execute(active).await?;
        Ok(())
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
