mod health;
mod openapi;
mod problem;

use axum::{Router, routing::get};
use finanzas_store::Database;
use std::sync::Arc;

pub struct AppState {
    pub desktop_token: String,
    pub db: Database,
    pub version: &'static str,
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(health::health))
        .route("/api/ready", get(health::ready))
        .route("/api/openapi.json", get(openapi::document))
        .fallback(problem::not_found)
        .method_not_allowed_fallback(problem::method_not_allowed)
        .with_state(Arc::new(state))
}
