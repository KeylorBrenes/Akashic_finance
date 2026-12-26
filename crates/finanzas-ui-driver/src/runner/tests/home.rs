use super::token;
use crate::runner::{Runner, Step};
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    thread,
};

fn serve(listener: TcpListener) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        for (path, body) in [
            ("health", r#"{"status":"ok","version":"9.9.9"}"#),
            ("session", r#"{"consumer":"escritorio"}"#),
        ] {
            let (mut stream, _) = listener.accept().unwrap();
            let mut lines = BufReader::new(&stream).lines().map(Result::unwrap);
            assert_eq!(lines.next().unwrap(), format!("GET /api/{path} HTTP/1.1"));
            assert!(lines.any(|line| line.is_empty()));
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
    })
}

#[test]
fn muestra_la_version_real() {
    let file = token();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut runner = Runner::new(
        format!("http://{}", listener.local_addr().unwrap()),
        800,
        100,
        Some(file.path().into()),
    );
    let server = serve(listener);
    assert!(runner.run(Step::Goto("nada")).is_err());
    runner.run(Step::Goto("inicio")).unwrap();
    runner
        .run(Step::Expect("Conectado a la API · versión 9.9.9"))
        .unwrap();
    server.join().unwrap();
    assert!(runner.run(Step::Click("retry")).is_err());
}

#[test]
fn reintenta_tras_un_corte_de_conexion() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let disconnect = thread::spawn(move || {
        drop(listener.accept().unwrap());
        listener
    });
    let file = token();
    let mut runner = Runner::new(format!("http://{addr}"), 800, 100, Some(file.path().into()));
    runner.run(Step::Goto("inicio")).unwrap();
    runner.run(Step::Expect("No pude conectar")).unwrap();
    assert!(runner.run(Step::Absent("Reintentar")).is_err());
    let server = serve(disconnect.join().unwrap());
    runner.run(Step::Click("Reintentar")).unwrap();
    runner.run(Step::Expect("Conectado")).unwrap();
    runner.run(Step::Absent("Reintentar")).unwrap();
    server.join().unwrap();
}
