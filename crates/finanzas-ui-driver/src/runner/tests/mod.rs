mod accounts;
mod controls;
mod home;
mod list;
mod shot;

use super::{Runner, Step};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    thread,
};

fn token() -> tempfile::NamedTempFile {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), "abc").unwrap();
    file
}

const ENTITIES: &str = r#"[{"id":"1","name":"Banco Uno","senders":["uno@x.y"]}]"#;

fn serve_entities(
    listener: TcpListener,
    writes: Vec<(&'static str, u16, &'static str)>,
) -> thread::JoinHandle<Vec<String>> {
    thread::spawn(move || {
        let mut bodies = Vec::new();
        for (line, code, body) in [
            (
                "GET /api/health",
                200,
                r#"{"status":"ok","version":"9.9.9"}"#,
            ),
            ("GET /api/session", 200, r#"{"consumer":"escritorio"}"#),
            ("GET /api/entities", 200, ENTITIES),
            ("GET /api/accounts", 200, "[]"),
        ]
        .into_iter()
        .chain(writes)
        {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(&stream);
            let mut request = String::new();
            reader.read_line(&mut request).unwrap();
            assert!(request.starts_with(line), "{request}");
            let mut length = 0;
            for header in reader.by_ref().lines().map(Result::unwrap) {
                if header.is_empty() {
                    break;
                }
                if let Some(value) = header.to_lowercase().strip_prefix("content-length: ") {
                    length = value.parse().unwrap();
                }
            }
            let mut sent = vec![0; length];
            reader.read_exact(&mut sent).unwrap();
            bodies.push(String::from_utf8(sent).unwrap());
            let reply = format!(
                "HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(reply.as_bytes()).unwrap();
        }
        bodies
    })
}

fn on_accounts(
    width: u32,
) -> (
    Runner,
    thread::JoinHandle<Vec<String>>,
    tempfile::NamedTempFile,
) {
    let file = token();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let mut runner = Runner::new(url, width, 2000, Some(file.path().into()));
    let server = serve_entities(listener, vec![]);
    runner.run(Step::Goto("inicio")).unwrap();
    runner.run(Step::Expect("Conectado")).unwrap();
    (runner, server, file)
}
