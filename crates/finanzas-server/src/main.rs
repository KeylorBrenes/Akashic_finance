mod config;

use config::Config;
use finanzas_api::{AppState, router};
use finanzas_store::Database;
use std::{io, process::ExitCode};
use tokio::{net::TcpListener, signal};

fn application(db: Database, desktop_token: String) -> axum::Router {
    router(AppState {
        desktop_token,
        db,
        version: env!("CARGO_PKG_VERSION"),
    })
}

async fn shutdown() {
    #[cfg(unix)]
    let mut terminate = signal::unix::signal(signal::unix::SignalKind::terminate())
        .expect("No se pudo registrar SIGTERM");
    #[cfg(unix)]
    tokio::select! {
        result = signal::ctrl_c() => result.expect("No se pudo escuchar Ctrl-C"),
        _ = terminate.recv() => {}
    }
    #[cfg(not(unix))]
    signal::ctrl_c().await.expect("No se pudo escuchar Ctrl-C");
}

#[tokio::main]
async fn main() -> io::Result<ExitCode> {
    tracing_subscriber::fmt()
        .json()
        .with_writer(io::stdout)
        .init();
    let config = match Config::from_lookup(|key| std::env::var(key).ok()) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("{error}");
            return Ok(ExitCode::from(2));
        }
    };
    let db = Database::new(config.database_url);
    if let Err(error) = db.check().await {
        tracing::warn!(%error, "Base de datos no disponible al iniciar");
    }
    let listener = TcpListener::bind(config.bind).await?;
    axum::serve(listener, application(db, config.desktop_token))
        .with_graceful_shutdown(shutdown())
        .await?;
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::{Body, to_bytes},
        http::Request,
    };
    use tower::ServiceExt;

    #[tokio::test]
    async fn vivo_devuelve_la_version_del_servidor() {
        let db = Database::new("postgres://127.0.0.1:1/db".into());
        let app = application(db, "x".repeat(32));
        let request = Request::get("/api/health").body(Body::empty()).unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), 200);
        let bytes = to_bytes(response.into_body(), 1024).await.unwrap();
        let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body["version"], env!("CARGO_PKG_VERSION"));
    }
}
