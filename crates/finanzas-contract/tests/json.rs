use finanzas_contract::{Account, HealthResponse, Problem, ReadyResponse};
use proptest::prelude::*;
use serde::{Serialize, de::DeserializeOwned};

fn roundtrip<T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug>(value: T) {
    let json = serde_json::to_string(&value).unwrap();
    assert_eq!(serde_json::from_str::<T>(&json).unwrap(), value);
}

proptest! {
    #[test]
    fn conserva_los_campos_json(status: String, version: String, kind: String,
        title: String, detail: String, code: u16, field: String) {
        roundtrip(HealthResponse { status: status.clone(), version });
        roundtrip(ReadyResponse { status });
        let mut problem = Problem { kind, title, status: code, detail, field: None };
        let json = serde_json::to_value(&problem).unwrap();
        assert!(json.get("field").is_none());
        assert_eq!(serde_json::from_value::<Problem>(json).unwrap(), problem);
        problem.field = Some(field);
        assert_eq!(serde_json::to_value(&problem).unwrap()["type"], problem.kind);
        roundtrip(problem);
    }
}

#[test]
fn una_cuenta_sin_digitos_ni_buzon_conserva_sus_siete_claves() {
    let cuenta = Account {
        id: "7".into(),
        entity_id: "3".into(),
        alias: "Monedero".into(),
        kind: "digital_wallet".into(),
        currency: "CRC".into(),
        last4: None,
        mailbox: None,
    };
    let json = serde_json::json!({
        "id":"7","entity_id":"3","alias":"Monedero","kind":"digital_wallet",
        "currency":"CRC","last4":null,"mailbox":null
    });
    assert_eq!(serde_json::to_value(&cuenta).unwrap(), json);
    roundtrip(cuenta);
}
