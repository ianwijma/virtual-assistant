//! A releases list on a local address, for the update tests: the JSON a GitHub
//! releases page gives, and the archives and signatures it points to. Releases
//! are signed with a key made for the test.

use std::io::Cursor;
use std::sync::{Arc, Mutex};

use heem_server::update::releases::archive_name;
use heem_server::update::version::Version;
use minisign::{KeyAlgorithm, KeyPair, sign};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

struct FeedRelease {
    version: String,
    archive_bytes: Vec<u8>,
    signature_text: String,
}

/// The list of releases, served over plain HTTP on 127.0.0.1.
pub struct UpdateFeed {
    /// The address of the list, for `update_releases_url`.
    pub releases_url: String,
    /// The public key the releases are signed with, for `update_public_key`.
    pub public_key: String,
    base_url: String,
    keys: KeyPair,
    releases: Arc<Mutex<Vec<FeedRelease>>>,
}

impl UpdateFeed {
    pub async fn start() -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let base_url = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let releases: Arc<Mutex<Vec<FeedRelease>>> = Arc::new(Mutex::new(Vec::new()));
        let served = releases.clone();
        let served_base = base_url.clone();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(answer(stream, served.clone(), served_base.clone()));
            }
        });
        let keys = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap();
        Self {
            releases_url: format!("{base_url}/releases"),
            public_key: keys.pk.to_base64(),
            base_url,
            keys,
            releases,
        }
    }

    /// Add a release of `version` (such as `9.0.0-rc.1`) whose archive holds
    /// `archive_bytes`, signed with the feed's key.
    pub fn add_release(&self, version: &str, archive_bytes: &[u8]) {
        let name = archive_name(&Version::parse(version).unwrap());
        let trusted_comment = format!("timestamp:1\tfile:{name}");
        let signature_text = sign(
            Some(&self.keys.pk),
            &self.keys.sk,
            Cursor::new(archive_bytes),
            Some(&trusted_comment),
            None,
        )
        .unwrap()
        .into_string();
        self.releases.lock().unwrap().push(FeedRelease {
            version: version.to_owned(),
            archive_bytes: archive_bytes.to_vec(),
            signature_text,
        });
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }
}

async fn answer(
    mut stream: tokio::net::TcpStream,
    releases: Arc<Mutex<Vec<FeedRelease>>>,
    base_url: String,
) {
    let mut request = Vec::new();
    let mut buffer = [0u8; 1024];
    while !request.windows(4).any(|window| window == b"\r\n\r\n") {
        match stream.read(&mut buffer).await {
            Ok(0) | Err(_) => return,
            Ok(read) => request.extend_from_slice(&buffer[..read]),
        }
    }
    let text = String::from_utf8_lossy(&request).into_owned();
    let path = text
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or("/")
        .to_owned();
    let (status, content_type, body) = route(&path, &releases, &base_url);
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes()).await;
    let _ = stream.write_all(&body).await;
    let _ = stream.shutdown().await;
}

fn route(
    path: &str,
    releases: &Mutex<Vec<FeedRelease>>,
    base_url: &str,
) -> (&'static str, &'static str, Vec<u8>) {
    let releases = releases.lock().unwrap();
    if path == "/releases" {
        let entries: Vec<serde_json::Value> = releases
            .iter()
            .map(|release| {
                let version = Version::parse(&release.version).unwrap();
                let name = archive_name(&version);
                serde_json::json!({
                    "tag_name": format!("v{}", release.version),
                    "prerelease": release.version.contains("-rc."),
                    "assets": [
                        { "name": name, "browser_download_url": format!("{base_url}/files/{name}") },
                        { "name": format!("{name}.minisig"),
                          "browser_download_url": format!("{base_url}/files/{name}.minisig") },
                    ],
                })
            })
            .collect();
        return (
            "200 OK",
            "application/json",
            serde_json::to_vec(&entries).unwrap(),
        );
    }
    for release in releases.iter() {
        let name = archive_name(&Version::parse(&release.version).unwrap());
        if path == format!("/files/{name}") {
            return ("200 OK", "application/gzip", release.archive_bytes.clone());
        }
        if path == format!("/files/{name}.minisig") {
            return (
                "200 OK",
                "text/plain",
                release.signature_text.clone().into_bytes(),
            );
        }
    }
    ("404 Not Found", "text/plain", Vec::new())
}
