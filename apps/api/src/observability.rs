use axum::{
    Extension,
    extract::State,
    http::{HeaderValue, StatusCode, header::CONTENT_TYPE},
    middleware::Next,
    response::Response,
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};

#[derive(Clone, Default)]
pub struct MetricsState(Arc<MetricsInner>);

#[derive(Default)]
struct MetricsInner {
    requests_total: AtomicU64,
    duration_nanos_total: AtomicU64,
    duration_le_100ms: AtomicU64,
    duration_le_500ms: AtomicU64,
    duration_le_1s: AtomicU64,
    duration_le_5s: AtomicU64,
    responses_2xx: AtomicU64,
    responses_3xx: AtomicU64,
    responses_4xx: AtomicU64,
    responses_5xx: AtomicU64,
}

impl MetricsState {
    fn record(&self, status: StatusCode, elapsed_nanos: u64) {
        self.0.requests_total.fetch_add(1, Ordering::Relaxed);
        self.0
            .duration_nanos_total
            .fetch_add(elapsed_nanos, Ordering::Relaxed);
        if elapsed_nanos <= 100_000_000 {
            self.0.duration_le_100ms.fetch_add(1, Ordering::Relaxed);
        }
        if elapsed_nanos <= 500_000_000 {
            self.0.duration_le_500ms.fetch_add(1, Ordering::Relaxed);
        }
        if elapsed_nanos <= 1_000_000_000 {
            self.0.duration_le_1s.fetch_add(1, Ordering::Relaxed);
        }
        if elapsed_nanos <= 5_000_000_000 {
            self.0.duration_le_5s.fetch_add(1, Ordering::Relaxed);
        }
        let counter = match status.as_u16() {
            200..=299 => &self.0.responses_2xx,
            300..=399 => &self.0.responses_3xx,
            400..=499 => &self.0.responses_4xx,
            _ => &self.0.responses_5xx,
        };
        counter.fetch_add(1, Ordering::Relaxed);
    }

    fn render(&self) -> String {
        let requests = self.0.requests_total.load(Ordering::Relaxed);
        let duration_nanos = self.0.duration_nanos_total.load(Ordering::Relaxed);
        format!(
            "# HELP orvex_http_requests_total Total HTTP requests handled.\n\
             # TYPE orvex_http_requests_total counter\n\
             orvex_http_requests_total {requests}\n\
             # HELP orvex_http_request_duration_seconds HTTP request duration in seconds.\n\
             # TYPE orvex_http_request_duration_seconds histogram\n\
             orvex_http_request_duration_seconds_bucket{{le=\"0.1\"}} {}\n\
             orvex_http_request_duration_seconds_bucket{{le=\"0.5\"}} {}\n\
             orvex_http_request_duration_seconds_bucket{{le=\"1\"}} {}\n\
             orvex_http_request_duration_seconds_bucket{{le=\"5\"}} {}\n\
             orvex_http_request_duration_seconds_bucket{{le=\"+Inf\"}} {requests}\n\
             orvex_http_request_duration_seconds_sum {}.{:09}\n\
             orvex_http_request_duration_seconds_count {requests}\n\
             # HELP orvex_http_responses_total HTTP responses by status class.\n\
             # TYPE orvex_http_responses_total counter\n\
             orvex_http_responses_total{{status_class=\"2xx\"}} {}\n\
             orvex_http_responses_total{{status_class=\"3xx\"}} {}\n\
             orvex_http_responses_total{{status_class=\"4xx\"}} {}\n\
             orvex_http_responses_total{{status_class=\"5xx\"}} {}\n",
            self.0.duration_le_100ms.load(Ordering::Relaxed),
            self.0.duration_le_500ms.load(Ordering::Relaxed),
            self.0.duration_le_1s.load(Ordering::Relaxed),
            self.0.duration_le_5s.load(Ordering::Relaxed),
            duration_nanos / 1_000_000_000,
            duration_nanos % 1_000_000_000,
            self.0.responses_2xx.load(Ordering::Relaxed),
            self.0.responses_3xx.load(Ordering::Relaxed),
            self.0.responses_4xx.load(Ordering::Relaxed),
            self.0.responses_5xx.load(Ordering::Relaxed),
        )
    }
}

pub async fn prometheus_metrics(
    Extension(metrics): Extension<MetricsState>,
) -> ([(axum::http::header::HeaderName, &'static str); 1], String) {
    (
        [(CONTENT_TYPE, "text/plain; version=0.0.4; charset=utf-8")],
        metrics.render(),
    )
}

pub async fn request_context(
    State(metrics): State<MetricsState>,
    mut request: axum::extract::Request,
    next: Next,
) -> Response {
    request.extensions_mut().insert(metrics.clone());
    let request_id = uuid::Uuid::new_v4();
    let method = request.method().clone();
    let path = request.uri().path().to_owned();
    let started = Instant::now();
    let mut response = next.run(request).await;
    let elapsed = started.elapsed();
    metrics.record(
        response.status(),
        u64::try_from(elapsed.as_nanos().min(u128::from(u64::MAX))).unwrap_or(u64::MAX),
    );
    if let Ok(value) = HeaderValue::from_str(&request_id.to_string()) {
        response.headers_mut().insert("x-request-id", value);
    }
    tracing::info!(
        %request_id,
        %method,
        %path,
        status = response.status().as_u16(),
        elapsed_ms = elapsed.as_millis(),
        "HTTP request completed"
    );
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metrics_count_requests_status_classes_and_duration_buckets() {
        let metrics = MetricsState::default();
        metrics.record(StatusCode::OK, 50_000_000);
        metrics.record(StatusCode::NOT_FOUND, 2_500_000_000);
        let output = metrics.render();
        assert!(output.contains("orvex_http_requests_total 2"));
        assert!(output.contains("status_class=\"2xx\"} 1"));
        assert!(output.contains("status_class=\"4xx\"} 1"));
        assert!(output.contains("orvex_http_request_duration_seconds_bucket{le=\"0.1\"} 1"));
        assert!(output.contains("orvex_http_request_duration_seconds_bucket{le=\"0.5\"} 1"));
        assert!(output.contains("orvex_http_request_duration_seconds_bucket{le=\"1\"} 1"));
        assert!(output.contains("orvex_http_request_duration_seconds_bucket{le=\"5\"} 2"));
        assert!(output.contains("orvex_http_request_duration_seconds_count 2"));
        assert!(output.contains("orvex_http_request_duration_seconds_sum 2.550000000"));
    }
}
