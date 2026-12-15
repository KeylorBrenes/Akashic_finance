use std::net::SocketAddr;

pub(super) struct Config {
    pub bind: SocketAddr,
    pub database_url: String,
}

#[derive(Debug, thiserror::Error)]
pub(super) enum ConfigError {
    #[error("FINANZAS_BIND debe contener una dirección IP y un puerto válidos")]
    Bind,
    #[error("Falta la variable DATABASE_URL")]
    Database,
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
        Ok(Self { bind, database_url })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn config(bind: Option<&str>) -> Result<Config, ConfigError> {
        Config::from_lookup(|key| match key {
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

    proptest! {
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
