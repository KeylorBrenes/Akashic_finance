use super::{on_accounts, serve_entities, token};
use crate::runner::{Runner, Step};
use std::net::TcpListener;

const INVALID: &str = r#"{"type":"x/invalid-entity","title":"t","status":422,
"detail":"Agregá al menos un remitente."}"#;
const CREATED: &str = r#"{"id":"2","name":"Banco Dos","senders":["a@x.y","b@x.y"]}"#;

#[test]
fn da_de_alta_una_entidad_con_los_controles_de_la_vista_real() {
    let file = token();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let mut runner = Runner::new(url, 1280, 2000, Some(file.path().into()));
    let writes = vec![
        ("POST /api/entities", 422, INVALID),
        ("POST /api/entities", 201, CREATED),
    ];
    let server = serve_entities(listener, writes);
    runner.run(Step::Goto("inicio")).unwrap();
    runner.run(Step::Expect("Conectado")).unwrap();
    runner.run(Step::Goto("cuentas")).unwrap();
    runner.run(Step::Click("agregar-entidad")).unwrap();
    runner.run(Step::Expect("Nueva entidad")).unwrap();
    assert!(runner.run(Step::Fill("otro", "x")).is_err());
    runner
        .run(Step::Fill("entidad-nombre", "Banco Dos"))
        .unwrap();
    runner.run(Step::Fill("entidad-remitentes", "  ")).unwrap();
    runner.run(Step::Click("Guardar")).unwrap();
    runner
        .run(Step::Expect("Agregá al menos un remitente."))
        .unwrap();
    runner.run(Step::Expect("Cancelar")).unwrap();
    runner
        .run(Step::Fill("entidad-remitentes", "a@x.y\n\nb@x.y"))
        .unwrap();
    runner.run(Step::Click("guardar-entidad")).unwrap();
    runner
        .run(Step::Expect("Entidad registrada: Banco Dos"))
        .unwrap();
    runner.run(Step::Expect("b@x.y")).unwrap();
    runner.run(Step::Expect("uno@x.y")).unwrap();
    runner.run(Step::Absent("Cancelar")).unwrap();
    let bodies = server.join().unwrap();
    assert_eq!(bodies[4], r#"{"name":"Banco Dos","senders":[]}"#);
    assert_eq!(
        bodies[5],
        r#"{"name":"Banco Dos","senders":["a@x.y","b@x.y"]}"#
    );
}

#[test]
fn el_alta_cabe_en_anchos_estrechos() {
    for width in [640, 850] {
        let (mut runner, server, _file) = on_accounts(width);
        runner.run(Step::Goto("cuentas")).unwrap();
        runner.run(Step::Click("agregar-entidad")).unwrap();
        runner.run(Step::Fill("entidad-nombre", "Banco")).unwrap();
        runner.run(Step::Expect("Nueva entidad")).unwrap();
        runner.run(Step::Click("cancelar-entidad")).unwrap();
        runner.run(Step::Expect("Agregar entidad")).unwrap();
        server.join().unwrap();
    }
}
