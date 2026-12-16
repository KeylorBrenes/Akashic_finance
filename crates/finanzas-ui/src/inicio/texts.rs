use super::state::Connection;

pub(super) const TITLE: &str = "Akashic · Finanzas";
pub(super) const RETRY: &str = "Reintentar";

pub(super) fn status(state: &Connection) -> String {
    match state {
        Connection::MissingToken => {
            "Falta el token de este cliente. Guárdalo con: akashic-desktop guardar-token".into()
        }
        Connection::Rejected => "La API rechazó el token de este cliente".into(),
        Connection::KeyringUnavailable => "No pude leer el llavero del sistema".into(),
        Connection::Checking => "Conectando con la API…".into(),
        Connection::Connected { version } => format!("Conectado a la API · versión {version}"),
        Connection::Failed { url } => format!("No pude conectar con la API en {url}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Connection::*;

    #[test]
    fn mensajes_de_conexion() {
        assert_eq!(status(&Checking), "Conectando con la API…");
        assert_eq!(
            status(&Connected {
                version: "1".into()
            }),
            "Conectado a la API · versión 1"
        );
        assert_eq!(
            status(&Failed { url: "base".into() }),
            "No pude conectar con la API en base"
        );
        assert_eq!(
            status(&MissingToken),
            "Falta el token de este cliente. Guárdalo con: akashic-desktop guardar-token"
        );
        assert_eq!(status(&Rejected), "La API rechazó el token de este cliente");
        assert_eq!(
            status(&KeyringUnavailable),
            "No pude leer el llavero del sistema"
        );
    }
}
