//! The routes of the two listeners.

use std::path::{Path, PathBuf};

use axum::Router;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE, HOST};
use axum::http::{HeaderMap, HeaderValue};
use axum::response::{Html, IntoResponse};
use axum::routing::{get, post, put};
use tower_http::services::{ServeDir, ServeFile};

use super::state::AppState;
use super::web_app;
use crate::admin::photos::{MAX_PHOTO_BYTES, get_photo, put_photo};
use crate::clipboard::{
    get_content as get_clipboard_content, put_content as put_clipboard_content,
};
use crate::connection;
use crate::figures::get_figure_package;
use crate::wallpapers::{WALLPAPER_UPLOAD_LIMIT_BYTES, get_picture, post_picture};
use heem_protocol::clipboard::{CLIPBOARD_CONTENT_ROUTE, MAX_CLIPBOARD_CONTENT_BYTES};

/// The page for tests, and for a server with no `admin/` folder next to it.
const TEST_PAGE: &str = include_str!("pages/test-page.html");

/// The plain HTTP page that explains how to trust the certificate. `{{https_url}}`
/// is replaced by the secure address.
const INSTALL_PAGE: &str = include_str!("pages/install-page.html");

/// The folder next to the server program that holds the installed admin build.
pub(crate) const INSTALLED_ADMIN_DIR_NAME: &str = "admin";

/// The build folder to serve: the configured one, else the installed folder
/// `name` next to the program when it holds an `index.html`, else none.
fn build_dir(
    configured: Option<PathBuf>,
    program_dir: Option<&Path>,
    name: &str,
) -> Option<PathBuf> {
    if configured.is_some() {
        return configured;
    }
    let installed = program_dir?.join(name);
    installed.join("index.html").is_file().then_some(installed)
}

/// The build folder the running server serves: the same resolution for the
/// router and the update keeper, which copies the folder that is really served.
pub(super) fn served_build_dir(configured: Option<PathBuf>, name: &str) -> Option<PathBuf> {
    // Follow symlinks, so a server started through one still finds its install folder.
    let program_dir = std::env::current_exe().ok().and_then(|program| {
        let program = program.canonicalize().unwrap_or(program);
        program.parent().map(Path::to_path_buf)
    });
    build_dir(configured, program_dir.as_deref(), name)
}

/// The admin build folder the running server serves.
pub(crate) fn served_admin_dir(configured: Option<PathBuf>) -> Option<PathBuf> {
    served_build_dir(configured, INSTALLED_ADMIN_DIR_NAME)
}

/// The first part of every address of the admin panel, such as `devices` in
/// `/devices/<device id>`. A test of the panel compares them with its pages.
const PANEL_PAGES: [&str; 31] = [
    "about",
    "about-you",
    "admin-access",
    "ai-providers",
    "ai-tools",
    "appearance",
    "assistants",
    "audit",
    "backups",
    "clipboard",
    "conversations",
    "devices",
    "email",
    "feedback",
    "google-sign-in",
    "help",
    "household",
    "lists",
    "live-information",
    "menu",
    "notifications",
    "people",
    "profile",
    "requests",
    "settings",
    "speech",
    "summoning",
    "timers",
    "usage",
    "vault",
    "wallpapers",
];

/// The pages that have an address for what is open on them.
const PANEL_PAGES_WITH_ITEMS: [&str; 8] = [
    "assistants",
    "devices",
    "email",
    "feedback",
    "notifications",
    "people",
    "requests",
    "wallpapers",
];

/// The addresses of the panel's pages and of what is open on one: each gives the
/// panel, which finds its own way. Any other address is not found.
fn panel_addresses(index: &Path) -> Router {
    let pages = PANEL_PAGES.iter().map(|page| format!("/{page}"));
    let items = PANEL_PAGES_WITH_ITEMS
        .iter()
        .map(|page| format!("/{page}/{{item}}"));
    pages.chain(items).fold(Router::new(), |router, address| {
        router.route_service(&address, ServeFile::new(index))
    })
}

/// The routes of the HTTPS listener: the `/connection` WebSocket and the page.
/// The page is the admin panel's build folder (an address of the panel gets its
/// `index.html`, so the panel's own routes work). That is the folder the config
/// names, else the `admin` folder next to the server program when it holds an
/// `index.html`. With neither, it is the test page. The web app is at `/app`
/// when its build folder is there.
pub fn https_router(state: AppState) -> Router {
    let web_app = web_app::served_web_app_dir(state.config.web_app_dir.clone()).map(|dir| {
        tracing::info!(folder = %dir.display(), "serving the web app build");
        web_app::router(dir, state.clone())
    });
    let admin_dir = served_admin_dir(state.config.admin_dir.clone());
    match &admin_dir {
        Some(dir) => tracing::info!(folder = %dir.display(), "serving the admin panel build"),
        None => tracing::warn!("no admin panel build found, serving the test page"),
    }
    let router = Router::new()
        .route("/connection", get(connection::upgrade))
        .route(
            "/people/{person_id}/photo",
            put(put_photo).layer(DefaultBodyLimit::max(MAX_PHOTO_BYTES)),
        )
        .route("/people/{person_id}/photo", get(get_photo))
        .route(
            CLIPBOARD_CONTENT_ROUTE,
            put(put_clipboard_content)
                .layer(DefaultBodyLimit::max(MAX_CLIPBOARD_CONTENT_BYTES as usize)),
        )
        .route(CLIPBOARD_CONTENT_ROUTE, get(get_clipboard_content))
        .route(
            "/wallpapers/galleries/{gallery_id}/pictures",
            post(post_picture).layer(DefaultBodyLimit::max(WALLPAPER_UPLOAD_LIMIT_BYTES)),
        )
        .route("/wallpapers/pictures/{picture_id}", get(get_picture))
        .route("/figures/{file_name}", get(get_figure_package));
    let router = match admin_dir {
        Some(dir) => {
            let panel = panel_addresses(&dir.join("index.html"));
            router.fallback_service(ServeDir::new(dir).fallback(panel))
        }
        None => router.route("/", get(test_page)),
    };
    // The media routes carry their own state; the play token in the address is
    // their login.
    let media = crate::media::route::router(state.media.clone());
    let router = router.with_state(state).merge(media);
    match web_app {
        Some(web_app) => router.merge(web_app),
        None => router,
    }
}

/// The routes of the plain HTTP listener: the install page and the certificate.
/// Who types the web app's address without `https` gets the install page too.
pub fn http_router(state: AppState) -> Router {
    Router::new()
        .route("/", get(install_page))
        .route("/app", get(install_page))
        .route("/app/", get(install_page))
        .route("/app/{*page}", get(install_page))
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
    fn configured_admin_folder_wins() {
        let program = tempfile::tempdir().unwrap();
        let installed = program.path().join(INSTALLED_ADMIN_DIR_NAME);
        std::fs::create_dir(&installed).unwrap();
        std::fs::write(installed.join("index.html"), "x").unwrap();
        let configured = PathBuf::from("/somewhere/else");
        assert_eq!(
            build_dir(
                Some(configured.clone()),
                Some(program.path()),
                INSTALLED_ADMIN_DIR_NAME
            ),
            Some(configured)
        );
    }

    #[test]
    fn installed_admin_folder_with_index_is_used() {
        let program = tempfile::tempdir().unwrap();
        let installed = program.path().join(INSTALLED_ADMIN_DIR_NAME);
        std::fs::create_dir(&installed).unwrap();
        std::fs::write(installed.join("index.html"), "x").unwrap();
        assert_eq!(
            build_dir(None, Some(program.path()), INSTALLED_ADMIN_DIR_NAME),
            Some(installed)
        );
    }

    #[test]
    fn admin_folder_without_index_is_not_used() {
        let program = tempfile::tempdir().unwrap();
        std::fs::create_dir(program.path().join(INSTALLED_ADMIN_DIR_NAME)).unwrap();
        assert_eq!(
            build_dir(None, Some(program.path()), INSTALLED_ADMIN_DIR_NAME),
            None
        );
        assert_eq!(build_dir(None, None, INSTALLED_ADMIN_DIR_NAME), None);
    }

    #[test]
    fn host_header_loses_its_port() {
        assert_eq!(host_without_port("heem.local:80"), "heem.local");
        assert_eq!(host_without_port("[::1]:8080"), "[::1]");
        assert_eq!(host_without_port("192.168.1.5"), "192.168.1.5");
    }
}
