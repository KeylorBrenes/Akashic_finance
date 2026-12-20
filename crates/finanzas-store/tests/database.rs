mod common;
use finanzas_store::{CreateEntityError, Database};
use sqlx::{Connection, PgConnection};

fn correos(buzones: &[&str]) -> Vec<String> {
    let correo = |buzon: &&str| format!("{buzon}@example.com");
    buzones.iter().map(correo).collect()
}

#[tokio::test]
async fn dos_altas_simultaneas_dejan_una_entidad_sin_restos_de_la_otra() {
    let base = common::TestDb::new().await;
    base.create().await;
    let db = Database::new(base.url());
    assert!(db.list_entities().await.unwrap().is_empty());
    let (uno, dos) = (correos(&["comun", "a"]), correos(&["comun", "b"]));
    let (primera, segunda) =
        tokio::join!(db.create_entity("Uno", &uno), db.create_entity("Dos", &dos));
    let (creada, rechazo, libre) = match (primera, segunda) {
        (Ok(creada), Err(rechazo)) => (creada, rechazo, "b"),
        (Err(rechazo), Ok(creada)) => (creada, rechazo, "a"),
        otro => panic!("se esperaba una sola alta: {otro:?}"),
    };
    let ocupada = "comun@example.com";
    assert!(matches!(rechazo, CreateEntityError::SenderTaken(d) if d == ocupada));
    assert_eq!(db.list_entities().await.unwrap(), [creada]);
    db.create_entity("Tres", &correos(&[libre])).await.unwrap();
}

#[tokio::test]
async fn altas_con_los_remitentes_en_orden_opuesto_no_se_bloquean() {
    let base = common::TestDb::new().await;
    base.create().await;
    let db = Database::new(base.url());
    db.list_entities().await.unwrap();
    for ronda in 0..8 {
        let ida = correos(&[&format!("x{ronda}"), &format!("y{ronda}")]);
        let vuelta = [ida[1].clone(), ida[0].clone()];
        let (primera, segunda) = tokio::join!(
            db.create_entity("Ida", &ida),
            db.create_entity("Vuelta", &vuelta)
        );
        let rechazo = primera.and(segunda).unwrap_err();
        assert!(
            matches!(rechazo, CreateEntityError::SenderTaken(_)),
            "{rechazo}"
        );
    }
}

#[tokio::test]
async fn un_alta_sin_remitentes_se_rechaza_sin_crear_la_entidad() {
    let base = common::TestDb::new().await;
    base.create().await;
    let db = Database::new(base.url());
    db.check().await.unwrap();
    let rechazo = db.create_entity("Sola", &[]).await.unwrap_err();
    assert!(matches!(rechazo, CreateEntityError::NoSenders), "{rechazo}");
    let mut conexion = PgConnection::connect(&base.url()).await.unwrap();
    let filas: i64 = sqlx::query_scalar("SELECT count(*) FROM entities")
        .fetch_one(&mut conexion)
        .await
        .unwrap();
    assert_eq!(filas, 0);
}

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
