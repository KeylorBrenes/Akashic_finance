use crate::token::TokenSource;
use finanzas_contract::{Entity, NewEntity, Problem};
use reqwest::{
    Method, StatusCode,
    blocking::{Client, Response},
    redirect::Policy,
};
use std::time::Duration;

#[derive(Debug, PartialEq)]
pub(crate) enum EntityError {
    TokenUnavailable,
    MissingToken,
    Rejected,
    Network,
    Invalid(String),
    Conflict(String),
    Http,
    Body,
}

pub(crate) fn list(base_url: &str, source: &dyn TokenSource) -> Result<Vec<Entity>, EntityError> {
    let response = send(base_url, source, Method::GET, None)?;
    match response.status() {
        StatusCode::OK => response.json().map_err(|_| EntityError::Body),
        StatusCode::UNAUTHORIZED => Err(EntityError::Rejected),
        _ => Err(EntityError::Http),
    }
}

// The entity form of TASK-003 consumes the POST client.
#[allow(dead_code)]
pub(crate) fn create(
    base_url: &str,
    source: &dyn TokenSource,
    entity: &NewEntity,
) -> Result<Entity, EntityError> {
    let response = send(base_url, source, Method::POST, Some(entity))?;
    match response.status() {
        StatusCode::CREATED => response.json().map_err(|_| EntityError::Body),
        StatusCode::UNAUTHORIZED => Err(EntityError::Rejected),
        StatusCode::UNPROCESSABLE_ENTITY => Err(EntityError::Invalid(problem(response)?)),
        StatusCode::CONFLICT => Err(EntityError::Conflict(problem(response)?)),
        _ => Err(EntityError::Http),
    }
}

fn send(
    base_url: &str,
    source: &dyn TokenSource,
    method: Method,
    entity: Option<&NewEntity>,
) -> Result<Response, EntityError> {
    let token = source
        .read()
        .map_err(|_| EntityError::TokenUnavailable)?
        .filter(|value| !value.is_empty())
        .ok_or(EntityError::MissingToken)?;
    let client = Client::builder()
        .timeout(Duration::from_secs(3))
        .redirect(Policy::none())
        .build()
        .map_err(|_| EntityError::Network)?;
    let request = client
        .request(method, format!("{base_url}/api/entities"))
        .bearer_auth(token);
    let request = match entity {
        Some(entity) => request.json(entity),
        None => request,
    };
    request.send().map_err(|_| EntityError::Network)
}

fn problem(response: Response) -> Result<String, EntityError> {
    response
        .json::<Problem>()
        .map(|problem| problem.detail)
        .map_err(|_| EntityError::Body)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        api::health::tests::{Reply, serve},
        token::TokenUnavailable,
    };
    use std::{net::TcpListener, sync::Mutex};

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
            (401, "", Err(EntityError::Rejected)),
            (500, "", Err(EntityError::Http)),
            (200, "texto", Err(EntityError::Body)),
            (200, r#"{"id":"7"}"#, Err(EntityError::Body)),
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
        assert_eq!(list(&url, &source), Err(EntityError::TokenUnavailable));
        *source.0.lock().unwrap() = Some("");
        assert_eq!(list(&url, &source), Err(EntityError::MissingToken));
        *source.0.lock().unwrap() = Some("abc");
        assert_eq!(list(&url, &source), Ok(vec![]));
        *source.0.lock().unwrap() = Some("otro");
        assert_eq!(list(&url, &source), Err(EntityError::Rejected));
        let seen = stop();
        assert_eq!(seen.len(), 2);
        assert_eq!(seen[0].auth.as_deref(), Some("Bearer abc"));
        assert_eq!(seen[1].auth.as_deref(), Some("Bearer otro"));
    }

    #[test]
    fn sin_token_guardado_no_consulta() {
        let (url, stop) = serve(vec![]);
        assert_eq!(list(&url, &Absent), Err(EntityError::MissingToken));
        assert!(stop().is_empty());
    }

    #[test]
    fn conexion_rechazada() {
        let addr = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap();
        assert_eq!(
            list(&format!("http://{addr}"), &Source::new(Some("abc"))),
            Err(EntityError::Network)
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
"title":"Entidad no válida","status":422,"detail":"Revisá esta dirección: x"}"#;
        let conflict = r#"{"type":"https://akashic.local/problems/sender-conflict",
"title":"Remitente en uso","status":409,
"detail":"La dirección a@b.c ya pertenece a otra entidad."}"#;
        for (code, body, expected) in [
            (201, created, Ok(ok)),
            (401, "", Err(EntityError::Rejected)),
            (
                422,
                invalid,
                Err(EntityError::Invalid("Revisá esta dirección: x".into())),
            ),
            (
                409,
                conflict,
                Err(EntityError::Conflict(
                    "La dirección a@b.c ya pertenece a otra entidad.".into(),
                )),
            ),
            (503, "", Err(EntityError::Http)),
            (201, "texto", Err(EntityError::Body)),
            (409, "texto", Err(EntityError::Body)),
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
