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

async fn request(url: &str, method: &str, path: &str, status: u16) -> Value {
    let app = router(AppState {
        desktop_token: "x".repeat(32),
        db: Database::new(url.into()),
        version: "2.3.4",
    });
    let req = Request::builder()
        .method(method)
        .uri(path)
        .body(Body::empty())
        .unwrap();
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
    serde_json::from_slice(&to_bytes(res.into_body(), 65536).await.unwrap()).unwrap()
}

const DOWN: &str = "postgres://127.0.0.1:1/db";

#[tokio::test]
async fn vivo_sin_base_pero_no_listo() {
    let health = request(DOWN, "GET", "/api/health", 200).await;
    assert_eq!(health, json!({"status":"ok","version":"2.3.4"}));
    let ready = request(DOWN, "GET", "/api/ready", 503).await;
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
    let ready = request(&base.url(), "GET", "/api/ready", 200).await;
    assert_eq!(ready, json!({"status":"ready"}));
}

#[tokio::test]
async fn publica_ambas_consultas() {
    let doc = request(DOWN, "GET", "/api/openapi.json", 200).await;
    assert!(doc["openapi"].as_str().unwrap().starts_with("3.1."));
    for path in ["/api/health", "/api/ready"] {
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
        let problem = request(DOWN, method, path, status).await;
        assert_eq!(problem["status"], status);
        assert_eq!(problem["title"], title);
        assert_eq!(problem["type"], "about:blank");
    }
}
