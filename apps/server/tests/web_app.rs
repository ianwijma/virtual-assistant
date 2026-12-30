//! The web app at `/app`: what is served, how long a browser may keep it and
//! which address it is opened at.

mod common;

use common::client::TestClient;
use common::{Response, SmtpSink, https_request, start_server};
use heem_protocol::session::WebAppVersion;
use heem_protocol::setup::{SetupAiProvider, SetupHousehold, SetupNeeded, SetupSaved};
use heem_server::update::running_version;
use heem_server::{RunningServer, ServerConfig, start};

const KEPT: &str = "cache-control: public, max-age=31536000, immutable";
const NOT_KEPT: &str = "cache-control: no-store";

async fn get(server: &RunningServer, path: &str, headers: &[(&str, &str)]) -> Response {
    https_request(
        server,
        &server.ca_certificate_pem,
        "GET",
        path,
        headers,
        &[],
    )
    .await
}

#[tokio::test]
async fn without_a_build_there_is_no_web_app() {
    let folder = tempfile::tempdir().unwrap();
    let server = start_server(folder.path()).await;
    assert_eq!(get(&server, "/app", &[]).await.status, 404);
    assert_eq!(get(&server, "/app/", &[]).await.status, 404);
    assert_eq!(get(&server, "/app/version.json", &[]).await.status, 404);
    server.shutdown().await;
}

#[tokio::test]
async fn the_web_app_is_served_and_then_opens_at_the_households_address() {
    let folder = tempfile::tempdir().unwrap();
    let build = tempfile::tempdir().unwrap();
    std::fs::create_dir(build.path().join("assets")).unwrap();
    for (name, text) in [
        ("index.html", "the page"),
        ("heem-bridge-worker.js", "the worker"),
        ("assets/main-1a2b.js", "the script"),
        // The server's own answer wins over a file of the build.
        ("version.json", "a file of the build"),
    ] {
        std::fs::write(build.path().join(name), text).unwrap();
    }
    let mut config = ServerConfig::new(folder.path());
    config.https_port = 0;
    config.http_port = 0;
    config.announce_on_mdns = false;
    config.web_app_dir = Some(build.path().to_path_buf());
    let server = start(config).await.expect("the server starts");

    let moved = get(&server, "/app?a=1", &[]).await;
    assert_eq!(moved.status, 307);
    assert!(moved.headers.contains("location: /app/?a=1"));
    assert!(moved.headers.contains(NOT_KEPT));
    for (path, body, kept) in [
        ("/app/", "the page", NOT_KEPT),
        ("/app/timeline", "the page", NOT_KEPT),
        ("/app/lists/01JGABCDEF?a=1", "the page", NOT_KEPT),
        ("/app/heem-bridge-worker.js", "the worker", NOT_KEPT),
        ("/app/assets/main-1a2b.js", "the script", KEPT),
    ] {
        let served = get(&server, path, &[]).await;
        assert_eq!((served.status, served.body.as_str()), (200, body), "{path}");
        assert!(served.headers.contains(kept), "{path}: {}", served.headers);
    }
    // A browser that kept a newer page, from before a step back.
    let since = [("If-Modified-Since", "Fri, 01 Jan 2100 00:00:00 GMT")];
    let again = get(&server, "/app/", &since).await;
    assert_eq!((again.status, again.body.as_str()), (200, "the page"));
    for path in [
        "/app/gone.js",
        "/app/lists/gone.js",
        "/app/assets",
        "/app/assets/",
        "/app/assets/gone.js",
    ] {
        let missing = get(&server, path, &[]).await;
        assert_eq!(missing.status, 404, "{path}");
        assert!(missing.headers.contains(NOT_KEPT), "{path}");
    }

    let sink = SmtpSink::start().await;
    let mut client = TestClient::connect(&server).await;
    client.hello(None).await;
    client.set_mail_account(&sink).await;
    let _: SetupSaved = client
        .ask(&SetupHousehold {
            household_name: "Casa Test".to_string(),
            interface_language: "en".to_string(),
            time_zone: None,
            household_address: "house.invalid".to_string(),
            household_address_confirmed: true,
        })
        .await;
    // Chosen but not fixed yet: served where it was opened.
    assert_eq!(get(&server, "/app/", &[]).await.status, 200);
    client.sign_in_personal(&sink, "admin@example.org").await;
    client.expect::<SetupNeeded>().await;
    let _: SetupSaved = client
        .ask(&SetupAiProvider {
            assistant_name: "Heem".to_string(),
            language: "en".to_string(),
            provider_name: "openrouter".to_string(),
            model_name: String::new(),
            api_key: "sk-test-key".to_string(),
            household_address: "house.invalid".to_string(),
        })
        .await;

    let moved = get(&server, "/app", &[]).await;
    assert_eq!(moved.status, 307);
    let port = server.https_addr.port();
    let location = format!("location: https://house.invalid:{port}/app/");
    assert!(moved.headers.contains(&location), "{}", moved.headers);
    assert!(moved.headers.contains(NOT_KEPT));
    let moved = get(&server, "/app/lists/01JGABCDEF", &[]).await;
    assert!(
        moved
            .headers
            .contains(&format!("{location}lists/01JGABCDEF")),
        "{}",
        moved.headers
    );
    for host in [
        "house.invalid:1",
        "100.101.102.103",
        "heem.tail1.ts.net:8443",
    ] {
        let served = get(&server, "/app/", &[("Host", host)]).await;
        assert_eq!(served.status, 200, "{host}");
    }
    // Answered without a sign-in, at any address: never sent on.
    let version = get(&server, "/app/version.json", &[]).await;
    assert_eq!(version.status, 200);
    let answer: WebAppVersion = serde_json::from_str(&version.body).unwrap();
    assert_eq!(answer.server_version, running_version());
    assert!(version.headers.contains(NOT_KEPT), "{}", version.headers);
    server.shutdown().await;
}
