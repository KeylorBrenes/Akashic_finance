use super::state::{Listing, Submission};
use crate::api::{accounts::Source, entities::ApiError};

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
/// Names the accounts table when it takes the focus.
pub(crate) const TABLE: &str = "Cuentas";
pub(crate) const ADD_ACCOUNT: &str = "Agregar cuenta";
pub(crate) const ACCOUNT_FORM_TITLE: &str = "Nueva cuenta";
pub(crate) const ALIAS: &str = "Alias";
pub(crate) const KIND: &str = "Tipo";
pub(crate) const CURRENCY: &str = "Moneda";
pub(crate) const LAST4: &str = "Últimos 4";
pub(crate) const MAILBOX: &str = "Buzón (opcional)";
pub(crate) const CHOOSE: &str = "Elegí";
pub(crate) const COLUMNS: [&str; 7] = [ENTITY, ALIAS, KIND, CURRENCY, LAST4, "Buzón", SENDERS];
pub(crate) const MISSING: &str = "—";
pub(crate) const SENDERS_HINT: &str = "Una dirección por línea.";
pub(crate) const SAVE: &str = "Guardar";
pub(crate) const CANCEL: &str = "Cancelar";
pub(crate) const SAVING: &str = "Guardando…";
pub(crate) const DISCARD_ACCOUNT: &str = "¿Descartar esta cuenta?";
pub(crate) const DISCARD_ENTITY: &str = "¿Descartar esta entidad?";
pub(crate) const DISCARD_WARNING: &str = "Se pierde lo que escribiste.";
pub(crate) const DISCARD: &str = "Descartar";
pub(crate) const SAVE_FAILED: &str = "No pude guardar la entidad. Intentá de nuevo.";
pub(crate) const ACCOUNT_SAVE_FAILED: &str = "No pude guardar la cuenta. Intentá de nuevo.";

pub(crate) fn saved(name: &str) -> String {
    format!("Entidad registrada: {name}")
}

pub(crate) fn account_saved(alias: &str) -> String {
    format!("Cuenta registrada: {alias}")
}

pub(crate) fn kind_name(kind: &str) -> &str {
    match kind {
        "savings" => "Ahorro",
        "checking" => "Corriente",
        "credit_card" => "Crédito",
        "debit_card" => "Débito",
        "digital_wallet" => "Billetera digital",
        other => other,
    }
}

pub(crate) fn form_status(state: &Submission) -> Option<String> {
    match state {
        Submission::Idle => None,
        Submission::Saving => Some(SAVING.into()),
        Submission::Failed(message) => Some(message.clone()),
    }
}

/// `failed` says what could not be saved.
pub(crate) fn save_error(error: &ApiError, failed: &str) -> String {
    match error {
        ApiError::Network | ApiError::Http | ApiError::Body => failed.into(),
        ApiError::Invalid(detail, _) | ApiError::Conflict(detail, _) => detail.clone(),
        ApiError::TokenUnavailable | ApiError::MissingToken | ApiError::Rejected => {
            error_message(Source::Entities, error)
        }
    }
}

pub(crate) fn status(state: &Listing) -> Option<String> {
    match state {
        Listing::Loading | Listing::Retrying => Some(LOADING.into()),
        Listing::Failed(source, error) => Some(error_message(*source, error)),
        Listing::Loaded(book) if book.entities.is_empty() => Some(EMPTY.into()),
        Listing::Loaded(_) => None,
    }
}

fn error_message(source: Source, error: &ApiError) -> String {
    match error {
        ApiError::TokenUnavailable => "No pude leer el llavero del sistema".into(),
        ApiError::MissingToken => {
            "Falta el token de este cliente. Guárdalo con: akashic-desktop guardar-token".into()
        }
        ApiError::Rejected => "La API rechazó el token de este cliente".into(),
        _ => match source {
            Source::Entities => "No pude cargar las entidades. Intentá de nuevo.".into(),
            Source::Accounts => "No pude cargar las cuentas. Intentá de nuevo.".into(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::accounts::Book;

    #[test]
    fn nombra_cada_tipo_y_deja_tal_cual_el_desconocido() {
        for (kind, name) in [
            ("savings", "Ahorro"),
            ("checking", "Corriente"),
            ("credit_card", "Crédito"),
            ("debit_card", "Débito"),
            ("digital_wallet", "Billetera digital"),
            ("Savings", "Savings"),
        ] {
            assert_eq!(kind_name(kind), name);
        }
    }

    #[test]
    fn mensajes_del_formulario() {
        assert_eq!(form_status(&Submission::Idle), None);
        assert_eq!(form_status(&Submission::Saving), Some(SAVING.into()));
        assert_eq!(
            form_status(&Submission::Failed("x".into())),
            Some("x".into())
        );
        assert_eq!(saved("Banco"), "Entidad registrada: Banco");
        for error in [ApiError::Network, ApiError::Http, ApiError::Body] {
            assert_eq!(save_error(&error, SAVE_FAILED), SAVE_FAILED);
            assert_eq!(save_error(&error, ACCOUNT_SAVE_FAILED), ACCOUNT_SAVE_FAILED);
        }
        assert_eq!(
            save_error(&ApiError::Rejected, ACCOUNT_SAVE_FAILED),
            "La API rechazó el token de este cliente"
        );
        assert_eq!(
            save_error(&ApiError::MissingToken, SAVE_FAILED),
            error_message(Source::Entities, &ApiError::MissingToken)
        );
        assert_eq!(
            save_error(&ApiError::TokenUnavailable, SAVE_FAILED),
            "No pude leer el llavero del sistema"
        );
        let conflict = ApiError::Conflict("c".into(), None);
        assert_eq!(save_error(&conflict, SAVE_FAILED), "c");
        let invalid = ApiError::Invalid("i".into(), None);
        assert_eq!(save_error(&invalid, SAVE_FAILED), "i");
        assert_eq!(account_saved("Diaria"), "Cuenta registrada: Diaria");
    }

    #[test]
    fn mensajes_del_listado() {
        assert_eq!(status(&Listing::Loading), Some(LOADING.into()));
        assert_eq!(status(&Listing::Retrying), Some(LOADING.into()));
        let empty = Book {
            entities: vec![],
            accounts: vec![],
        };
        assert_eq!(status(&Listing::Loaded(empty)), Some(EMPTY.into()));
        for (error, expected) in [
            (
                ApiError::TokenUnavailable,
                "No pude leer el llavero del sistema",
            ),
            (
                ApiError::MissingToken,
                "Falta el token de este cliente. Guárdalo con: akashic-desktop guardar-token",
            ),
            (
                ApiError::Rejected,
                "La API rechazó el token de este cliente",
            ),
            (
                ApiError::Network,
                "No pude cargar las entidades. Intentá de nuevo.",
            ),
            (
                ApiError::Http,
                "No pude cargar las entidades. Intentá de nuevo.",
            ),
            (
                ApiError::Body,
                "No pude cargar las entidades. Intentá de nuevo.",
            ),
        ] {
            let failed = Listing::Failed(Source::Entities, error);
            assert_eq!(status(&failed), Some(expected.into()));
        }
        let accounts = "No pude cargar las cuentas. Intentá de nuevo.";
        for (error, expected) in [
            (ApiError::Network, accounts),
            (ApiError::Http, accounts),
            (ApiError::Body, accounts),
            (
                ApiError::Rejected,
                "La API rechazó el token de este cliente",
            ),
        ] {
            let failed = Listing::Failed(Source::Accounts, error);
            assert_eq!(status(&failed), Some(expected.into()));
        }
    }
}
