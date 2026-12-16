use super::state::Connection;
use crate::{
    api::{health::fetch_health, session::fetch_session},
    token::TokenSource,
};

pub(super) fn check(url: &str, source: &dyn TokenSource) -> Connection {
    let version = match Connection::from_health(url, fetch_health(url)) {
        Ok(version) => version,
        Err(state) => return state,
    };
    let token = match Connection::from_token(source.read()) {
        Ok(token) => token,
        Err(state) => return state,
    };
    Connection::from_session(url, version, fetch_session(url, &token))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::{
        api::health::tests::{HEALTH, SESSION, server},
        token::TokenUnavailable,
    };
    use std::sync::Mutex;

    #[derive(Default)]
    pub(in crate::inicio) struct Source(pub(in crate::inicio) Mutex<Option<&'static str>>);

    impl TokenSource for Source {
        fn read(&self) -> Result<Option<String>, TokenUnavailable> {
            self.0
                .lock()
                .unwrap()
                .map(|s| Ok(Some(s.into())))
                .unwrap_or(Err(TokenUnavailable))
        }
    }

    #[test]
    fn orden_de_consultas() {
        use Connection::*;
        for (value, replies, state) in [
            (Some("abc"), vec![("health", 500, "")], None),
            (None, vec![HEALTH], Some(KeyringUnavailable)),
            (Some(""), vec![HEALTH], Some(MissingToken)),
            (
                Some("abc"),
                vec![HEALTH, ("session", 401, "")],
                Some(Rejected),
            ),
            (Some("abc"), vec![HEALTH, ("session", 500, "")], None),
            (Some("abc"), vec![HEALTH, ("session", 200, "{}")], None),
            (
                Some("abc"),
                vec![HEALTH, SESSION],
                Some(Connected {
                    version: "2.0.1".into(),
                }),
            ),
        ] {
            let mut headers = vec![None];
            if replies.len() == 2 {
                headers.push(Some("Bearer abc".into()));
            }
            let (url, stop) = server(replies);
            assert_eq!(
                check(&url, &Source(Mutex::new(value))),
                state.unwrap_or(Failed { url })
            );
            assert_eq!(stop(), headers);
        }
        assert_eq!(Connection::from_token(Ok(None)), Err(MissingToken));
    }
}
