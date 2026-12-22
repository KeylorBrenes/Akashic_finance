use super::client::client;
use finanzas_contract::SessionResponse;
use reqwest::StatusCode;

#[derive(Debug, PartialEq)]
pub(crate) enum SessionError {
    Network,
    Rejected,
    Http,
    Body,
}

pub(crate) fn fetch_session(base_url: &str, token: &str) -> Result<SessionResponse, SessionError> {
    let response = client()
        .and_then(|client| {
            client
                .get(format!("{base_url}/api/session"))
                .bearer_auth(token)
                .send()
        })
        .map_err(|_| SessionError::Network)?;
    match response.status() {
        StatusCode::OK => response.json().map_err(|_| SessionError::Body),
        StatusCode::UNAUTHORIZED => Err(SessionError::Rejected),
        _ => Err(SessionError::Http),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::health::tests::{SESSION, server};

    #[test]
    fn consulta_con_token() {
        for (reply, expected) in [
            (
                SESSION,
                Ok(SessionResponse {
                    consumer: "escritorio".into(),
                }),
            ),
            (("session", 200, "texto"), Err(SessionError::Body)),
            (("session", 401, ""), Err(SessionError::Rejected)),
            (("session", 500, ""), Err(SessionError::Http)),
        ] {
            let (url, stop) = server(vec![reply]);
            assert_eq!(fetch_session(&url, "abc"), expected);
            assert_eq!(stop(), [Some("Bearer abc".into())]);
        }
    }

    #[test]
    fn conexion_rechazada() {
        let (_, stop) = server(vec![]);
        assert!(stop().is_empty());
        assert_eq!(
            fetch_session("http://127.0.0.1:1", "abc"),
            Err(SessionError::Network)
        );
    }
}
