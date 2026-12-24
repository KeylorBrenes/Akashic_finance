use super::client::client;
use crate::token::TokenSource;
use finanzas_contract::{Entity, NewEntity, Problem};
use reqwest::{
    Method, StatusCode,
    blocking::{RequestBuilder, Response},
};

#[derive(Debug, PartialEq)]
pub(crate) enum ApiError {
    TokenUnavailable,
    MissingToken,
    Rejected,
    Network,
    Invalid(String, Option<String>),
    Conflict(String, Option<String>),
    Http,
    Body,
}

pub(crate) fn list(base_url: &str, source: &dyn TokenSource) -> Result<Vec<Entity>, ApiError> {
    let response = send(base_url, source, Method::GET, "entities", |request| request)?;
    match response.status() {
        StatusCode::OK => response.json().map_err(|_| ApiError::Body),
        StatusCode::UNAUTHORIZED => Err(ApiError::Rejected),
        _ => Err(ApiError::Http),
    }
}

pub(crate) fn create(
    base_url: &str,
    source: &dyn TokenSource,
    entity: &NewEntity,
) -> Result<Entity, ApiError> {
    let request = |request: RequestBuilder| request.json(entity);
    let response = send(base_url, source, Method::POST, "entities", request)?;
    created(response)?.json().map_err(|_| ApiError::Body)
}

/// The answer to a registration when it was accepted; otherwise why it was not.
pub(super) fn created(response: Response) -> Result<Response, ApiError> {
    match response.status() {
        StatusCode::CREATED => Ok(response),
        StatusCode::UNAUTHORIZED => Err(ApiError::Rejected),
        StatusCode::UNPROCESSABLE_ENTITY => {
            let problem = problem(response)?;
            Err(ApiError::Invalid(problem.detail, problem.field))
        }
        StatusCode::CONFLICT => {
            let problem = problem(response)?;
            Err(ApiError::Conflict(problem.detail, problem.field))
        }
        _ => Err(ApiError::Http),
    }
}

pub(super) fn send(
    base_url: &str,
    source: &dyn TokenSource,
    method: Method,
    resource: &str,
    body: impl FnOnce(RequestBuilder) -> RequestBuilder,
) -> Result<Response, ApiError> {
    let token = source
        .read()
        .map_err(|_| ApiError::TokenUnavailable)?
        .filter(|value| !value.is_empty())
        .ok_or(ApiError::MissingToken)?;
    let client = client().map_err(|_| ApiError::Network)?;
    let request = client
        .request(method, format!("{base_url}/api/{resource}"))
        .bearer_auth(token);
    body(request).send().map_err(|_| ApiError::Network)
}

fn problem(response: Response) -> Result<Problem, ApiError> {
    response.json().map_err(|_| ApiError::Body)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        api::health::tests::{Reply, serve},
        token::TokenUnavailable,
    };
    use std::sync::Mutex;

    pub(crate) struct Source(pub(crate) Mutex<Option<&'static str>>);

    impl Source {
        pub(crate) fn new(value: Option<&'static str>) -> Self {
            Self(Mutex::new(value))
        }
    }

    impl TokenSource for Source {
        fn read(&self) -> Result<Option<String>, TokenUnavailable> {
            self.0
                .lock()
                .unwrap()
                .map(|value| Ok(Some(value.into())))
                .unwrap_or(Err(TokenUnavailable))
        }
    }

    struct Absent;

    impl TokenSource for Absent {
        fn read(&self) -> Result<Option<String>, TokenUnavailable> {
            Ok(None)
        }
    }

    fn reply(method: &'static str, code: u16, body: &'static str) -> Reply {
        Reply::new(method, "entities", code, body)
    }

    #[test]
    fn consulta_el_listado_y_decodifica_respuestas() {
        let entity = Entity {
            id: "7".into(),
            name: "Banco".into(),
            senders: vec!["a@b.c".into()],
        };
        let ok = r#"[{"id":"7","name":"Banco","senders":["a@b.c"]}]"#;
        for (code, body, expected) in [
            (200, ok, Ok(vec![entity])),
            (401, "", Err(ApiError::Rejected)),
            (500, "", Err(ApiError::Http)),
            (200, "texto", Err(ApiError::Body)),
            (200, r#"{"id":"7"}"#, Err(ApiError::Body)),
        ] {
            let (url, stop) = serve(vec![reply("GET", code, body)]);
            let source = Source::new(Some("abc"));
            assert_eq!(list(&url, &source), expected);
            let seen = stop();
            assert_eq!(
                (seen[0].method.as_str(), seen[0].path.as_str()),
                ("GET", "/api/entities")
            );
            assert_eq!(seen[0].auth.as_deref(), Some("Bearer abc"));
        }
    }

    #[test]
    fn lee_el_token_en_cada_operacion_y_rechaza_los_errores_locales() {
        let (url, stop) = serve(vec![reply("GET", 200, "[]"), reply("GET", 401, "")]);
        let source = Source::new(None);
        assert_eq!(list(&url, &source), Err(ApiError::TokenUnavailable));
        *source.0.lock().unwrap() = Some("");
        assert_eq!(list(&url, &source), Err(ApiError::MissingToken));
        *source.0.lock().unwrap() = Some("abc");
        assert_eq!(list(&url, &source), Ok(vec![]));
        *source.0.lock().unwrap() = Some("otro");
        assert_eq!(list(&url, &source), Err(ApiError::Rejected));
        let seen = stop();
        assert_eq!(seen.len(), 2);
        assert_eq!(seen[0].auth.as_deref(), Some("Bearer abc"));
        assert_eq!(seen[1].auth.as_deref(), Some("Bearer otro"));
    }

    #[test]
    fn sin_token_guardado_no_consulta() {
        let (url, stop) = serve(vec![]);
        assert_eq!(list(&url, &Absent), Err(ApiError::MissingToken));
        assert!(stop().is_empty());
    }

    #[test]
    fn conexion_rechazada() {
        assert_eq!(
            list("http://127.0.0.1:1", &Source::new(Some("abc"))),
            Err(ApiError::Network)
        );
    }

    #[test]
    fn registra_entidad_y_decodifica_problemas() {
        let input = NewEntity {
            name: "Banco".into(),
            senders: vec!["a@b.c".into()],
        };
        let ok = Entity {
            id: "9".into(),
            name: "Banco".into(),
            senders: vec!["a@b.c".into()],
        };
        let created = r#"{"id":"9","name":"Banco","senders":["a@b.c"]}"#;
        let invalid = r#"{"type":"https://akashic.local/problems/invalid-entity",
"title":"Entidad no válida","status":422,"detail":"Revisá esta dirección: x","field":"senders"}"#;
        let conflict = r#"{"type":"https://akashic.local/problems/sender-conflict",
"title":"Remitente en uso","status":409,
"detail":"La dirección a@b.c ya pertenece a otra entidad."}"#;
        for (code, body, expected) in [
            (201, created, Ok(ok)),
            (401, "", Err(ApiError::Rejected)),
            (
                422,
                invalid,
                Err(ApiError::Invalid(
                    "Revisá esta dirección: x".into(),
                    Some("senders".into()),
                )),
            ),
            (
                409,
                conflict,
                Err(ApiError::Conflict(
                    "La dirección a@b.c ya pertenece a otra entidad.".into(),
                    None,
                )),
            ),
            (503, "", Err(ApiError::Http)),
            (201, "texto", Err(ApiError::Body)),
            (409, "texto", Err(ApiError::Body)),
        ] {
            let (url, stop) = serve(vec![reply("POST", code, body)]);
            assert_eq!(create(&url, &Source::new(Some("abc")), &input), expected);
            let seen = stop();
            assert_eq!(
                (seen[0].method.as_str(), seen[0].path.as_str()),
                ("POST", "/api/entities")
            );
            assert_eq!(seen[0].auth.as_deref(), Some("Bearer abc"));
            assert_eq!(seen[0].body, r#"{"name":"Banco","senders":["a@b.c"]}"#);
        }
    }
}
