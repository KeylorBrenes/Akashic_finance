use std::net::SocketAddr;

pub(super) struct Config {
    pub bind: SocketAddr,
    pub database_url: String,
    pub desktop_token: String,
}

#[derive(Debug, thiserror::Error)]
pub(super) enum ConfigError {
    #[error("FINANZAS_BIND debe contener una dirección IP y un puerto válidos")]
    Bind,
    #[error("Falta la variable DATABASE_URL")]
    Database,
    #[error("Falta la variable FINANZAS_DESKTOP_TOKEN")]
    Token,
    #[error("FINANZAS_DESKTOP_TOKEN debe tener al menos 32 caracteres")]
    ShortToken,
}

impl Config {
    pub(super) fn from_lookup(
        lookup: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, ConfigError> {
        let bind = lookup("FINANZAS_BIND")
            .unwrap_or_else(|| "0.0.0.0:5080".into())
            .parse()
            .map_err(|_| ConfigError::Bind)?;
        let database_url = lookup("DATABASE_URL").ok_or(ConfigError::Database)?;
        let desktop_token = lookup("FINANZAS_DESKTOP_TOKEN").ok_or(ConfigError::Token)?;
        if desktop_token.chars().count() < 32 {
            return Err(ConfigError::ShortToken);
        }
        Ok(Self {
            bind,
            database_url,
            desktop_token,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn config(bind: Option<&str>) -> Result<Config, ConfigError> {
        with_token(bind, Some(&"x".repeat(32)))
    }

    fn with_token(bind: Option<&str>, token: Option<&str>) -> Result<Config, ConfigError> {
        Config::from_lookup(|key| match key {
            "FINANZAS_DESKTOP_TOKEN" => token.map(String::from),
            "DATABASE_URL" => Some("postgres://localhost/db".into()),
            "FINANZAS_BIND" => bind.map(String::from),
            _ => None,
        })
    }

    #[test]
    fn usa_la_direccion_predeterminada() {
        let value = config(None).unwrap();
        assert_eq!(value.bind.to_string(), "0.0.0.0:5080");
        assert_eq!(value.database_url, "postgres://localhost/db");
    }

    #[test]
    fn rechaza_direccion_invalida() {
        assert!(matches!(config(Some("localhost")), Err(ConfigError::Bind)));
    }

    #[test]
    fn exige_la_url_de_la_base() {
        assert!(matches!(
            Config::from_lookup(|_| None),
            Err(ConfigError::Database)
        ));
    }

    #[test]
    fn exige_token_de_al_menos_32_caracteres() {
        assert!(matches!(with_token(None, None), Err(ConfigError::Token)));
        assert!(matches!(
            with_token(None, Some(&"ñ".repeat(31))),
            Err(ConfigError::ShortToken)
        ));
        assert!(with_token(None, Some(&"ñ".repeat(32))).is_ok());
    }

    proptest! {
        #[test]
        fn valida_longitud_sin_revelar_el_token(token in any::<String>()) {
            let result = with_token(None, Some(&token));
            prop_assert_eq!(result.is_ok(), token.chars().count() >= 32);
            if let Err(error) = result {
                prop_assert_eq!(error.to_string(),
                    "FINANZAS_DESKTOP_TOKEN debe tener al menos 32 caracteres");
            }
        }

        #[test]
        fn acepta_solo_direcciones_validas(raw in any::<String>()) {
            prop_assert_eq!(config(Some(&raw)).is_ok(), raw.parse::<SocketAddr>().is_ok());
        }

        #[test]
        fn conserva_la_direccion(addr in any::<SocketAddr>()) {
            let raw = addr.to_string();
            let bind = config(Some(&raw)).unwrap().bind;
            prop_assert_eq!(bind.to_string(), raw);
        }
    }
}
