use super::{AppState, problem};
use axum::{Json, extract::State, http::StatusCode, response::Response};
use finanzas_contract::{HealthResponse, Problem, ReadyResponse};
use std::sync::Arc;

#[utoipa::path(get, path = "/api/health", responses((status = 200, body = HealthResponse)))]
pub(super) async fn health(State(state): State<Arc<AppState>>) -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".into(),
        version: state.version.into(),
    })
}

#[utoipa::path(get, path = "/api/ready", responses(
    (status = 200, body = ReadyResponse),
    (status = 503, body = Problem, content_type = "application/problem+json")
))]
pub(super) async fn ready(
    State(state): State<Arc<AppState>>,
) -> Result<Json<ReadyResponse>, Response> {
    state.db.check().await.map_err(|error| {
        tracing::warn!(%error, "Base de datos no disponible");
        problem::response(
            StatusCode::SERVICE_UNAVAILABLE,
            "https://akashic.local/problems/database-unavailable",
            "Base de datos no disponible",
            "El servicio no puede conectar con su base de datos.",
        )
    })?;
    Ok(Json(ReadyResponse {
        status: "ready".into(),
    }))
}
