use finanzas_contract::HealthResponse;
use reqwest::{StatusCode, blocking::Client, redirect::Policy};
use std::time::Duration;

#[derive(Debug, PartialEq)]
pub(crate) enum HealthError {
    Network,
    Http,
    Body,
    Status,
}

pub(crate) fn fetch_health(base_url: &str) -> Result<HealthResponse, HealthError> {
    let response = Client::builder()
        .timeout(Duration::from_secs(3))
        .redirect(Policy::none())
        .build()
        .and_then(|client| client.get(format!("{base_url}/api/health")).send())
        .map_err(|_| HealthError::Network)?;
    if response.status() != StatusCode::OK {
        return Err(HealthError::Http);
    }
    let body: HealthResponse = response.json().map_err(|_| HealthError::Body)?;
    if body.status != "ok" {
        return Err(HealthError::Status);
    }
    Ok(body)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
        thread,
    };

    pub(crate) const HEALTH: (&str, u16, &str) =
        ("health", 200, r#"{"status":"ok","version":"2.0.1"}"#);
    pub(crate) const SESSION: (&str, u16, &str) = ("session", 200, r#"{"consumer":"escritorio"}"#);

    pub(crate) fn server(
        responses: Vec<(&'static str, u16, &'static str)>,
    ) -> (String, impl FnOnce() -> Vec<Option<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let task = thread::spawn(move || {
            let mut headers = Vec::new();
            let mut replies = responses.into_iter();
            loop {
                let (mut stream, _) = listener.accept().unwrap();
                let mut lines = BufReader::new(&stream).lines().map(Result::unwrap);
                let Some(request) = lines.next() else {
                    break;
                };
                let (path, code, body) = replies.next().expect("consulta adicional");
                assert_eq!(request, format!("GET /api/{path} HTTP/1.1"));
                let mut auth = None;
                for line in lines {
                    if line.is_empty() {
                        break;
                    }
                    if let Some((name, value)) = line.split_once(": ")
                        && name.eq_ignore_ascii_case("authorization")
                    {
                        auth = Some(value.to_owned());
                    }
                }
                headers.push(auth);
                write!(
                    stream,
                    "HTTP/1.1 {code} Test\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
            headers
        });
        let stop = url.clone();
        (url, move || {
            drop(std::net::TcpStream::connect(&stop[7..]).unwrap());
            task.join().unwrap()
        })
    }

    fn query(code: u16, body: &'static str) -> Result<HealthResponse, HealthError> {
        let (url, task) = server(vec![("health", code, body)]);
        let result = fetch_health(&url);
        assert_eq!(task(), [None]);
        result
    }

    #[test]
    fn respuesta_valida() {
        assert_eq!(
            query(200, r#"{"status":"ok","version":"1.2.3"}"#)
                .unwrap()
                .version,
            "1.2.3"
        );
    }
    #[test]
    fn error_http() {
        assert_eq!(query(500, r#"{}"#), Err(HealthError::Http));
    }
    #[test]
    fn no_es_json() {
        assert_eq!(query(200, r#"texto"#), Err(HealthError::Body));
    }
    #[test]
    fn sin_version() {
        assert_eq!(query(200, r#"{"status":"ok"}"#), Err(HealthError::Body));
    }
    #[test]
    fn estado_invalido() {
        assert_eq!(
            query(200, r#"{"status":"bad","version":"1"}"#),
            Err(HealthError::Status)
        );
    }
    #[test]
    fn conexion_rechazada() {
        let addr = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap();
        assert_eq!(
            fetch_health(&format!("http://{addr}")),
            Err(HealthError::Network)
        );
    }
}
