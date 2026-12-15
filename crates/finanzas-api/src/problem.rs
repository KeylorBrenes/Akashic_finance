use axum::{
    Json,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use finanzas_contract::Problem;

pub(super) fn response(status: StatusCode, kind: &str, title: &str, detail: &str) -> Response {
    let problem = Problem {
        kind: kind.into(),
        title: title.into(),
        status: status.as_u16(),
        detail: detail.into(),
    };
    (
        status,
        [(header::CONTENT_TYPE, "application/problem+json")],
        Json(problem),
    )
        .into_response()
}

pub(super) async fn not_found() -> Response {
    response(
        StatusCode::NOT_FOUND,
        "about:blank",
        "No encontrado",
        "La ruta no existe.",
    )
}

pub(super) async fn method_not_allowed() -> Response {
    response(
        StatusCode::METHOD_NOT_ALLOWED,
        "about:blank",
        "Método no permitido",
        "La ruta no admite este método.",
    )
}
