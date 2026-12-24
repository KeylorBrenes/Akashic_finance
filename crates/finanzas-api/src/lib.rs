mod accounts;
mod auth;
mod entities;
mod health;
mod openapi;
mod problem;
mod session;

use axum::{Router, routing::get};
use finanzas_store::Database;
use std::sync::Arc;

pub struct AppState {
    pub desktop_token: String,
    pub db: Database,
    pub version: &'static str,
}

pub fn router(state: AppState) -> Router {
    let state = Arc::new(state);
    Router::new()
        .route("/api/health", get(health::health))
        .route("/api/ready", get(health::ready))
        .route("/api/openapi.json", get(openapi::document))
        .route("/api/session", get(session::session))
        .route("/api/entities", get(entities::list).post(entities::create))
        .route("/api/accounts", get(accounts::list).post(accounts::create))
        .fallback(problem::not_found)
        .method_not_allowed_fallback(problem::method_not_allowed)
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            auth::require_token,
        ))
        .with_state(state)
}
