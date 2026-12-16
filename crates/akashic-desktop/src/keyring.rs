use finanzas_ui::token::{TokenSource, TokenUnavailable};
use keyring::{Entry, Error};

pub fn entry() -> keyring::Result<Entry> {
    Entry::new("akashic-finanzas", "escritorio")
}

pub fn save(entry: &Entry, token: &str) -> keyring::Result<()> {
    entry.set_password(token)
}

pub struct KeyringToken {
    pub entry: keyring::Result<Entry>,
}

impl TokenSource for KeyringToken {
    fn read(&self) -> Result<Option<String>, TokenUnavailable> {
        match self
            .entry
            .as_ref()
            .map_err(|_| TokenUnavailable)?
            .get_password()
        {
            Ok(value) => Ok(Some(value)),
            Err(Error::NoEntry) => Ok(None),
            Err(_) => Err(TokenUnavailable),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use keyring::mock::MockCredential;

    pub(crate) fn mock() -> Entry {
        Entry::new_with_credential(Box::new(MockCredential::default()))
    }

    #[test]
    fn lee_el_ultimo_token_guardado() {
        let source = KeyringToken { entry: Ok(mock()) };
        for value in ["primero", "segundo"] {
            save(source.entry.as_ref().unwrap(), value).unwrap();
            assert_eq!(source.read(), Ok(Some(value.into())));
        }
    }

    #[test]
    fn distingue_ausencia_y_error() {
        let source = KeyringToken { entry: Ok(mock()) };
        assert_eq!(source.read(), Ok(None));
        source
            .entry
            .as_ref()
            .unwrap()
            .get_credential()
            .downcast_ref::<MockCredential>()
            .unwrap()
            .set_error(Error::PlatformFailure(Box::new(std::io::Error::other(
                "error",
            ))));
        assert_eq!(source.read(), Err(TokenUnavailable));
    }
}
