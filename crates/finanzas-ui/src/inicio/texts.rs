use super::state::Connection;

pub(super) const TITLE: &str = "Akashic · Finanzas";
pub(super) const RETRY: &str = "Reintentar";

pub(super) fn status(state: &Connection) -> String {
    match state {
        Connection::Checking => "Conectando con la API…".into(),
        Connection::Connected { version } => format!("Conectado a la API · versión {version}"),
        Connection::Failed { url } => format!("No pude conectar con la API en {url}"),
    }
}
