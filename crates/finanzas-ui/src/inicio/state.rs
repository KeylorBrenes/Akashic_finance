use crate::api::health::HealthError;
use crate::{api::session::SessionError, token::TokenUnavailable};
use finanzas_contract::{HealthResponse, SessionResponse};

#[derive(Debug, PartialEq)]
pub(super) enum Connection {
    Checking,
    Connected { version: String },
    Failed { url: String },
    MissingToken,
    Rejected,
    KeyringUnavailable,
}

impl Connection {
    pub(super) fn is_error(&self) -> bool {
        !matches!(self, Self::Checking | Self::Connected { .. })
    }

    pub(super) fn from_health(
        url: &str,
        result: Result<HealthResponse, HealthError>,
    ) -> Result<String, Self> {
        result
            .map(|body| body.version)
            .map_err(|_| Self::Failed { url: url.into() })
    }

    pub(super) fn from_token(
        result: Result<Option<String>, TokenUnavailable>,
    ) -> Result<String, Self> {
        result
            .map_err(|_| Self::KeyringUnavailable)?
            .filter(|value| !value.is_empty())
            .ok_or(Self::MissingToken)
    }

    pub(super) fn from_session(
        url: &str,
        version: String,
        result: Result<SessionResponse, SessionError>,
    ) -> Self {
        match result {
            Ok(_) => Self::Connected { version },
            Err(SessionError::Rejected) => Self::Rejected,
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
            Connection::from_health("base", Err(error)),
            Err(Connection::Failed { url: "base".into() })
        );
    }
    #[test]
    fn error_http() {
        failed(HealthError::Http);
    }
    #[test]
    fn error_body() {
        failed(HealthError::Body);
    }
    #[test]
    fn error_status() {
        failed(HealthError::Status);
    }
    #[test]
    fn error_network() {
        failed(HealthError::Network);
    }
    proptest! {
        #[test]
        fn conserva_la_version(url: String,version: String){
            let body=HealthResponse{status:"ok".into(),version:version.clone()};
            let actual = Connection::from_health(&url,Ok(body)).unwrap();
            let session = SessionResponse { consumer:"escritorio".into() };
            prop_assert_eq!(Connection::from_session(&url,actual,Ok(session)),Connection::Connected{version});
            for error in [SessionError::Network,SessionError::Http,SessionError::Body] {
                prop_assert_eq!(Connection::from_session(&url,String::new(),Err(error)),Connection::Failed{url:url.clone()});
            }
            prop_assert_eq!(Connection::from_health(&url,Err(HealthError::Network)),Err(Connection::Failed{url}));
        }
    }
}
