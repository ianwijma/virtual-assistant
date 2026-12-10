//! The routes of the two listeners.

use axum::Router;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE, HOST};
use axum::http::{HeaderMap, HeaderValue};
use axum::response::{Html, IntoResponse};
use axum::routing::{get, put};
use tower_http::services::{ServeDir, ServeFile};

use super::state::AppState;
use crate::admin::photos::{MAX_PHOTO_BYTES, get_photo, put_photo};
use crate::connection;

/// The page that stands in for the admin panel's build until that exists. A
/// real build folder replaces it later.
const TEST_PAGE: &str = include_str!("pages/test-page.html");

/// The plain HTTP page that explains how to trust the certificate. `{{https_url}}`
/// is replaced by the secure address.
const INSTALL_PAGE: &str = include_str!("pages/install-page.html");

/// The routes of the HTTPS listener: the `/connection` WebSocket and the page.
/// The page is the admin panel's build folder when the config names one (an
/// unknown path gets its `index.html`, so the panel's own routes work), and the
/// test page otherwise.
pub fn https_router(state: AppState) -> Router {
    let admin_dir = state.config.admin_dir.clone();
    let router = Router::new()
        .route("/connection", get(connection::upgrade))
        .route(
            "/people/{person_id}/photo",
            put(put_photo).layer(DefaultBodyLimit::max(MAX_PHOTO_BYTES)),
        )
        .route("/people/{person_id}/photo", get(get_photo));
    let router = match admin_dir {
        Some(dir) => {
            let index = dir.join("index.html");
            router.fallback_service(ServeDir::new(dir).fallback(ServeFile::new(index)))
        }
        None => router.route("/", get(test_page)),
    };
    router.with_state(state)
}

/// The routes of the plain HTTP listener: the install page and the certificate.
pub fn http_router(state: AppState) -> Router {
    Router::new()
        .route("/", get(install_page))
        .route("/ca.crt", get(ca_certificate))
        .with_state(state)
}

async fn test_page() -> Html<&'static str> {
    Html(TEST_PAGE)
}

async fn install_page(State(state): State<AppState>, headers: HeaderMap) -> Html<String> {
    let host = headers
        .get(HOST)
        .and_then(|value| value.to_str().ok())
        .map(host_without_port)
        .unwrap_or("localhost");
    let https_port = state.https_port();
    let https_url = if https_port == 443 {
        format!("https://{host}/")
    } else {
        format!("https://{host}:{https_port}/")
    };
    Html(INSTALL_PAGE.replace("{{https_url}}", &escape_html(&https_url)))
}

async fn ca_certificate(State(state): State<AppState>) -> impl IntoResponse {
    (
        [
            (
                CONTENT_TYPE,
                HeaderValue::from_static("application/x-x509-ca-cert"),
            ),
            (
                CONTENT_DISPOSITION,
                HeaderValue::from_static("attachment; filename=\"heem-ca.crt\""),
            ),
        ],
        state.ca_certificate_pem.to_string(),
    )
}

/// A `Host` header value without its port: `heem.local:80` gives `heem.local`
/// and `[::1]:80` gives `[::1]`.
fn host_without_port(host: &str) -> &str {
    if host.starts_with('[') {
        host.find(']').map_or(host, |end| &host[..=end])
    } else {
        host.split(':').next().unwrap_or(host)
    }
}

/// Make text safe to put in an HTML page.
fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_header_loses_its_port() {
        assert_eq!(host_without_port("heem.local:80"), "heem.local");
        assert_eq!(host_without_port("[::1]:8080"), "[::1]");
        assert_eq!(host_without_port("192.168.1.5"), "192.168.1.5");
    }
}
