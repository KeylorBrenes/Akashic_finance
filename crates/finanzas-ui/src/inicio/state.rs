use crate::api::health::HealthError;
use finanzas_contract::HealthResponse;

#[derive(Debug, PartialEq)]
pub(super) enum Connection {
    Checking,
    Connected { version: String },
    Failed { url: String },
}

impl Connection {
    pub(super) fn from_result(url: &str, result: Result<HealthResponse, HealthError>) -> Self {
        match result {
            Ok(body) => Self::Connected {
                version: body.version,
            },
            Err(_) => Self::Failed { url: url.into() },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn failed(error: HealthError) {
        assert_eq!(
            Connection::from_result("base", Err(error)),
            Connection::Failed { url: "base".into() }
        );
    }
    #[test]
    fn error_http() {
        failed(HealthError::Http);
    }
    #[test]
    fn no_es_json() {
        failed(HealthError::Body);
    }
    #[test]
    fn sin_version() {
        failed(HealthError::Body);
    }
    #[test]
    fn estado_invalido() {
        failed(HealthError::Status);
    }
    #[test]
    fn conexion_rechazada() {
        failed(HealthError::Network);
    }
    proptest! {
        #[test]
        fn conserva_la_version(url: String,version: String){
            let body=HealthResponse{status:"ok".into(),version:version.clone()};
            prop_assert_eq!(Connection::from_result(&url,Ok(body)),Connection::Connected{version});
            prop_assert_eq!(Connection::from_result(&url,Err(HealthError::Network)),Connection::Failed{url});
        }
    }
}
