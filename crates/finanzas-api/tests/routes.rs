#[path = "../../finanzas-store/tests/common/mod.rs"]
mod common;
use axum::{
    body::{Body, to_bytes},
    http::Request,
};
use finanzas_api::{AppState, router};
use finanzas_store::Database;
use serde_json::{Value, json};
use tower::ServiceExt;

const TOKEN: &str = "0123456789abcdef0123456789abcdef";

async fn request(url: &str, method: &str, path: &str, auth: &[&[u8]], status: u16) -> Value {
    send(url, method, path, auth, "", status).await
}

async fn send(
    url: &str,
    method: &str,
    path: &str,
    auth: &[&[u8]],
    json: &str,
    status: u16,
) -> Value {
    let _log = rejection_log();
    let app = router(AppState {
        desktop_token: TOKEN.into(),
        db: Database::new(url.into()),
        version: "2.3.4",
    });
    let mut builder = Request::builder().method(method).uri(path);
    for value in auth {
        builder = builder.header("authorization", *value);
    }
    builder = builder.header("content-type", "application/json");
    let req = builder.body(Body::from(json.to_owned())).unwrap();
    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), status);
    let mime = if status < 300 {
        "application/json"
    } else {
        "application/problem+json"
    };
    assert_eq!(res.headers()["content-type"], mime);
    if status == 405 {
        assert!(res.headers()["allow"].to_str().unwrap().contains("GET"));
    }
    if status == 401 {
        assert_eq!(res.headers()["www-authenticate"], "Bearer");
    }
    let body: Value =
        serde_json::from_slice(&to_bytes(res.into_body(), 65536).await.unwrap()).unwrap();
    if status == 401 {
        assert_eq!(
            body,
            json!({
                "type":"https://akashic.local/problems/unauthorized",
                "title":"No autorizado","status":401,
                "detail":"Falta el token o no es válido."
            })
        );
    }
    body
}

#[tokio::test]
async fn protege_rutas_y_errores() {
    let basic = format!("Basic {TOKEN}");
    let lower = format!("bearer {TOKEN}");
    let valid = format!("Bearer {TOKEN}");
    let bearer = valid.as_bytes();
    let cases: &[&[&[u8]]] = &[
        &[],
        &[b"Bearer malo"],
        &[basic.as_bytes()],
        &[lower.as_bytes()],
        &[bearer, bearer],
        &[b"Bearer \xff"],
    ];
    for path in [
        "/api/openapi.json",
        "/api/session",
        "/nada",
        "/api/health/",
        "/api/session/",
    ] {
        for headers in cases {
            request(DOWN, "GET", path, headers, 401).await;
        }
    }
    request(DOWN, "POST", "/api/openapi.json", &[], 401).await;
    request(DOWN, "POST", "/api/openapi.json", &[bearer], 405).await;
}

fn rejection_log() -> &'static std::sync::Mutex<Vec<u8>> {
    #[derive(Clone, Default)]
    struct Log(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
    impl std::io::Write for Log {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().write(bytes)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    static OUTPUT: std::sync::OnceLock<Log> = std::sync::OnceLock::new();
    &OUTPUT
        .get_or_init(|| {
            let output = Log::default();
            let writer = output.clone();
            tracing_subscriber::fmt()
                .with_writer(move || writer.clone())
                .init();
            output
        })
        .0
}

#[tokio::test]
async fn registra_rechazo_sin_token() {
    request(DOWN, "GET", "/registro", &[b"Bearer secreto"], 401).await;
    let log = String::from_utf8(rejection_log().lock().unwrap().clone()).unwrap();
    assert!(
        log.lines()
            .any(|line| line.contains("token rechazado") && line.contains("/registro"))
    );
    assert!(!log.contains("secreto"));
}

#[tokio::test]
async fn sesion_identifica_al_consumidor() {
    let valid = format!("Bearer {TOKEN}");
    let auth = &[valid.as_bytes()];
    let body = request(DOWN, "GET", "/api/session", auth, 200).await;
    assert_eq!(body, json!({"consumer":"escritorio"}));
    request(DOWN, "POST", "/api/session", auth, 405).await;
    request(DOWN, "GET", "/api/session/", auth, 404).await;
}

proptest::proptest! {
    #[test]
    fn sesion_rechaza_cualquier_otra_cabecera(raw in "(Bearer )?[ -~]{0,64}") {
        proptest::prop_assume!(raw != format!("Bearer {TOKEN}"));
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap()
            .block_on(request(DOWN, "GET", "/api/session", &[raw.as_bytes()], 401));
    }
}

const DOWN: &str = "postgres://127.0.0.1:1/db";

#[tokio::test]
async fn vivo_sin_base_pero_no_listo() {
    let health = request(DOWN, "GET", "/api/health", &[], 200).await;
    assert_eq!(health, json!({"status":"ok","version":"2.3.4"}));
    let ready = request(DOWN, "GET", "/api/ready", &[], 503).await;
    assert_eq!(
        ready,
        json!({
            "type":"https://akashic.local/problems/database-unavailable",
            "title":"Base de datos no disponible","status":503,
            "detail":"El servicio no puede conectar con su base de datos."
        })
    );
}

#[tokio::test]
async fn listo_con_base() {
    let base = common::TestDb::new().await;
    base.create().await;
    let ready = request(&base.url(), "GET", "/api/ready", &[], 200).await;
    assert_eq!(ready, json!({"status":"ready"}));
}

#[tokio::test]
async fn publica_ambas_consultas() {
    let valid = format!("Bearer {TOKEN}");
    let doc = request(DOWN, "GET", "/api/openapi.json", &[valid.as_bytes()], 200).await;
    assert!(doc["openapi"].as_str().unwrap().starts_with("3.1."));
    let bearer = &doc["components"]["securitySchemes"]["bearer"];
    assert_eq!(bearer["type"], "http");
    assert_eq!(bearer["scheme"], "bearer");
    for path in [
        "/api/health",
        "/api/ready",
        "/api/session",
        "/api/entities",
        "/api/accounts",
    ] {
        assert!(doc["paths"][path]["get"].is_object());
    }
    let mut operations = std::collections::BTreeSet::new();
    for path in ["/api/entities", "/api/accounts"] {
        for method in ["get", "post"] {
            let operation = &doc["paths"][path][method];
            assert_eq!(operation["security"], json!([{"bearer":[]}]));
            let id = operation["operationId"].as_str().unwrap();
            assert!(operations.insert(id), "operationId repetido: {id}");
        }
    }
}

#[tokio::test]
async fn registra_y_lista_entidades() {
    let base = common::TestDb::new().await;
    base.create().await;
    let url = base.url();
    let valid = format!("Bearer {TOKEN}");
    let auth: &[&[u8]] = &[valid.as_bytes()];
    let alta = r#"{"name":" Banco Uno ","senders":[" Avisos@Example.COM "]}"#;
    let created = send(&url, "POST", "/api/entities", auth, alta, 201).await;
    assert!(created["id"].is_string());
    let expected = json!({"id":created["id"],"name":"Banco Uno","senders":["avisos@example.com"]});
    assert_eq!(created, expected);
    let listed = request(&url, "GET", "/api/entities", auth, 200).await;
    assert_eq!(listed, json!([expected]));
    let conflict = send(&url, "POST", "/api/entities", auth, alta, 409).await;
    assert_eq!(
        conflict,
        json!({
            "type":"https://akashic.local/problems/sender-conflict",
            "title":"Remitente en uso","status":409,
            "detail":"La dirección avisos@example.com ya pertenece a otra entidad."
        })
    );
}

#[tokio::test]
async fn rechaza_altas_y_consultas_que_no_puede_completar() {
    let valid = format!("Bearer {TOKEN}");
    let auth: &[&[u8]] = &[valid.as_bytes()];
    // Without a database: a rejected request never reaches it.
    let post = |json, status| send(DOWN, "POST", "/api/entities", auth, json, status);
    for (json, detail, field) in [
        (
            r#"{"name":" ","senders":[]}"#,
            "Escribí el nombre de la entidad.",
            "name",
        ),
        (
            r#"{"name":"a\u0000","senders":[]}"#,
            "Escribí el nombre de la entidad.",
            "name",
        ),
        (
            r#"{"name":"a","senders":[]}"#,
            "Agregá al menos un remitente.",
            "senders",
        ),
        (
            r#"{"name":"Luna","senders":["   "]}"#,
            "Completá la dirección del remitente.",
            "senders",
        ),
        (
            r#"{"name":"a","senders":["a@b"," Sin-Arroba "]}"#,
            "Revisá esta dirección: Sin-Arroba",
            "senders",
        ),
        (
            r#"{"name":"a","senders":["a@b"," A@B "]}"#,
            "La dirección a@b está repetida.",
            "senders",
        ),
    ] {
        let problem = post(json, 422).await;
        assert_eq!(
            problem["type"],
            "https://akashic.local/problems/invalid-entity"
        );
        assert_eq!(problem["detail"], detail);
        assert_eq!(problem["field"], field);
    }
    for json in ["", "{", r#"{"name":1,"senders":[]}"#, r#"{"name":"a"}"#] {
        post(json, 400).await;
    }
    post(r#"{"name":"a","senders":["a@b"]}"#, 503).await;
    request(DOWN, "GET", "/api/entities", auth, 503).await;
    request(DOWN, "DELETE", "/api/entities", auth, 405).await;
    request(DOWN, "GET", "/api/entities/", auth, 404).await;
    for method in ["GET", "POST"] {
        request(DOWN, method, "/api/entities", &[], 401).await;
    }
}

#[tokio::test]
async fn errores_de_ruta_y_metodo() {
    for (method, path, status, title) in [
        ("GET", "/api/health/", 404, "No encontrado"),
        ("GET", "/nada", 404, "No encontrado"),
        ("POST", "/api/health", 405, "Método no permitido"),
    ] {
        let valid = format!("Bearer {TOKEN}");
        let auth: &[&[u8]] = if status == 404 {
            &[valid.as_bytes()]
        } else {
            &[]
        };
        let problem = request(DOWN, method, path, auth, status).await;
        assert_eq!(problem["status"], status);
        assert_eq!(problem["title"], title);
        assert_eq!(problem["type"], "about:blank");
    }
}

/// A valid registration with the given keys replaced.
fn account(changes: Value) -> String {
    let mut body = json!({
        "entity_id":"1","alias":"Planilla","kind":"savings","currency":"CRC","last4":"0382"
    });
    for (key, value) in changes.as_object().unwrap() {
        body[key] = value.clone();
    }
    body.to_string()
}

#[tokio::test]
async fn indica_el_campo_que_hay_que_corregir_en_una_cuenta() {
    let valid = format!("Bearer {TOKEN}");
    let auth: &[&[u8]] = &[valid.as_bytes()];
    let digits = "Escribí solo los últimos 4 dígitos.";
    let no_digits = "Escribí los últimos 4 dígitos. Solo una billetera digital puede no tenerlos.";
    let no_entity = "Esa entidad ya no existe. Elegí otra.";
    let control = "El alias tiene caracteres que no se pueden guardar.";
    // Without a database: a rejected request never reaches it.
    for (changes, detail, field) in [
        (
            json!({"entity_id":" ","alias":"","kind":""}),
            "Elegí la entidad de la cuenta.",
            "entity_id",
        ),
        (
            json!({"alias":"  ","kind":""}),
            "Escribí el alias de la cuenta.",
            "alias",
        ),
        (
            json!({"alias":"ñ".repeat(61),"kind":""}),
            "El alias admite hasta 60 caracteres.",
            "alias",
        ),
        (json!({"alias":"a\u{0}b"}), control, "alias"),
        (json!({"alias":"a\tb"}), control, "alias"),
        (
            json!({"kind":" ","currency":""}),
            "Elegí el tipo de la cuenta.",
            "kind",
        ),
        (
            json!({"kind":"Savings"}),
            "Elegí el tipo de la cuenta.",
            "kind",
        ),
        (
            json!({"currency":"","last4":"1"}),
            "Elegí la moneda de la cuenta.",
            "currency",
        ),
        (
            json!({"currency":"EUR"}),
            "Elegí la moneda de la cuenta.",
            "currency",
        ),
        (json!({"last4":null,"mailbox":"x"}), no_digits, "last4"),
        (json!({"last4":"  "}), no_digits, "last4"),
        (json!({"last4":"382","mailbox":"x"}), digits, "last4"),
        (json!({"last4":"03 2"}), digits, "last4"),
        (json!({"last4":"١٢٣٤"}), digits, "last4"),
        (
            json!({"kind":"digital_wallet","last4":"12345"}),
            digits,
            "last4",
        ),
        (
            json!({"entity_id":"x","mailbox":" Sin-Arroba "}),
            "Revisá esta dirección: Sin-Arroba",
            "mailbox",
        ),
        (json!({"entity_id":"x"}), no_entity, "entity_id"),
        (json!({"entity_id":"+1"}), no_entity, "entity_id"),
        (
            json!({"entity_id":"9223372036854775808"}),
            no_entity,
            "entity_id",
        ),
    ] {
        let json = account(changes);
        let problem = send(DOWN, "POST", "/api/accounts", auth, &json, 422).await;
        assert_eq!(
            problem,
            json!({
                "type":"https://akashic.local/problems/invalid-account",
                "title":"Cuenta no válida","status":422,"detail":detail,"field":field
            }),
            "{json}"
        );
    }
}

#[tokio::test]
async fn un_numero_completo_no_se_repite_ni_se_registra() {
    let valid = format!("Bearer {TOKEN}");
    let auth: &[&[u8]] = &[valid.as_bytes()];
    let number = "4111111111111111";
    for (json, status) in [
        (account(json!({"last4":number})), 422),
        (account(json!({"last4":4111111111111111u64})), 400),
    ] {
        let problem = send(DOWN, "POST", "/api/accounts", auth, &json, status).await;
        assert!(!problem.to_string().contains(number));
    }
    let log = String::from_utf8(rejection_log().lock().unwrap().clone()).unwrap();
    assert!(!log.contains(number));
}

#[tokio::test]
async fn rechaza_cuentas_que_no_puede_leer_ni_completar() {
    let valid = format!("Bearer {TOKEN}");
    let auth: &[&[u8]] = &[valid.as_bytes()];
    for json in [
        "",
        "{",
        r#"{"alias":"a","kind":"savings","currency":"CRC"}"#,
        r#"{"entity_id":1,"alias":"a","kind":"savings","currency":"CRC"}"#,
    ] {
        let problem = send(DOWN, "POST", "/api/accounts", auth, json, 400).await;
        assert_eq!(problem["title"], "Solicitud ilegible");
        assert_eq!(
            problem["detail"],
            "El cuerpo debe ser JSON con los datos de la cuenta."
        );
    }
    send(
        DOWN,
        "POST",
        "/api/accounts",
        auth,
        &account(json!({})),
        503,
    )
    .await;
    request(DOWN, "GET", "/api/accounts", auth, 503).await;
    request(DOWN, "DELETE", "/api/accounts", auth, 405).await;
    request(DOWN, "GET", "/api/accounts/", auth, 404).await;
    for method in ["GET", "POST"] {
        request(DOWN, method, "/api/accounts", &[], 401).await;
    }
}

#[tokio::test]
async fn el_fallo_de_la_base_en_cuentas_se_registra_sin_nombrar_entidades() {
    let valid = format!("Bearer {TOKEN}");
    let log = rejection_log();
    request(DOWN, "GET", "/api/accounts", &[valid.as_bytes()], 503).await;
    let log = String::from_utf8(log.lock().unwrap().clone()).unwrap();
    assert!(log.contains("No se pudo completar la operación con la base"));
    assert!(!log.contains("operación con entidades"));
}

#[tokio::test]
async fn registra_y_lista_cuentas() {
    let base = common::TestDb::new().await;
    base.create().await;
    let url = base.url();
    let valid = format!("Bearer {TOKEN}");
    let auth: &[&[u8]] = &[valid.as_bytes()];
    let empty = request(&url, "GET", "/api/accounts", auth, 200).await;
    assert_eq!(empty, json!([]));
    let entity = r#"{"name":"Banco Uno","senders":["a@b"]}"#;
    let entity = send(&url, "POST", "/api/entities", auth, entity, 201).await;
    let id = entity["id"].as_str().unwrap();
    let alta = account(json!({
        "entity_id":format!(" {id} "),"alias":" Débito ","kind":" savings ",
        "currency":" CRC ","last4":" 0382 ","mailbox":" Avisos@Example.COM "
    }));
    let created = send(&url, "POST", "/api/accounts", auth, &alta, 201).await;
    assert!(created["id"].is_string());
    let expected = json!({
        "id":created["id"],"entity_id":id,"alias":"Débito","kind":"savings",
        "currency":"CRC","last4":"0382","mailbox":"avisos@example.com"
    });
    assert_eq!(created, expected);
    for (changes, kind, title, field, detail) in [
        (
            json!({"alias":"DÉBITO","last4":"9063"}),
            "alias-conflict",
            "Alias en uso",
            "alias",
            "Esa entidad ya tiene una cuenta con ese alias.",
        ),
        (
            json!({"alias":"Otra"}),
            "account-conflict",
            "Cuenta repetida",
            "last4",
            "Esa entidad ya tiene una cuenta con el mismo tipo, moneda y últimos 4 dígitos.",
        ),
    ] {
        let mut changes = changes;
        changes["entity_id"] = json!(id);
        let json = account(changes);
        let problem = send(&url, "POST", "/api/accounts", auth, &json, 409).await;
        assert_eq!(
            problem,
            json!({
                "type":format!("https://akashic.local/problems/{kind}"),
                "title":title,"status":409,"detail":detail,"field":field
            })
        );
    }
    let missing = account(json!({"entity_id":"999999"}));
    let problem = send(&url, "POST", "/api/accounts", auth, &missing, 422).await;
    assert_eq!(problem["field"], "entity_id");
    assert_eq!(problem["detail"], "Esa entidad ya no existe. Elegí otra.");
    let listed = request(&url, "GET", "/api/accounts", auth, 200).await;
    assert_eq!(listed, json!([expected]));
}
