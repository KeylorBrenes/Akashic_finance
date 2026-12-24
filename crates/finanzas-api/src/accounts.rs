use super::{
    AppState,
    entities::{normalize_address, unavailable},
    problem,
};
use axum::{
    Json,
    extract::{State, rejection::JsonRejection},
    http::StatusCode,
    response::Response,
};
use finanzas_contract::{Account, NewAccount, Problem};
use finanzas_store::CreateAccountError;
use std::sync::Arc;

const KINDS: [&str; 5] = [
    "savings",
    "checking",
    "credit_card",
    "debit_card",
    "digital_wallet",
];
const CURRENCIES: [&str; 2] = ["CRC", "USD"];
const ALIAS_MAX_CHARS: usize = 60;

#[utoipa::path(get, path = "/api/accounts", operation_id = "list_accounts",
    security(("bearer" = [])),
    responses(
        (status = 200, body = [Account]),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 503, body = Problem, content_type = "application/problem+json")
    )
)]
pub(super) async fn list(
    State(state): State<Arc<AppState>>,
) -> Result<Json<Vec<Account>>, Response> {
    let accounts = state.db.list_accounts().await.map_err(unavailable)?;
    Ok(Json(accounts.into_iter().map(contract).collect()))
}

#[utoipa::path(post, path = "/api/accounts", operation_id = "create_account",
    security(("bearer" = [])), request_body = NewAccount,
    responses(
        (status = 201, body = Account),
        (status = 400, body = Problem, content_type = "application/problem+json"),
        (status = 401, body = Problem, content_type = "application/problem+json"),
        (status = 409, body = Problem, content_type = "application/problem+json"),
        (status = 422, body = Problem, content_type = "application/problem+json"),
        (status = 503, body = Problem, content_type = "application/problem+json")
    )
)]
pub(super) async fn create(
    State(state): State<Arc<AppState>>,
    body: Result<Json<NewAccount>, JsonRejection>,
) -> Result<(StatusCode, Json<Account>), Response> {
    let Json(request) = body.map_err(|_| unreadable())?;
    let valid = validate(request).map_err(invalid)?;
    let created = state.db.create_account(valid).await;
    let account = created.map_err(rejection)?;
    Ok((StatusCode::CREATED, Json(contract(account))))
}

fn contract(account: finanzas_store::Account) -> Account {
    Account {
        id: account.id.to_string(),
        entity_id: account.entity_id.to_string(),
        alias: account.alias,
        kind: account.kind,
        currency: account.currency,
        last4: account.last4,
        mailbox: account.mailbox,
    }
}

#[derive(Debug, PartialEq)]
struct ValidationError {
    field: &'static str,
    detail: String,
}

fn error(field: &'static str, detail: impl Into<String>) -> ValidationError {
    ValidationError {
        field,
        detail: detail.into(),
    }
}

fn unknown_entity() -> ValidationError {
    error("entity_id", CreateAccountError::UnknownEntity.to_string())
}

/// Trims every field, where empty means absent, and reports the first invalid one.
fn validate(request: NewAccount) -> Result<finanzas_store::NewAccount, ValidationError> {
    let entity_id = request.entity_id.trim();
    if entity_id.is_empty() {
        return Err(error("entity_id", "Elegí la entidad de la cuenta."));
    }
    let alias = validate_alias(request.alias.trim())?;
    let kind = listed(&KINDS, &request.kind)
        .ok_or_else(|| error("kind", "Elegí el tipo de la cuenta."))?;
    let currency = listed(&CURRENCIES, &request.currency)
        .ok_or_else(|| error("currency", "Elegí la moneda de la cuenta."))?;
    let last4 = validate_last4(present(&request.last4), kind)?;
    let mailbox = present(&request.mailbox)
        .map(|written| {
            normalize_address(written)
                .ok_or_else(|| error("mailbox", format!("Revisá esta dirección: {written}")))
        })
        .transpose()?;
    // Last, as the database would report it: an id that is not a number names no entity.
    let entity_id = Some(entity_id)
        .filter(|id| id.bytes().all(|byte| byte.is_ascii_digit()))
        .and_then(|id| id.parse().ok())
        .ok_or_else(unknown_entity)?;
    Ok(finanzas_store::NewAccount {
        entity_id,
        alias: alias.into(),
        kind: kind.into(),
        currency: currency.into(),
        last4: last4.map(Into::into),
        mailbox,
    })
}

fn present(written: &Option<String>) -> Option<&str> {
    let trimmed = written.as_deref()?.trim();
    (!trimmed.is_empty()).then_some(trimmed)
}

fn listed(codes: &[&'static str], written: &str) -> Option<&'static str> {
    codes.iter().copied().find(|code| *code == written.trim())
}

fn validate_alias(alias: &str) -> Result<&str, ValidationError> {
    let rejected = if alias.is_empty() {
        "Escribí el alias de la cuenta."
    } else if alias.chars().count() > ALIAS_MAX_CHARS {
        "El alias admite hasta 60 caracteres."
    } else if alias.chars().any(char::is_control) {
        "El alias tiene caracteres que no se pueden guardar."
    } else {
        return Ok(alias);
    };
    Err(error("alias", rejected))
}

/// The message never repeats what was written: it may be a whole account or card number.
fn validate_last4<'a>(
    last4: Option<&'a str>,
    kind: &str,
) -> Result<Option<&'a str>, ValidationError> {
    let rejected = match last4 {
        None if kind == "digital_wallet" => return Ok(None),
        None => "Escribí los últimos 4 dígitos. Solo una billetera digital puede no tenerlos.",
        Some(digits) if digits.len() == 4 && digits.bytes().all(|byte| byte.is_ascii_digit()) => {
            return Ok(last4);
        }
        Some(_) => "Escribí solo los últimos 4 dígitos.",
    };
    Err(error("last4", rejected))
}

fn unreadable() -> Response {
    problem::response(
        StatusCode::BAD_REQUEST,
        "about:blank",
        "Solicitud ilegible",
        "El cuerpo debe ser JSON con los datos de la cuenta.",
    )
}

fn invalid(error: ValidationError) -> Response {
    problem::response_with_field(
        StatusCode::UNPROCESSABLE_ENTITY,
        "https://akashic.local/problems/invalid-account",
        "Cuenta no válida",
        &error.detail,
        Some(error.field),
    )
}

fn rejection(error: CreateAccountError) -> Response {
    let (kind, title, field) = match error {
        CreateAccountError::UnknownEntity => return invalid(unknown_entity()),
        CreateAccountError::Database(cause) => return unavailable(cause),
        CreateAccountError::AliasTaken => (
            "https://akashic.local/problems/alias-conflict",
            "Alias en uso",
            "alias",
        ),
        CreateAccountError::AccountTaken => (
            "https://akashic.local/problems/account-conflict",
            "Cuenta repetida",
            "last4",
        ),
    };
    problem::response_with_field(
        StatusCode::CONFLICT,
        kind,
        title,
        &error.to_string(),
        Some(field),
    )
}

#[cfg(test)]
mod tests {
    use super::{KINDS, NewAccount, validate};
    use proptest::prelude::*;

    fn request(last4: Option<String>, kind: &str) -> NewAccount {
        NewAccount {
            entity_id: "1".into(),
            alias: "Planilla".into(),
            kind: kind.into(),
            currency: "CRC".into(),
            last4,
            mailbox: None,
        }
    }

    proptest! {
        #[test]
        fn validar_texto_arbitrario_no_entra_en_panico(
            (entity_id, alias, kind, currency) in any::<(String, String, String, String)>(),
            (last4, mailbox) in any::<(Option<String>, Option<String>)>(),
        ) {
            let _ = validate(NewAccount { entity_id, alias, kind, currency, last4, mailbox });
        }

        #[test]
        fn last4_solo_admite_cuatro_cifras_ascii(
            written in "[ \t]{0,2}([0-9]{3,5}|[0-9a-z١٢ .+-]{1,6})[ \t]{0,2}",
        ) {
            let digits = written.trim();
            let expected = digits.len() == 4 && digits.chars().all(|c| c.is_ascii_digit());
            let result = validate(request(Some(written.clone()), "savings"));
            prop_assert_eq!(result.is_ok(), expected);
        }

        #[test]
        fn un_resultado_valido_vuelve_a_validarse_igual(
            entity_id in " ?[0-9]{1,9} ?",
            alias in " {0,2}[a-zA-ZáÉñ0-9 .-]{1,58} {0,2}",
            kind in prop::sample::select(&KINDS[..]),
            currency in " ?(CRC|USD) ?",
            last4 in " ?[0-9]{4} ?",
            mailbox in prop::option::of(" ?[A-Za-z0-9]{1,8}@[A-Za-z0-9]{1,8} ?"),
        ) {
            let written = NewAccount {
                entity_id, alias, kind: kind.into(), currency, last4: Some(last4), mailbox,
            };
            let Ok(first) = validate(written) else {
                // Only an alias made of spaces is rejected here.
                return Err(TestCaseError::reject("blank alias"));
            };
            let again = validate(NewAccount {
                entity_id: first.entity_id.to_string(),
                alias: first.alias.clone(),
                kind: first.kind.clone(),
                currency: first.currency.clone(),
                last4: first.last4.clone(),
                mailbox: first.mailbox.clone(),
            });
            prop_assert_eq!(again, Ok(first));
        }
    }
}
