mod common;
use finanzas_store::Database;

#[tokio::test]
async fn se_recupera_y_admite_consultas_simultaneas() {
    let base = common::TestDb::new().await;
    let db = Database::new(base.url());
    assert!(db.check().await.is_err());
    base.create().await;
    let (first, second) = tokio::join!(db.check(), db.check());
    first.unwrap();
    second.unwrap();
}

#[tokio::test]
async fn la_conexion_rechazada_muestra_la_causa_sin_revelar_la_clave() {
    common::TestDb::new().await;
    let clave = "clave-bug-001";
    let db = Database::new(format!(
        "postgres://finanzas:{clave}@127.0.0.1:55432/postgres"
    ));
    let mensaje = db.check().await.unwrap_err().to_string();
    assert!(!mensaje.contains(clave));
    let causa = mensaje
        .strip_prefix("Falló la conexión o la consulta: ")
        .unwrap();
    assert!(!causa.trim().is_empty());
}
