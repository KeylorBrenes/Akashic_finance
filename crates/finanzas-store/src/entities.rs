use crate::{Database, DbError};

#[derive(Debug, PartialEq)]
pub struct Entity {
    pub id: i64,
    pub name: String,
    pub senders: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum CreateEntityError {
    #[error("Agregá al menos un remitente.")]
    NoSenders,
    #[error("La dirección {0} ya pertenece a otra entidad.")]
    SenderTaken(String),
    #[error(transparent)]
    Database(#[from] DbError),
}

impl From<sqlx::Error> for CreateEntityError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error.into())
    }
}

impl Database {
    /// Registers the entity with all its senders, or nothing. Name and senders arrive already
    /// validated and normalized.
    pub async fn create_entity(
        &self,
        name: &str,
        senders: &[String],
    ) -> Result<Entity, CreateEntityError> {
        if senders.is_empty() {
            return Err(CreateEntityError::NoSenders);
        }
        // Every request takes the address keys in the same order: two of them cannot deadlock.
        let mut senders = senders.to_vec();
        senders.sort_unstable();
        let mut transaction = self.pool().await?.begin().await?;
        let id: i64 = sqlx::query_scalar("INSERT INTO entities (name) VALUES ($1) RETURNING id")
            .bind(name)
            .fetch_one(&mut *transaction)
            .await?;
        for address in &senders {
            sqlx::query("INSERT INTO entity_senders (address, entity_id) VALUES ($1, $2)")
                .bind(address)
                .bind(id)
                .execute(&mut *transaction)
                .await
                .map_err(|error| sender_error(error, address))?;
        }
        transaction.commit().await?;
        Ok(Entity {
            id,
            name: name.into(),
            senders,
        })
    }

    pub async fn list_entities(&self) -> Result<Vec<Entity>, DbError> {
        let rows: Vec<(i64, String, Vec<String>)> = sqlx::query_as(
            "SELECT e.id, e.name, array_agg(s.address ORDER BY s.address) \
             FROM entities e JOIN entity_senders s ON s.entity_id = e.id \
             GROUP BY e.id ORDER BY e.id",
        )
        .fetch_all(&self.pool().await?)
        .await?;
        let entity = |(id, name, senders)| Entity { id, name, senders };
        Ok(rows.into_iter().map(entity).collect())
    }
}

fn sender_error(error: sqlx::Error, address: &str) -> CreateEntityError {
    let taken = error
        .as_database_error()
        .is_some_and(|cause| cause.is_unique_violation());
    if taken {
        CreateEntityError::SenderTaken(address.into())
    } else {
        error.into()
    }
}
