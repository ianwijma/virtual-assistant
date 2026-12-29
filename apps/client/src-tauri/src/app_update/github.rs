//! Requests to GitHub: only to its own addresses, over HTTPS, on every redirect
//! too, with a cap on the size and a time limit on silence.

use std::time::Duration;

use reqwest::{Client, Response, Url, redirect};

use super::releases::GithubRelease;

const RELEASES_URL: &str =
    "https://api.github.com/repos/ianwijma/virtual-assistant/releases?per_page=100";

/// The release query, the download address and the two the files are served
/// from.
const ALLOWED_HOSTS: [&str; 4] = [
    "api.github.com",
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];
const MOST_REDIRECTS: usize = 5;
const CONNECT_LIMIT: Duration = Duration::from_secs(20);
/// How long a download may stay silent.
const IDLE_LIMIT: Duration = Duration::from_secs(60);
/// A hundred releases with their notes.
const MOST_RELEASE_LIST_BYTES: usize = 16 * 1024 * 1024;

pub fn is_allowed(url: &Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url
            .host_str()
            .is_some_and(|host| ALLOWED_HOSTS.contains(&host))
}

pub fn client() -> Result<Client, String> {
    let checked = redirect::Policy::custom(|attempt| {
        if attempt.previous().len() > MOST_REDIRECTS {
            attempt.error("too many redirects")
        } else if is_allowed(attempt.url()) {
            attempt.follow()
        } else {
            attempt.error("a redirect to an address that is not GitHub's")
        }
    });
    Client::builder()
        .user_agent("heem-desktop")
        .https_only(true)
        .redirect(checked)
        .connect_timeout(CONNECT_LIMIT)
        .read_timeout(IDLE_LIMIT)
        .build()
        .map_err(|error| error.to_string())
}

/// The successful answer of an allowed address.
pub async fn get(client: &Client, url: &str) -> Result<Response, String> {
    let url = Url::parse(url).map_err(|error| error.to_string())?;
    if !is_allowed(&url) {
        return Err(format!("{url} is not an address of GitHub"));
    }
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|error| error.to_string())?;
    if !response.status().is_success() {
        return Err(format!("GitHub answered {}", response.status()));
    }
    Ok(response)
}

/// A small answer, read whole and refused when larger than `most_bytes`.
pub async fn get_bytes(client: &Client, url: &str, most_bytes: usize) -> Result<Vec<u8>, String> {
    let mut response = get(client, url).await?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|error| error.to_string())? {
        if bytes.len() + chunk.len() > most_bytes {
            return Err("the answer is too large".to_owned());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

pub async fn list_releases(client: &Client) -> Result<Vec<GithubRelease>, String> {
    let bytes = get_bytes(client, RELEASES_URL, MOST_RELEASE_LIST_BYTES).await?;
    serde_json::from_slice(&bytes).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_addresses_of_github_are_asked() {
        let allowed = |text: &str| is_allowed(&Url::parse(text).unwrap());
        assert!(allowed(RELEASES_URL));
        assert!(allowed(
            "https://github.com/ianwijma/virtual-assistant/releases/download/v1/a.deb"
        ));
        assert!(allowed(
            "https://release-assets.githubusercontent.com/a?sig=1"
        ));
        for refused in [
            "http://github.com/a",
            "https://github.com:8443/a",
            "https://user@github.com/a",
            "https://github.com.example.org/a",
            "https://raw.githubusercontent.com/a",
            "https://example.org/a",
            "file:///etc/passwd",
        ] {
            assert!(!allowed(refused), "{refused}");
        }
    }
}
