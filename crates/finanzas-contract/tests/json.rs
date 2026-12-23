use finanzas_contract::{HealthResponse, Problem, ReadyResponse};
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
