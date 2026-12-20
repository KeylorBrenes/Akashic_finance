use super::state::Listing;
use crate::api::entities::EntityError;

pub(crate) const TITLE: &str = "Cuentas y entidades";
pub(crate) const PRIVACY: &str = "Tus cuentas son privadas. No tengo acceso a ellas.";
pub(crate) const ADD: &str = "Agregar entidad";
pub(crate) const RETRY: &str = "Reintentar";
pub(crate) const LOADING: &str = "Cargando…";
pub(crate) const EMPTY: &str = "Todavía no hay entidades.";
pub(crate) const ENTITY: &str = "Entidad";
pub(crate) const SENDERS: &str = "Remitentes";

pub(crate) fn status(state: &Listing) -> Option<String> {
    match state {
        Listing::Loading | Listing::Retrying => Some(LOADING.into()),
        Listing::Failed(error) => Some(error_message(error)),
        Listing::Loaded(entities) if entities.is_empty() => Some(EMPTY.into()),
        Listing::Loaded(_) => None,
    }
}

fn error_message(error: &EntityError) -> String {
    match error {
        EntityError::TokenUnavailable => "No pude leer el llavero del sistema".into(),
        EntityError::MissingToken => {
            "Falta el token de este cliente. Guárdalo con: akashic-desktop guardar-token".into()
        }
        EntityError::Rejected => "La API rechazó el token de este cliente".into(),
        _ => "No pude cargar las entidades. Intentá de nuevo.".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mensajes_del_listado() {
        assert_eq!(status(&Listing::Loading), Some(LOADING.into()));
        assert_eq!(status(&Listing::Retrying), Some(LOADING.into()));
        assert_eq!(status(&Listing::Loaded(vec![])), Some(EMPTY.into()));
        for (error, expected) in [
            (
                EntityError::TokenUnavailable,
                "No pude leer el llavero del sistema",
            ),
            (
                EntityError::MissingToken,
                "Falta el token de este cliente. Guárdalo con: akashic-desktop guardar-token",
            ),
            (
                EntityError::Rejected,
                "La API rechazó el token de este cliente",
            ),
            (
                EntityError::Network,
                "No pude cargar las entidades. Intentá de nuevo.",
            ),
            (
                EntityError::Http,
                "No pude cargar las entidades. Intentá de nuevo.",
            ),
            (
                EntityError::Body,
                "No pude cargar las entidades. Intentá de nuevo.",
            ),
        ] {
            assert_eq!(status(&Listing::Failed(error)), Some(expected.into()));
        }
    }
}
