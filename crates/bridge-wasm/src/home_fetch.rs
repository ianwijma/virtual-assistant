//! What the web app's core asks home for with the browser's own `fetch`, at the
//! address of the page: the files for the saved copy, with the credential as
//! bearer, and the server's version.

use std::time::Duration;

use futures::future::{Either, select};
use futures_timer::Delay;
use heem_bridge::APP_VERSION;
use heem_core::figures::port::{FetchError, FigurePackageFetch};
use heem_core::ports::PortError;
use heem_core::ports::storage::KeptSignIn;
use heem_core::version::Version;
use heem_device_copy::{
    HomeFileRoute, HomeFiles, clipboard_content_route, figure_package_route, person_photo_route,
    wallpaper_picture_route,
};
use heem_device_store::DeviceStore;
use heem_protocol::session::WebAppVersion;
use js_sys::{Reflect, Uint8Array};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AbortController, Headers, ReadableStreamDefaultReader, Request, RequestCache,
    RequestCredentials, RequestInit, RequestRedirect, Response, WorkerGlobalScope,
};

use crate::browser::{connection_address, page_host};

/// How long one file may take in all.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(120);

/// The files home serves to one sign-in.
pub struct FetchedFiles {
    store: DeviceStore,
    sign_in: KeptSignIn,
}

impl FetchedFiles {
    /// `sign_in` is the one kept in `store` now.
    pub fn new(store: DeviceStore, sign_in: KeptSignIn) -> Self {
        Self { store, sign_in }
    }

    /// The media type and the bytes of one file. None when home has none.
    async fn get(&self, route: &HomeFileRoute) -> Result<Option<(String, Vec<u8>)>, PortError> {
        let fetched = std::pin::pin!(fetch(route, &self.sign_in.credential.0));
        // What loses is dropped, and a dropped fetch is ended.
        match select(fetched, Delay::new(REQUEST_TIMEOUT)).await {
            Either::Left((fetched, _)) => fetched,
            Either::Right(_) => Err(PortError::unavailable(format!(
                "{} took too long",
                route.path
            ))),
        }
    }
}

#[async_trait::async_trait(?Send)]
impl HomeFiles for FetchedFiles {
    async fn person_photo(&self, person_id: &str) -> Result<Option<(String, Vec<u8>)>, PortError> {
        match person_photo_route(person_id) {
            Some(route) => self.get(&route).await,
            None => Ok(None),
        }
    }

    async fn wallpaper_picture(
        &self,
        picture_id: &str,
    ) -> Result<Option<(String, Vec<u8>)>, PortError> {
        match wallpaper_picture_route(picture_id) {
            Some(route) => self.get(&route).await,
            None => Ok(None),
        }
    }

    async fn clipboard_content(
        &self,
        clipboard_item_id: &str,
    ) -> Result<Option<Vec<u8>>, PortError> {
        let route = clipboard_content_route(clipboard_item_id)?;
        let content = self.get(&route).await?;
        Ok(content.map(|(_media_type, content_bytes)| content_bytes))
    }

    fn is_same_sign_in(&self) -> bool {
        matches!(self.store.kept_now(), Ok(Some(now)) if now == self.sign_in)
    }
}

#[async_trait::async_trait(?Send)]
impl FigurePackageFetch for FetchedFiles {
    async fn fetch(&self, package_hash: &str) -> Result<Vec<u8>, FetchError> {
        // A credential goes only to the server that granted it.
        if self.sign_in.address != connection_address() {
            return Err(PortError::other("the sign-in is of another server"));
        }
        let route = figure_package_route(package_hash)
            .ok_or_else(|| PortError::other("figure package: not a hash"))?;
        let (_media_type, package_bytes) = self
            .get(&route)
            .await?
            .ok_or_else(|| PortError::not_found("home has no such figure package"))?;
        // `figure_updates` checks that the sign-in is still the kept one.
        Ok(package_bytes)
    }
}

/// Ends the request when it is dropped. After the answer it does nothing.
struct EndedOnDrop(AbortController);

impl Drop for EndedOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// An error of the browser before or while an answer comes: home is away.
fn unavailable(error: JsValue) -> PortError {
    PortError::unavailable(format!("{error:?}"))
}

/// Refuses a server that runs an older version than this app, which a saved
/// page may meet after a step back: nothing may be sent to it. A server that
/// does not say its version counts as away.
pub async fn refuse_older_server() -> Result<(), PortError> {
    let request_end = EndedOnDrop(AbortController::new().map_err(unavailable)?);
    let response = ask_home("/app/version.json", None, &request_end).await?;
    let status = response.status();
    if status != 200 {
        return Err(PortError::unavailable(format!(
            "the server answered {status} for its version"
        )));
    }
    let answer_text = JsFuture::from(response.text().map_err(unavailable)?)
        .await
        .map_err(unavailable)?
        .as_string()
        .unwrap_or_default();
    let server_version = serde_json::from_str::<WebAppVersion>(&answer_text)
        .ok()
        .and_then(|answer| Version::parse(&answer.server_version))
        .ok_or_else(|| PortError::unavailable("the server's version cannot be read"))?;
    if Version::parse(APP_VERSION).is_some_and(|app_version| server_version < app_version) {
        return Err(PortError::older(format!(
            "the server runs {server_version}, older than this app's {APP_VERSION}"
        )));
    }
    Ok(())
}

/// Ask the server of this page for `path`, without cookies. The request ends
/// with `request_end`.
async fn ask_home(
    path: &str,
    credential: Option<&str>,
    request_end: &EndedOnDrop,
) -> Result<Response, PortError> {
    let options = RequestInit::new();
    if let Some(credential) = credential {
        let headers = Headers::new().map_err(unavailable)?;
        headers
            .set("authorization", &format!("Bearer {credential}"))
            .map_err(unavailable)?;
        options.set_headers_headers(&headers);
    }
    options.set_signal(Some(&request_end.0.signal()));
    // The answer to a redirect has no status then, and the caller refuses it.
    options.set_redirect(RequestRedirect::Manual);
    // Nothing is kept by the browser: the saved copy is what keeps the files.
    options.set_cache(RequestCache::NoStore);
    options.set_credentials(RequestCredentials::Omit);
    let address = format!("https://{}{path}", page_host());
    let request = Request::new_with_str_and_init(&address, &options).map_err(unavailable)?;

    let scope: WorkerGlobalScope = js_sys::global()
        .dyn_into()
        .map_err(|_| PortError::other("the saved copy does not run in a worker"))?;
    Ok(JsFuture::from(scope.fetch_with_request(&request))
        .await
        .map_err(unavailable)?
        .unchecked_into())
}

async fn fetch(
    route: &HomeFileRoute,
    credential: &str,
) -> Result<Option<(String, Vec<u8>)>, PortError> {
    let path = &route.path;
    let request_end = EndedOnDrop(AbortController::new().map_err(unavailable)?);
    let response = ask_home(path, Some(credential), &request_end).await?;
    match response.status() {
        200 => {}
        404 => return Ok(None),
        status => {
            return Err(PortError::other(format!(
                "the server answered {status} for {path}"
            )));
        }
    }
    let header = |name: &str| response.headers().get(name).ok().flatten();
    let told_length = header("content-length").and_then(|length| length.parse::<u64>().ok());
    if told_length.is_some_and(|length| length > route.max_bytes as u64) {
        return Err(too_large(path));
    }
    let media_type = header("content-type").unwrap_or("application/octet-stream".to_owned());
    let content_bytes = read_body(&response, route).await?;
    Ok(Some((media_type, content_bytes)))
}

/// The body, chunk by chunk, refused as soon as it is over the limit.
async fn read_body(response: &Response, route: &HomeFileRoute) -> Result<Vec<u8>, PortError> {
    let mut content_bytes = Vec::new();
    let Some(body) = response.body() else {
        return Ok(content_bytes);
    };
    let reader: ReadableStreamDefaultReader = body.get_reader().unchecked_into();
    loop {
        let read = JsFuture::from(reader.read()).await.map_err(unavailable)?;
        let part = |name: &str| Reflect::get(&read, &name.into()).map_err(unavailable);
        if part("done")?.is_truthy() {
            return Ok(content_bytes);
        }
        let chunk: Uint8Array = part("value")?.unchecked_into();
        if content_bytes.len() + chunk.length() as usize > route.max_bytes {
            return Err(too_large(&route.path));
        }
        content_bytes.extend_from_slice(&chunk.to_vec());
    }
}

fn too_large(path: &str) -> PortError {
    PortError::other(format!("{path} is too large"))
}
