use super::entities::{self, ApiError};
use crate::token::TokenSource;
use finanzas_contract::{Account, Entity, NewAccount};
use reqwest::{Method, StatusCode, blocking::RequestBuilder};

/// What the accounts screen lists.
#[derive(Debug, PartialEq)]
pub(crate) struct Book {
    pub(crate) entities: Vec<Entity>,
    pub(crate) accounts: Vec<Account>,
}

/// Which query of `load` failed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Source {
    Entities,
    Accounts,
}

pub(crate) fn list(base_url: &str, token: &dyn TokenSource) -> Result<Vec<Account>, ApiError> {
    let response = entities::send(base_url, token, Method::GET, "accounts", |request| request)?;
    match response.status() {
        StatusCode::OK => response.json().map_err(|_| ApiError::Body),
        StatusCode::UNAUTHORIZED => Err(ApiError::Rejected),
        _ => Err(ApiError::Http),
    }
}

pub(crate) fn create(
    base_url: &str,
    token: &dyn TokenSource,
    account: &NewAccount,
) -> Result<Account, ApiError> {
    let request = |request: RequestBuilder| request.json(account);
    let response = entities::send(base_url, token, Method::POST, "accounts", request)?;
    let accepted = entities::created(response)?;
    accepted.json().map_err(|_| ApiError::Body)
}

/// Lists the entities and then their accounts, which cannot exist without an entity.
pub(crate) fn load(base_url: &str, token: &dyn TokenSource) -> Result<Book, (Source, ApiError)> {
    let entities = entities::list(base_url, token).map_err(|e| (Source::Entities, e))?;
    let accounts = if entities.is_empty() {
        Vec::new()
    } else {
        list(base_url, token).map_err(|e| (Source::Accounts, e))?
    };
    Ok(Book { entities, accounts })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{
        entities::tests::Source as Token,
        health::tests::{Reply, serve},
    };

    const ENTITIES: &str = r#"[{"id":"7","name":"Banco","senders":["a@b.c"]}]"#;
    const ACCOUNTS: &str = r#"[{"id":"1","entity_id":"7","alias":"Diaria","kind":"savings",
"currency":"CRC","last4":"4821","mailbox":null}]"#;

    fn get(path: &str, code: u16, body: &'static str) -> Reply {
        Reply::new("GET", path, code, body)
    }

    fn banco() -> Entity {
        Entity {
            id: "7".into(),
            name: "Banco".into(),
            senders: vec!["a@b.c".into()],
        }
    }

    fn diaria() -> Account {
        Account {
            id: "1".into(),
            entity_id: "7".into(),
            alias: "Diaria".into(),
            kind: "savings".into(),
            currency: "CRC".into(),
            last4: Some("4821".into()),
            mailbox: None,
        }
    }

    #[test]
    fn pide_las_entidades_y_despues_las_cuentas() {
        let (url, stop) = serve(vec![
            get("entities", 200, ENTITIES),
            get("accounts", 200, ACCOUNTS),
        ]);
        let loaded = load(&url, &Token::new(Some("abc")));
        let expected = Book {
            entities: vec![banco()],
            accounts: vec![diaria()],
        };
        assert_eq!(loaded, Ok(expected));
        let seen = stop();
        let paths: Vec<_> = seen.iter().map(|s| s.path.as_str()).collect();
        assert_eq!(paths, ["/api/entities", "/api/accounts"]);
        assert_eq!(seen[1].auth.as_deref(), Some("Bearer abc"));
    }

    #[test]
    fn envia_el_alta_tal_cual_y_clasifica_cada_respuesta() {
        let input = NewAccount {
            entity_id: String::new(),
            alias: "  Diaria ".into(),
            kind: String::new(),
            currency: "CRC".into(),
            last4: Some(String::new()),
            mailbox: Some(String::new()),
        };
        let sent = concat!(
            r#"{"entity_id":"","alias":"  Diaria ","kind":"","#,
            r#""currency":"CRC","last4":"","mailbox":""}"#
        );
        let created = &ACCOUNTS[1..ACCOUNTS.len() - 1];
        let invalid = r#"{"type":"x/invalid-account","title":"t","status":422,
"detail":"Elegí el tipo de la cuenta.","field":"kind"}"#;
        let conflict = r#"{"type":"x/alias-conflict","title":"t","status":409,
"detail":"Alias repetido.","field":"alias"}"#;
        let field = |name: &str| Some(name.to_string());
        for (code, body, expected) in [
            (201, created, Ok(diaria())),
            (201, "texto", Err(ApiError::Body)),
            (401, "", Err(ApiError::Rejected)),
            (
                409,
                conflict,
                Err(ApiError::Conflict("Alias repetido.".into(), field("alias"))),
            ),
            (
                422,
                invalid,
                Err(ApiError::Invalid(
                    "Elegí el tipo de la cuenta.".into(),
                    field("kind"),
                )),
            ),
            (503, "", Err(ApiError::Http)),
        ] {
            let (url, stop) = serve(vec![Reply::new("POST", "accounts", code, body)]);
            assert_eq!(create(&url, &Token::new(Some("abc")), &input), expected);
            let seen = stop();
            assert_eq!(seen[0].path, "/api/accounts");
            assert_eq!(seen[0].auth.as_deref(), Some("Bearer abc"));
            assert_eq!(seen[0].body, sent);
        }
    }

    #[test]
    fn sin_entidades_no_pide_las_cuentas() {
        let (url, stop) = serve(vec![get("entities", 200, "[]")]);
        let loaded = load(&url, &Token::new(Some("abc")));
        let expected = Book {
            entities: vec![],
            accounts: vec![],
        };
        assert_eq!(loaded, Ok(expected));
        assert_eq!(stop().len(), 1);
    }

    #[test]
    fn cada_fallo_dice_que_consulta_fallo_y_no_sigue() {
        for (replies, expected) in [
            (
                vec![get("entities", 500, "")],
                (Source::Entities, ApiError::Http),
            ),
            (
                vec![get("entities", 200, ENTITIES), get("accounts", 401, "")],
                (Source::Accounts, ApiError::Rejected),
            ),
            (
                vec![get("entities", 200, ENTITIES), get("accounts", 503, "")],
                (Source::Accounts, ApiError::Http),
            ),
            (
                vec![get("entities", 200, ENTITIES), get("accounts", 200, "x")],
                (Source::Accounts, ApiError::Body),
            ),
        ] {
            let count = replies.len();
            let (url, stop) = serve(replies);
            assert_eq!(load(&url, &Token::new(Some("abc"))), Err(expected));
            assert_eq!(stop().len(), count);
        }
    }
}
