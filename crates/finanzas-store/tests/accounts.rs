mod common;
use finanzas_store::{Account, CreateAccountError, Database, NewAccount};
use proptest::prelude::*;
use std::sync::{
    Arc, LazyLock,
    atomic::{AtomicUsize, Ordering},
};
use tokio::runtime::Runtime;

async fn entidad(db: &Database, buzon: &str) -> i64 {
    let remitentes = [format!("{buzon}@example.com")];
    db.create_entity("Banco", &remitentes).await.unwrap().id
}

#[tokio::test]
async fn ocho_altas_simultaneas_de_la_misma_cuenta_dejan_una() {
    let base = common::TestDb::new().await;
    base.create().await;
    let db = Arc::new(Database::new(base.url()));
    let entity_id = entidad(&db, "simultaneas").await;
    let mut altas = tokio::task::JoinSet::new();
    for _ in 0..8 {
        let db = db.clone();
        altas.spawn(async move {
            db.create_account(NewAccount {
                entity_id,
                alias: "Débito".into(),
                kind: "debit_card".into(),
                currency: "CRC".into(),
                last4: Some("0382".into()),
                mailbox: None,
            })
            .await
        });
    }
    let mut creadas = Vec::new();
    for resultado in altas.join_all().await {
        match resultado {
            Ok(cuenta) => creadas.push(cuenta),
            Err(CreateAccountError::AliasTaken | CreateAccountError::AccountTaken) => {}
            Err(otro) => panic!("rechazo inesperado: {otro}"),
        }
    }
    assert_eq!(creadas.len(), 1);
    assert_eq!(db.list_accounts().await.unwrap(), creadas);
}

#[tokio::test]
async fn solo_una_billetera_puede_no_tener_digitos_y_la_moneda_distingue_la_tarjeta() {
    let base = common::TestDb::new().await;
    base.create().await;
    let db = Database::new(base.url());
    let entity_id = entidad(&db, "fijos").await;
    let cuenta = |alias: &str, kind: &str, currency: &str, last4: Option<&str>| NewAccount {
        entity_id,
        alias: alias.into(),
        kind: kind.into(),
        currency: currency.into(),
        last4: last4.map(Into::into),
        mailbox: None,
    };
    for aceptada in [
        cuenta("Colones", "credit_card", "CRC", Some("0382")),
        cuenta("Dólares", "credit_card", "USD", Some("0382")),
        cuenta("Billetera", "digital_wallet", "CRC", None),
        cuenta("Otra billetera", "digital_wallet", "CRC", None),
    ] {
        db.create_account(aceptada).await.unwrap();
    }
    let sin_digitos = cuenta("Ahorros", "savings", "CRC", None);
    assert!(matches!(
        db.create_account(sin_digitos).await,
        Err(CreateAccountError::Database(_))
    ));
    assert_eq!(db.list_accounts().await.unwrap().len(), 4);
}

/// One database for the whole property run; every case registers its own entities.
static BASE: LazyLock<(Runtime, Database)> = LazyLock::new(|| {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let db = runtime.block_on(async {
        let base = common::TestDb::new().await;
        base.create().await;
        Database::new(base.url())
    });
    (runtime, db)
});

#[derive(Debug, Clone)]
struct Alta {
    entidad: usize,
    alias: &'static str,
    kind: &'static str,
    currency: &'static str,
    last4: Option<&'static str>,
    mailbox: Option<&'static str>,
}

fn alta() -> impl Strategy<Value = Alta> {
    let alias = prop::sample::select(&["Débito", "DÉBITO", "débito", "Debito", "Otra"][..]);
    let kind = prop::sample::select(
        &[
            "savings",
            "checking",
            "credit_card",
            "debit_card",
            "digital_wallet",
        ][..],
    );
    let currency = prop::sample::select(&["CRC", "USD"][..]);
    let last4 = prop::sample::select(&[Some("0382"), Some("9063"), None][..]);
    let mailbox = prop::sample::select(&[Some("avisos@example.com"), None][..]);
    (0..2usize, alias, kind, currency, last4, mailbox).prop_map(
        |(entidad, alias, kind, currency, last4, mailbox)| Alta {
            entidad,
            alias,
            // Only a digital wallet may lack the digits.
            kind: if last4.is_none() {
                "digital_wallet"
            } else {
                kind
            },
            currency,
            last4,
            mailbox,
        },
    )
}

fn minusculas(texto: &str) -> impl Iterator<Item = char> {
    texto.chars().flat_map(char::to_lowercase)
}

async fn recorrer(db: &Database, altas: Vec<Alta>) -> Result<(), TestCaseError> {
    static SERIE: AtomicUsize = AtomicUsize::new(0);
    let serie = SERIE.fetch_add(1, Ordering::Relaxed);
    let ids = [
        entidad(db, &format!("a{serie}")).await,
        entidad(db, &format!("b{serie}")).await,
    ];
    let mut aceptadas: Vec<Account> = Vec::new();
    for alta in altas {
        let entity_id = ids[alta.entidad];
        let mut de_la_entidad = aceptadas.iter().filter(|c| c.entity_id == entity_id);
        let mismo_alias = de_la_entidad
            .clone()
            .any(|c| minusculas(&c.alias).eq(minusculas(alta.alias)));
        let mismos_datos = alta.last4.is_some()
            && de_la_entidad.any(|c| {
                c.kind == alta.kind
                    && c.currency == alta.currency
                    && c.last4.as_deref() == alta.last4
            });
        let nueva = NewAccount {
            entity_id,
            alias: alta.alias.into(),
            kind: alta.kind.into(),
            currency: alta.currency.into(),
            last4: alta.last4.map(Into::into),
            mailbox: alta.mailbox.map(Into::into),
        };
        match (db.create_account(nueva).await, mismo_alias, mismos_datos) {
            (Ok(cuenta), false, false) => {
                prop_assert_eq!(cuenta.entity_id, entity_id);
                prop_assert_eq!(&cuenta.alias, alta.alias);
                prop_assert_eq!(&cuenta.kind, alta.kind);
                prop_assert_eq!(&cuenta.currency, alta.currency);
                prop_assert_eq!(cuenta.last4.as_deref(), alta.last4);
                prop_assert_eq!(cuenta.mailbox.as_deref(), alta.mailbox);
                aceptadas.push(cuenta);
            }
            (Err(CreateAccountError::AliasTaken), true, _) => {}
            (Err(CreateAccountError::AccountTaken), _, true) => {}
            (otro, ..) => prop_assert!(false, "{alta:?}: {otro:?}"),
        }
        let mut listadas = db.list_accounts().await.unwrap();
        listadas.retain(|c| ids.contains(&c.entity_id));
        prop_assert_eq!(&listadas, &aceptadas);
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]
    #[test]
    fn las_secuencias_de_altas_coinciden_con_el_modelo(
        altas in prop::collection::vec(alta(), 1..=12),
    ) {
        let (runtime, db) = &*BASE;
        runtime.block_on(recorrer(db, altas))?;
    }
}
