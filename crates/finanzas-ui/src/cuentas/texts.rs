use super::state::{Listing, Submission};
use crate::api::entities::EntityError;

pub(crate) const TITLE: &str = "Cuentas y entidades";
pub(crate) const PRIVACY: &str = "Tus cuentas son privadas. No tengo acceso a ellas.";
pub(crate) const RETRY: &str = "Reintentar";
pub(crate) const LOADING: &str = "Cargando…";
pub(crate) const EMPTY: &str = "Todavía no hay entidades.";
pub(crate) const ENTITY: &str = "Entidad";
pub(crate) const ADD: &str = "Agregar entidad";
pub(crate) const FORM_TITLE: &str = "Nueva entidad";
pub(crate) const NAME: &str = "Nombre";
pub(crate) const SENDERS: &str = "Remitentes";
pub(crate) const SENDERS_HINT: &str = "Una dirección por línea.";
pub(crate) const SAVE: &str = "Guardar";
pub(crate) const CANCEL: &str = "Cancelar";
pub(crate) const SAVING: &str = "Guardando…";
pub(crate) const NAME_REQUIRED: &str = "Escribí el nombre de la entidad.";
const SAVE_FAILED: &str = "No pude guardar la entidad. Intentá de nuevo.";

pub(crate) fn saved(name: &str) -> String {
    format!("Entidad registrada: {name}")
}

pub(crate) fn form_status(state: &Submission) -> Option<String> {
    match state {
        Submission::Idle => None,
        Submission::Saving => Some(SAVING.into()),
        Submission::Failed(message) => Some(message.clone()),
    }
}

pub(crate) fn save_error(error: &EntityError) -> String {
    match error {
        EntityError::Network | EntityError::Http | EntityError::Body => SAVE_FAILED.into(),
        EntityError::Invalid(detail) | EntityError::Conflict(detail) => detail.clone(),
        EntityError::TokenUnavailable | EntityError::MissingToken | EntityError::Rejected => {
            error_message(error)
        }
    }
}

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
    fn mensajes_del_formulario() {
        assert_eq!(form_status(&Submission::Idle), None);
        assert_eq!(form_status(&Submission::Saving), Some(SAVING.into()));
        assert_eq!(
            form_status(&Submission::Failed("x".into())),
            Some("x".into())
        );
        assert_eq!(saved("Banco"), "Entidad registrada: Banco");
        for error in [EntityError::Network, EntityError::Http, EntityError::Body] {
            assert_eq!(save_error(&error), SAVE_FAILED);
        }
        assert_eq!(
            save_error(&EntityError::Rejected),
            "La API rechazó el token de este cliente"
        );
        assert_eq!(
            save_error(&EntityError::MissingToken),
            error_message(&EntityError::MissingToken)
        );
        assert_eq!(
            save_error(&EntityError::TokenUnavailable),
            "No pude leer el llavero del sistema"
        );
        assert_eq!(save_error(&EntityError::Conflict("c".into())), "c");
        assert_eq!(save_error(&EntityError::Invalid("i".into())), "i");
    }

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
