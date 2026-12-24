use super::{AppState, problem};
use axum::{
    Json,
    extract::{State, rejection::JsonRejection},
    http::StatusCode,
    response::Response,
};
use finanzas_contract::{Entity, NewEntity, Problem};
use finanzas_store::{CreateEntityError, DbError};
use std::{collections::BTreeSet, sync::Arc};

const NO_SENDERS: &str = "Agregá al menos un remitente.";

/// A request that passed validation: trimmed name and normalized, distinct senders.
struct ValidEntity {
    name: String,
    senders: Vec<String>,
}

#[utoipa::path(get, path = "/api/entities", security(("bearer" = [])), responses(
    (status = 200, body = [Entity]),
    (status = 401, body = Problem, content_type = "application/problem+json"),
    (status = 503, body = Problem, content_type = "application/problem+json")
))]
pub(super) async fn list(
    State(state): State<Arc<AppState>>,
) -> Result<Json<Vec<Entity>>, Response> {
    let entities = state.db.list_entities().await.map_err(unavailable)?;
    Ok(Json(entities.into_iter().map(contract).collect()))
}

#[utoipa::path(post, path = "/api/entities", security(("bearer" = [])), request_body = NewEntity,
    responses(
        (status = 201, body = Entity),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 409, body = Problem, content_type = "application/problem+json"),
        (status = 422, body = Problem, content_type = "application/problem+json"),
        (status = 503, body = Problem, content_type = "application/problem+json")
    )
)]
pub(super) async fn create(
    State(state): State<Arc<AppState>>,
    body: Result<Json<NewEntity>, JsonRejection>,
) -> Result<(StatusCode, Json<Entity>), Response> {
    let Json(request) = body.map_err(|_| unreadable())?;
    let valid = validate(request).map_err(invalid)?;
    let created = state.db.create_entity(&valid.name, &valid.senders).await;
    let entity = created.map_err(|error| match error {
        CreateEntityError::NoSenders => invalid(sender_error(NO_SENDERS.into())),
        CreateEntityError::SenderTaken(address) => conflict(&address),
        CreateEntityError::Database(cause) => unavailable(cause),
    })?;
    Ok((StatusCode::CREATED, Json(contract(entity))))
}

fn contract(entity: finanzas_store::Entity) -> Entity {
    Entity {
        id: entity.id.to_string(),
        name: entity.name,
        senders: entity.senders,
    }
}

struct ValidationError {
    field: &'static str,
    detail: String,
}

fn sender_error(detail: String) -> ValidationError {
    ValidationError {
        field: "senders",
        detail,
    }
}

fn validate(request: NewEntity) -> Result<ValidEntity, ValidationError> {
    let name = request.name.trim();
    // Postgres text cannot hold a NUL.
    if name.is_empty() || name.contains('\0') {
        return Err(ValidationError {
            field: "name",
            detail: "Escribí el nombre de la entidad.".into(),
        });
    }
    if request.senders.is_empty() {
        return Err(sender_error(NO_SENDERS.into()));
    }
    let mut senders = BTreeSet::new();
    for written in &request.senders {
        let address = normalize_address(written).ok_or_else(|| {
            sender_error(match written.trim() {
                "" => "Completá la dirección del remitente.".into(),
                rejected => format!("Revisá esta dirección: {rejected}"),
            })
        })?;
        if let Some(repeated) = senders.replace(address) {
            let detail = format!("La dirección {repeated} está repetida.");
            return Err(sender_error(detail));
        }
    }
    Ok(ValidEntity {
        name: name.into(),
        senders: senders.into_iter().collect(),
    })
}

/// The form a sender is compared and stored in, or `None` if it is not a plain ASCII mailbox.
/// The whole address takes up to 254 bytes, which also keeps it within a key, and each domain
/// label up to 63. The local part has no limit of its own.
pub(super) fn normalize_address(written: &str) -> Option<String> {
    let address = written.trim().to_ascii_lowercase();
    let (local, domain) = address.split_once('@')?;
    let valid =
        address.len() <= 254 && local.split('.').all(is_atom) && domain.split('.').all(is_label);
    valid.then_some(address)
}

fn is_atom(atom: &str) -> bool {
    let allowed = |byte: u8| byte.is_ascii_alphanumeric() || b"!#$%&'*+-/=?^_`{|}~".contains(&byte);
    !atom.is_empty() && atom.bytes().all(allowed)
}

fn is_label(label: &str) -> bool {
    let allowed = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
    (1..=63).contains(&label.len())
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label.bytes().all(allowed)
}

fn unreadable() -> Response {
    problem::response(
        StatusCode::BAD_REQUEST,
        "about:blank",
        "Solicitud ilegible",
        "El cuerpo debe ser JSON con «name» y «senders».",
    )
}

fn invalid(error: ValidationError) -> Response {
    problem::response_with_field(
        StatusCode::UNPROCESSABLE_ENTITY,
        "https://akashic.local/problems/invalid-entity",
        "Entidad no válida",
        &error.detail,
        Some(error.field),
    )
}

fn conflict(address: &str) -> Response {
    problem::response(
        StatusCode::CONFLICT,
        "https://akashic.local/problems/sender-conflict",
        "Remitente en uso",
        &format!("La dirección {address} ya pertenece a otra entidad."),
    )
}

pub(super) fn unavailable(error: DbError) -> Response {
    tracing::warn!(%error, "No se pudo completar la operación con entidades");
    problem::response(
        StatusCode::SERVICE_UNAVAILABLE,
        "about:blank",
        "Servicio no disponible",
        "No se pudo completar la operación. Intentá de nuevo.",
    )
}

#[cfg(test)]
mod tests {
    use super::{NewEntity, normalize_address, validate};
    use proptest::prelude::*;

    #[test]
    fn solo_admite_buzones_ascii_simples() {
        let largo = format!("{}@b", "a".repeat(253));
        let etiqueta = format!("a@{}", "b".repeat(64));
        for address in ["a@b", "a.b+c_d@mail-1.example.com", &largo[1..]] {
            assert!(normalize_address(address).is_some(), "{address}");
        }
        for address in [
            "", "a", "@b", "a@", "a@@b", "a@b@c", "a b@c", "a@b c", "a\t@b", "á@b", "a@ñ", "<a@b>",
            "x<a@b>", "a@b,c@d", "\"a\"@b", ".a@b", "a.@b", "a..b@c", "a@.b", "a@b.", "a@b..c",
            "a@-b", "a@b-", "a@b_c", &largo, &etiqueta,
        ] {
            assert!(normalize_address(address).is_none(), "{address}");
        }
    }

    proptest! {
        #[test]
        fn normalizar_es_idempotente(written in "[ \t]?[A-Za-z0-9.+-]{1,9}@[A-Za-z0-9.-]{1,9} ?") {
            if let Some(address) = normalize_address(&written) {
                prop_assert_eq!(normalize_address(&address), Some(address.clone()));
            }
        }

        #[test]
        fn las_variantes_de_una_direccion_dan_el_mismo_valor(
            address in "[a-z0-9]{1,8}@[a-z0-9]{1,8}\\.[a-z]{2,4}",
            (before, after) in ("[ \t]{0,3}", "[ \t]{0,3}"),
        ) {
            let variant = format!("{before}{}{after}", address.to_ascii_uppercase());
            prop_assert_eq!(normalize_address(&variant), Some(address));
        }

        #[test]
        fn validar_texto_arbitrario_no_entra_en_panico(
            name in any::<String>(),
            senders in prop::collection::vec(any::<String>(), 0..4),
        ) {
            let _ = validate(NewEntity { name, senders });
        }
    }
}
