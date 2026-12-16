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
    let req = builder.body(Body::empty()).unwrap();
    let res = app.oneshot(req).await.unwrap();
    assert_eq!(res.status(), status);
    let mime = if status == 200 {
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
    for path in ["/api/health", "/api/ready", "/api/session"] {
        assert!(doc["paths"][path]["get"].is_object());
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
