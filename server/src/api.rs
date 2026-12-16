use axum::{
    extract::{DefaultBodyLimit, Request, State},
    http::{
        header::{CONTENT_TYPE, HOST, ORIGIN},
        HeaderValue, Method, StatusCode,
    },
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use magnus_laser_server::HostState;
use serde::Deserialize;
use serde_json::json;
use std::sync::Arc;
use tower_http::cors::CorsLayer;

const ORIGINS: [&str; 4] = [
    "http://localhost:5173",
    "http://127.0.0.1:5173",
    "http://localhost:4173",
    "http://127.0.0.1:4173",
];

// CORS alone would still allow a browser to send simple state-changing requests.
async fn local_only(State(port): State<u16>, request: Request, next: Next) -> Response {
    let headers = request.headers();
    let host = headers
        .get(HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    let local = ["127.0.0.1", "localhost", "[::1]"]
        .iter()
        .any(|name| host == format!("{name}:{port}"));
    if !local
        || headers
            .get(ORIGIN)
            .is_some_and(|origin| !ORIGINS.iter().any(|allowed| origin == allowed))
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    next.run(request).await
}

pub fn router(port: u16, state: Arc<HostState>) -> Router {
    Router::new()
        .route(
            "/health",
            get(|| async { Json(json!({"status":"ok","service":"magnus-laser"})) }),
        )
        .route("/api/host/start", post(start))
        .route("/api/host/stop", post(stop))
        .route("/api/host/status", get(status))
        .route("/api/host/kick", post(kick))
        .layer(DefaultBodyLimit::max(4096))
        .layer(
            CorsLayer::new()
                .allow_origin(ORIGINS.map(HeaderValue::from_static))
                .allow_methods([Method::GET, Method::POST])
                .allow_headers([CONTENT_TYPE]),
        )
        .layer(middleware::from_fn_with_state(port, local_only))
        .with_state(state)
}

async fn start(State(host): State<Arc<HostState>>) -> Response {
    match host.start().await {
        Ok(info) => Json(info).into_response(),
        Err(err) => {
            eprintln!("{err}");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({"error":"Could not start hosting"})),
            )
                .into_response()
        }
    }
}

async fn stop(State(host): State<Arc<HostState>>) -> impl IntoResponse {
    host.stop().await;
    Json(json!({"status":"stopped"}))
}

async fn status(State(host): State<Arc<HostState>>) -> impl IntoResponse {
    Json(host.status().await)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct KickPlayerRequest {
    peer_id: String,
}

async fn kick(State(host): State<Arc<HostState>>, Json(req): Json<KickPlayerRequest>) -> Response {
    match host.kick_player(&req.peer_id).await {
        Ok(()) => Json(json!({"status":"kicked"})).into_response(),
        Err(_) => (
            StatusCode::NOT_FOUND,
            Json(json!({"error":"Player not found"})),
        )
            .into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use tower::ServiceExt;

    #[tokio::test]
    async fn only_local_clients_can_manage_sessions() {
        let app = router(8080, Arc::default());
        for (host, origin, status) in [
            ("localhost:8080", "http://localhost:5173", StatusCode::OK),
            ("127.0.0.1:8080", "http://127.0.0.1:4173", StatusCode::OK),
            (
                "localhost:8080",
                "https://example.com",
                StatusCode::FORBIDDEN,
            ),
            (
                "example.com",
                "http://localhost:5173",
                StatusCode::FORBIDDEN,
            ),
            ("localhost:8080", "null", StatusCode::FORBIDDEN),
        ] {
            let req = Request::post("/api/host/stop")
                .header(HOST, host)
                .header(ORIGIN, origin)
                .body(Body::empty())
                .unwrap();
            let response = app.clone().oneshot(req).await.unwrap();
            assert_eq!(response.status(), status);
        }
    }
}
