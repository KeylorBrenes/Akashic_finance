use super::{AppState, problem};
use axum::{
    extract::{Request, State},
    http::header::AUTHORIZATION,
    middleware::Next,
    response::Response,
};
use std::sync::Arc;
use subtle::ConstantTimeEq;

const OPEN: [&str; 2] = ["/api/health", "/api/ready"];

#[derive(Clone, PartialEq)]
pub(super) struct Consumer(pub &'static str);

pub(super) async fn require_token(
    State(state): State<Arc<AppState>>,
    mut request: Request,
    next: Next,
) -> Response {
    if OPEN.contains(&request.uri().path()) {
        return next.run(request).await;
    }
    let mut headers = request.headers().get_all(AUTHORIZATION).iter();
    let valid = headers
        .next()
        .and_then(|value| value.as_bytes().strip_prefix(b"Bearer "))
        .is_some_and(|token| token.ct_eq(state.desktop_token.as_bytes()).into());
    if !valid || headers.next().is_some() {
        tracing::warn!(path = %request.uri().path(), "token rechazado");
        return problem::unauthorized();
    }
    request.extensions_mut().insert(Consumer("escritorio"));
    next.run(request).await
}
