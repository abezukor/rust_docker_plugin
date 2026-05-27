use axum::extract::State;
use axum::routing::post;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use std::ops::Deref;
use std::sync::Arc;

mod docker_json;
pub mod volume;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Manifest {
    implements: Vec<String>,
}

#[cfg_attr(
    feature = "tracing",
    tracing::instrument(skip_all, fields(method = "Activate"))
)]
async fn activate(s: State<Arc<Vec<String>>>) -> Json<Manifest> {
    Json(Manifest {
        implements: s.0.deref().clone(),
    })
}

pub fn router(implements: Vec<String>) -> Router {
    Router::new()
        .route("/Plugin.Activate", post(activate))
        .with_state(Arc::new(implements))
}
