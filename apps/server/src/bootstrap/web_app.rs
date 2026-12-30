//! The web app's build, served at `/app` on the HTTPS listener.

use std::net::IpAddr;
use std::path::PathBuf;

use axum::Router;
use axum::extract::{Request, State};
use axum::http::header::{
    CACHE_CONTROL, CONTENT_TYPE, HOST, IF_MODIFIED_SINCE, IF_UNMODIFIED_SINCE,
};
use axum::http::uri::{Authority, PathAndQuery};
use axum::http::{HeaderValue, Method, Uri};
use axum::middleware::{Next, from_fn_with_state};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::get;
use heem_protocol::session::{ServerAddressKind, WebAppVersion};
use tower_http::services::ServeDir;

use super::state::AppState;
use crate::pairing::household_address;
use crate::settings::SqliteSettingStore;
use crate::update::running_version;

/// The folder next to the server program that holds the installed web app build.
pub(crate) const INSTALLED_WEB_APP_DIR_NAME: &str = "web-app";

/// The files under this path have a hash of their content in their name.
const HASHED_FILES: &str = "/app/assets/";

/// The web app build folder the running server serves: the configured one, else
/// the installed folder next to the program when it holds an `index.html`.
pub(crate) fn served_web_app_dir(configured: Option<PathBuf>) -> Option<PathBuf> {
    super::routes::served_build_dir(configured, INSTALLED_WEB_APP_DIR_NAME)
}

/// The routes under `/app`, which serve the build in `dir`.
pub(super) fn router(dir: PathBuf, state: AppState) -> Router {
    // An address of a page is turned into `index.html` before it gets here, so no
    // folder gives a page or a redirect.
    let files = ServeDir::new(dir).append_index_html_on_directories(false);
    Router::new()
        .nest_service("/app", files)
        .route_layer(from_fn_with_state(state, open))
        // After the layer, so it is answered where it was asked and never sent on.
        .route("/app/version.json", get(version))
}

/// The version of this server, asked by a web app before it connects.
async fn version() -> impl IntoResponse {
    let version = WebAppVersion {
        server_version: running_version(),
    };
    let headers = [
        (CONTENT_TYPE, "application/json"),
        (CACHE_CONTROL, "no-store"),
    ];
    // Writing one string field as JSON cannot fail.
    (headers, serde_json::to_string(&version).unwrap_or_default())
}

/// Answer one request under `/app`: send it to the right address, or serve the
/// file, and say how long the browser may keep it.
async fn open(State(state): State<AppState>, mut request: Request, next: Next) -> Response {
    let path = request.uri().path().to_owned();
    let reads = matches!(*request.method(), Method::GET | Method::HEAD);
    let target = request
        .uri()
        .path_and_query()
        .map_or("/app", PathAndQuery::as_str)
        .to_owned();
    // Only a page asks for the hashed files, and it was sent on before.
    let elsewhere = (reads && !path.starts_with(HASHED_FILES))
        .then(|| to_household_address(&state, &request, &target))
        .flatten()
        .or_else(|| (reads && path == "/app").then(|| with_slash(&target)));
    let mut response = match elsewhere {
        Some(location) => Redirect::temporary(&location).into_response(),
        None => {
            // A step back brings files with older times, so "changed since?"
            // must not be answered with "no".
            request.headers_mut().remove(IF_MODIFIED_SINCE);
            request.headers_mut().remove(IF_UNMODIFIED_SINCE);
            if is_page(&path) {
                let mut parts = request.uri().clone().into_parts();
                parts.path_and_query = Some(PathAndQuery::from_static("/app/index.html"));
                if let Ok(uri) = Uri::from_parts(parts) {
                    *request.uri_mut() = uri;
                }
            }
            next.run(request).await
        }
    };
    // Only a hashed name always means the same content. Everything else must be
    // asked for again, or a browser keeps a page after a step back: the older
    // file has an older time, so asking "changed since?" would get 304.
    let keep = if path.starts_with(HASHED_FILES) && response.status().is_success() {
        "public, max-age=31536000, immutable"
    } else {
        "no-store"
    };
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static(keep));
    response
}

/// Whether this is the address of a page, such as `/app/` or `/app/lists`, and not
/// of a file: the web app is one `index.html`, which finds its own way. A file has
/// a dot in its name, so one that is gone is not answered with the page.
fn is_page(path: &str) -> bool {
    let Some(page) = path.strip_prefix("/app/") else {
        return false;
    };
    let (folder, _) = page.split_once('/').unwrap_or((page, ""));
    let (_, name) = page.rsplit_once('/').unwrap_or(("", page));
    folder != "assets" && !name.contains('.')
}

/// Where this request belongs when it came to another address than the
/// household's. A setting that cannot be read leaves the page where it is.
fn to_household_address(state: &AppState, request: &Request, target: &str) -> Option<String> {
    // First whether it is fixed: from then on the address never changes, so the
    // one read after it is the fixed one.
    let is_fixed = state
        .identity
        .household_address_fixed()
        .inspect_err(|error| tracing::warn!("cannot tell if the address is fixed: {error}"))
        .ok()?;
    let settings = SqliteSettingStore::new(state.database.clone());
    let household = household_address::stored(&settings)
        .inspect_err(|error| tracing::warn!("cannot read the household's address: {error}"))
        .ok()?;
    household_redirect(
        asked_host(request).as_deref(),
        household.as_deref(),
        is_fixed,
        state.https_port(),
        target,
    )
}

/// The host the browser asked for, without the port: the `:authority` of HTTP/2,
/// else the `Host` header.
fn asked_host(request: &Request) -> Option<String> {
    let authority = match request.uri().authority() {
        Some(authority) => authority.clone(),
        None => request
            .headers()
            .get(HOST)?
            .to_str()
            .ok()?
            .parse::<Authority>()
            .ok()?,
    };
    Some(authority.host().to_owned()).filter(|host| !host.is_empty())
}

/// `/app` with its slash, keeping the query.
fn with_slash(target: &str) -> String {
    match target.strip_prefix("/app") {
        Some(rest) if rest.is_empty() || rest.starts_with('?') => format!("/app/{rest}"),
        _ => target.to_owned(),
    }
}

/// The address at the household's address for a request that came to `host`.
/// None when it is served where it was opened.
fn household_redirect(
    host: Option<&str>,
    household: Option<&str>,
    is_fixed: bool,
    port: u16,
    path_and_query: &str,
) -> Option<String> {
    let host = host?;
    let household = household.filter(|_| is_fixed)?;
    // Ports are not compared: a container may publish another one, and the
    // browser would be sent round and round.
    if household_address::household_host(host).as_deref() == Some(household) || is_tailscale(host) {
        return None;
    }
    let named = match household.parse::<IpAddr>() {
        Ok(IpAddr::V6(_)) => format!("[{household}]"),
        _ => household.to_owned(),
    };
    let port = if port == 443 {
        String::new()
    } else {
        format!(":{port}")
    };
    let target = with_slash(path_and_query);
    Some(format!("https://{named}{port}{target}"))
}

/// Whether the browser reached the server over Tailscale, which may be the only
/// way it has when it is away from home.
fn is_tailscale(host: &str) -> bool {
    let host = host.strip_suffix('.').unwrap_or(host);
    let number = host
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .unwrap_or(host);
    match number.parse::<IpAddr>() {
        Ok(ip) => ServerAddressKind::of_ip(ip.to_canonical()) == ServerAddressKind::Tailscale,
        Err(_) => host.to_ascii_lowercase().ends_with(".ts.net"),
    }
}

#[cfg(test)]
mod tests {
    use axum::body::Body;

    use super::*;

    #[test]
    fn only_another_address_of_a_fixed_household_is_sent_on() {
        let home = Some("home.example");
        for (host, household, is_fixed, port, target, location) in [
            (
                "192.168.1.20",
                home,
                true,
                443,
                "/app",
                Some("https://home.example/app/"),
            ),
            (
                "localhost",
                home,
                true,
                8443,
                "/app/assets/a.js?v=1",
                Some("https://home.example:8443/app/assets/a.js?v=1"),
            ),
            (
                "127.0.0.1",
                home,
                true,
                443,
                "/app?from=panel",
                Some("https://home.example/app/?from=panel"),
            ),
            (
                "kitchen.local",
                Some("fd00::1"),
                true,
                8443,
                "/app/",
                Some("https://[fd00::1]:8443/app/"),
            ),
            ("Home.Example.", home, true, 8443, "/app/", None),
            ("[FD00::0001]", Some("fd00::1"), true, 443, "/app/", None),
            ("100.101.102.103", home, true, 443, "/app/", None),
            ("[fd7a:115c:a1e0::5]", home, true, 443, "/app/", None),
            ("Heem.Tail1.TS.net.", home, true, 443, "/app/", None),
            ("192.168.1.20", home, false, 443, "/app/", None),
            ("192.168.1.20", None, true, 443, "/app/", None),
        ] {
            assert_eq!(
                household_redirect(Some(host), household, is_fixed, port, target).as_deref(),
                location,
                "{host} {target}"
            );
        }
        assert_eq!(household_redirect(None, home, true, 443, "/app/"), None);
    }

    #[test]
    fn the_host_is_read_from_the_authority_or_the_host_header() {
        let http2 = Request::builder()
            .uri("https://home.example:8443/app/")
            .body(Body::empty())
            .unwrap();
        assert_eq!(asked_host(&http2).as_deref(), Some("home.example"));
        let http1 = Request::builder()
            .uri("/app/")
            .header(HOST, "[fd00::1]:8443")
            .body(Body::empty())
            .unwrap();
        assert_eq!(asked_host(&http1).as_deref(), Some("[fd00::1]"));
        let without = Request::builder().uri("/app/").body(Body::empty()).unwrap();
        assert_eq!(asked_host(&without), None);
    }
}
