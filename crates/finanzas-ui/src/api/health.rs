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
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
        thread,
    };

    pub(crate) const HEALTH: (&str, u16, &str) =
        ("health", 200, r#"{"status":"ok","version":"2.0.1"}"#);
    pub(crate) const SESSION: (&str, u16, &str) = ("session", 200, r#"{"consumer":"escritorio"}"#);

    pub(crate) struct Reply {
        method: &'static str,
        path: String,
        code: u16,
        body: &'static str,
    }

    impl Reply {
        pub(crate) fn new(method: &'static str, path: &str, code: u16, body: &'static str) -> Self {
            Self {
                method,
                path: format!("/api/{path}"),
                code,
                body,
            }
        }
    }

    pub(crate) struct Seen {
        pub(crate) method: String,
        pub(crate) path: String,
        pub(crate) auth: Option<String>,
        pub(crate) body: String,
    }

    pub(crate) fn serve(replies: Vec<Reply>) -> (String, impl FnOnce() -> Vec<Seen>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let task = thread::spawn(move || {
            let mut seen = Vec::new();
            let mut replies = replies.into_iter();
            loop {
                let (mut stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(&stream);
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap() == 0 {
                    break;
                }
                let request: Vec<_> = line.split_whitespace().collect();
                let reply = replies.next().expect("consulta adicional");
                assert_eq!(
                    (request[0], request[1]),
                    (reply.method, reply.path.as_str())
                );
                let mut auth = None;
                let mut length = 0;
                loop {
                    let mut header = String::new();
                    reader.read_line(&mut header).unwrap();
                    let header = header.trim_end();
                    if header.is_empty() {
                        break;
                    }
                    if let Some((name, value)) = header.split_once(": ") {
                        if name.eq_ignore_ascii_case("authorization") {
                            auth = Some(value.to_owned());
                        }
                        if name.eq_ignore_ascii_case("content-length") {
                            length = value.parse().unwrap();
                        }
                    }
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                seen.push(Seen {
                    method: request[0].into(),
                    path: request[1].into(),
                    auth,
                    body: String::from_utf8(body).unwrap(),
                });
                write!(
                    stream,
                    "HTTP/1.1 {} Test\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    reply.code,
                    reply.body.len(),
                    reply.body
                )
                .unwrap();
            }
            seen
        });
        let stop = url.clone();
        (url, move || {
            drop(std::net::TcpStream::connect(&stop[7..]).unwrap());
            task.join().unwrap()
        })
    }

    pub(crate) fn server(
        responses: Vec<(&'static str, u16, &'static str)>,
    ) -> (String, impl FnOnce() -> Vec<Option<String>>) {
        let replies = responses
            .into_iter()
            .map(|(path, code, body)| Reply::new("GET", path, code, body))
            .collect();
        let (url, stop) = serve(replies);
        (url, move || {
            stop().into_iter().map(|seen| seen.auth).collect()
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
