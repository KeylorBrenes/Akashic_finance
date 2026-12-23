use axum::{
    Json,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use finanzas_contract::Problem;

pub(super) fn response(status: StatusCode, kind: &str, title: &str, detail: &str) -> Response {
    response_with_field(status, kind, title, detail, None)
}

pub(super) fn response_with_field(
    status: StatusCode,
    kind: &str,
    title: &str,
    detail: &str,
    field: Option<&str>,
) -> Response {
    let problem = Problem {
        kind: kind.into(),
        title: title.into(),
        status: status.as_u16(),
        detail: detail.into(),
        field: field.map(String::from),
    };
    (
        status,
        [(header::CONTENT_TYPE, "application/problem+json")],
        Json(problem),
    )
        .into_response()
}

pub(super) fn unauthorized() -> Response {
    let mut result = response(
        StatusCode::UNAUTHORIZED,
        "https://akashic.local/problems/unauthorized",
        "No autorizado",
        "Falta el token o no es válido.",
    );
    result.headers_mut().insert(
        header::WWW_AUTHENTICATE,
        axum::http::HeaderValue::from_static("Bearer"),
    );
    result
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
