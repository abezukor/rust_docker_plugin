use crate::docker_json::DockerJson;
use anyhow::Result;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;

pub const IMPLEMENTS_VOLUME: &str = "VolumeDriver";

/// Empty success response — serializes to `{}`.
/// Docker's plugin protocol requires a JSON body on every response.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct Empty {}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct CreateRequest<Opts> {
    pub name: String,
    #[serde(rename = "Opts")]
    pub options: Opts,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct RemoveRequest {
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct MountRequest {
    pub name: String,
    #[serde(rename = "ID")]
    pub id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct MountResponse {
    pub mountpoint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct UnmountRequest {
    pub name: String,
    #[serde(rename = "ID")]
    pub id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct PathRequest {
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct PathResponse {
    pub mountpoint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct GetRequest {
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct GetResponse<Status> {
    pub volume: Option<Volume<Status>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct CapabilitiesResponse {
    pub capabilities: Capabilities,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Capabilities {
    pub scope: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct ListResponse<Status> {
    pub volumes: Vec<Volume<Status>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Volume<Status> {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mountpoint: Option<PathBuf>,
    pub status: Status,
}

pub trait Driver: Send + Sync + 'static {
    type Opts: Send + Serialize + DeserializeOwned;
    type Status: Serialize + DeserializeOwned;

    fn create(&self, req: CreateRequest<Self::Opts>) -> impl Future<Output = Result<()>> + Send;
    fn list(&self) -> impl Future<Output = Result<ListResponse<Self::Status>>> + Send;
    fn get(
        &self,
        req: GetRequest,
    ) -> impl Future<Output = Result<GetResponse<Self::Status>>> + Send;
    fn remove(&self, req: RemoveRequest) -> impl Future<Output = Result<()>> + Send;
    fn path(&self, req: PathRequest) -> impl Future<Output = Result<PathResponse>> + Send;
    fn mount(&self, req: MountRequest) -> impl Future<Output = Result<MountResponse>> + Send;
    fn unmount(&self, req: UnmountRequest) -> impl Future<Output = Result<()>> + Send;

    fn capabilities(&self) -> impl Future<Output = CapabilitiesResponse> + Send;
}

// Make our own error that wraps `anyhow::Error`.
pub struct DriverError(anyhow::Error);

// This enables using `?` on functions that return `Result<_, anyhow::Error>` to turn them into
// `Result<_, AppError>`. That way you don't need to do that manually.
impl<E> From<E> for DriverError
where
    E: Into<anyhow::Error>,
{
    fn from(err: E) -> Self {
        Self(err.into())
    }
}

// Tell axum how to convert `DriverError` into a response.
impl IntoResponse for DriverError {
    fn into_response(self) -> Response {
        #[cfg(feature = "tracing")]
        tracing::error!(error = ?self.0, "driver returned error");
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"Err":format!("Something went wrong: {}", self.0)})),
        )
            .into_response()
    }
}

#[cfg_attr(
    feature = "tracing",
    tracing::instrument(skip_all, fields(method = "Create", volume = %req.0.name))
)]
async fn create<D: Driver>(
    d: State<Arc<D>>,
    req: DockerJson<CreateRequest<D::Opts>>,
) -> Result<Json<Empty>, DriverError> {
    d.create(req.0).await?;
    Ok(Json(Empty {}))
}

#[cfg_attr(
    feature = "tracing",
    tracing::instrument(skip_all, fields(method = "Get", volume = %req.0.name))
)]
async fn get<D: Driver>(
    d: State<Arc<D>>,
    req: DockerJson<GetRequest>,
) -> Result<Json<GetResponse<D::Status>>, DriverError> {
    Ok(Json(d.get(req.0).await?))
}

#[cfg_attr(
    feature = "tracing",
    tracing::instrument(skip_all, fields(method = "List"))
)]
async fn list<D: Driver>(d: State<Arc<D>>) -> Result<Json<ListResponse<D::Status>>, DriverError> {
    Ok(Json(d.list().await?))
}

#[cfg_attr(
    feature = "tracing",
    tracing::instrument(skip_all, fields(method = "Remove", volume = %req.0.name))
)]
async fn remove<D: Driver>(
    d: State<Arc<D>>,
    req: DockerJson<RemoveRequest>,
) -> Result<Json<Empty>, DriverError> {
    d.remove(req.0).await?;
    Ok(Json(Empty {}))
}

#[cfg_attr(
    feature = "tracing",
    tracing::instrument(skip_all, fields(method = "Path", volume = %req.0.name))
)]
async fn path<D: Driver>(
    d: State<Arc<D>>,
    req: DockerJson<PathRequest>,
) -> Result<Json<PathResponse>, DriverError> {
    Ok(Json(d.path(req.0).await?))
}

#[cfg_attr(
    feature = "tracing",
    tracing::instrument(skip_all, fields(method = "Mount", volume = %req.0.name, id = %req.0.id))
)]
async fn mount<D: Driver>(
    d: State<Arc<D>>,
    req: DockerJson<MountRequest>,
) -> Result<Json<MountResponse>, DriverError> {
    Ok(Json(d.mount(req.0).await?))
}

#[cfg_attr(
    feature = "tracing",
    tracing::instrument(skip_all, fields(method = "Unmount", volume = %req.0.name, id = %req.0.id))
)]
async fn unmount<D: Driver>(
    d: State<Arc<D>>,
    req: DockerJson<UnmountRequest>,
) -> Result<Json<Empty>, DriverError> {
    d.unmount(req.0).await?;
    Ok(Json(Empty {}))
}

#[cfg_attr(
    feature = "tracing",
    tracing::instrument(skip_all, fields(method = "Capabilities"))
)]
async fn capabilities<D: Driver>(
    d: State<Arc<D>>,
) -> Result<Json<CapabilitiesResponse>, DriverError> {
    Ok(Json(d.capabilities().await))
}

pub fn router<D: Driver>(d: Arc<D>) -> Router {
    Router::new()
        .route("/VolumeDriver.Create", post(create))
        .route("/VolumeDriver.Get", post(get))
        .route("/VolumeDriver.List", post(list))
        .route("/VolumeDriver.Remove", post(remove))
        .route("/VolumeDriver.Path", post(path))
        .route("/VolumeDriver.Mount", post(mount))
        .route("/VolumeDriver.Unmount", post(unmount))
        .route("/VolumeDriver.Capabilities", post(capabilities))
        .with_state(d)
}
