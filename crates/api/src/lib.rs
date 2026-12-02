//! HTTP surface for FleetPulse.
//!
//! M1: health endpoints. M2: telemetry ingestion with device-key auth.

#![forbid(unsafe_code)]

pub mod alerts;
pub mod auth;
pub mod config;
pub mod devices;
pub mod error;
pub mod extract;
pub mod pagination;
pub mod routes;
pub mod state;
pub mod telemetry;

use axum::http::Request;
use axum::Router;
use tower_http::request_id::{
    MakeRequestUuid, PropagateRequestIdLayer, RequestId, SetRequestIdLayer,
};
use tower_http::trace::{MakeSpan, TraceLayer};
use tracing::Span;

use crate::state::AppState;

/// Build the full application router.
pub fn app(state: AppState) -> Router {
    // `Router::layer` wraps the service, so the *last* layer applied is the
    // outermost one and sees the request first. The effective order is thus
    // SetRequestId -> Trace -> PropagateRequestId, as required by tower-http:
    // the id must exist before tracing, and be on the response before tracing
    // logs it.
    routes::router(state)
        .layer(PropagateRequestIdLayer::x_request_id())
        .layer(TraceLayer::new_for_http().make_span_with(RequestIdSpan))
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
}

/// Span fields for request tracing.
///
/// Deliberately does not use `include_headers(true)`: device and operator
/// keys are carried in headers and must never be written to logs. Instead,
/// only the generated `request_id` is pulled from the request extensions.
#[derive(Debug, Clone, Copy, Default)]
struct RequestIdSpan;

impl<B> MakeSpan<B> for RequestIdSpan {
    fn make_span(&mut self, request: &Request<B>) -> Span {
        let request_id = request
            .extensions()
            .get::<RequestId>()
            .and_then(|id| id.header_value().to_str().ok())
            .unwrap_or("<none>");

        tracing::span!(
            tracing::Level::INFO,
            "request",
            method = %request.method(),
            uri = %request.uri(),
            version = ?request.version(),
            request_id = request_id,
        )
    }
}
