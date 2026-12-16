use super::auth::Consumer;
use axum::{Extension, Json};
use finanzas_contract::{Problem, SessionResponse};

#[utoipa::path(get, path = "/api/session", security(("bearer" = [])), responses(
    (status = 200, body = SessionResponse, content_type = "application/json"),
    (status = 401, body = Problem, content_type = "application/problem+json")
))]
pub(super) async fn session(Extension(consumer): Extension<Consumer>) -> Json<SessionResponse> {
    Json(SessionResponse {
        consumer: consumer.0.into(),
    })
}
