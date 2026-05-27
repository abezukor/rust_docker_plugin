use axum::body::Bytes;
use axum::extract::{FromRequest, Request};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::de::DeserializeOwned;
use serde_json::json;

/// JSON extractor for Docker plugin requests.
///
/// Docker's plugin client doesn't reliably set `Content-Type`, so we don't
/// check it — just deserialize the body as JSON.
pub struct DockerJson<T>(pub T);

impl<S, T> FromRequest<S> for DockerJson<T>
where
    S: Send + Sync,
    T: DeserializeOwned,
{
    type Rejection = Response;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        #[cfg(feature = "tracing")]
        let uri = req.uri().clone();
        #[cfg(feature = "tracing")]
        let content_length = req
            .headers()
            .get(axum::http::header::CONTENT_LENGTH)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_owned());
        let bytes = Bytes::from_request(req, state)
            .await
            .map_err(|e| e.into_response())?;
        serde_json::from_slice(&bytes).map(DockerJson).map_err(|e| {
            #[cfg(feature = "tracing")]
            tracing::error!(
                %uri,
                content_length = ?content_length,
                body_len = bytes.len(),
                body_preview = %String::from_utf8_lossy(&bytes),
                error = %e,
                "rejecting request: invalid json"
            );
            (
                StatusCode::BAD_REQUEST,
                Json(json!({"Err": format!("invalid json: {e}")})),
            )
                .into_response()
        })
    }
}
