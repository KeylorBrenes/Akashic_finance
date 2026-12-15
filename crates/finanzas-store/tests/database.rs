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
