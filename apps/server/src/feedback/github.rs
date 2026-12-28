//! Creating issues on GitHub.

use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use heem_core::ports::PortError;
use reqwest::{Client, RequestBuilder, StatusCode, redirect};
use serde_json::{Value, json};

use super::store::SentIssue;

/// The address of the GitHub API.
const GITHUB_API: &str = "https://api.github.com";

/// How long a connection may take, and a whole request.
const CONNECT_WAIT: Duration = Duration::from_secs(10);
const ANSWER_WAIT: Duration = Duration::from_secs(30);

/// Why there is no issue to show.
#[derive(Debug)]
pub enum CreateIssueError {
    /// It is certain that no issue was made: a clear refusal, or no connection.
    NotCreated(PortError),
    /// The issue may have been made.
    Unknown(PortError),
}

/// The rights of a classic token that let it create issues in a public repository.
const RIGHTS_FOR_ISSUES: [&str; 2] = ["public_repo", "repo"];

/// How long GitHub may take to say what a token is. A person waits for it.
const TOKEN_ANSWER_WAIT: Duration = Duration::from_secs(8);

/// What GitHub says of a token. The token itself is never in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TokenCheck {
    /// It may create issues in public repositories, as this account.
    Works { login: String },
    /// It belongs to this account. GitHub does not tell what a token for chosen
    /// repositories may do.
    RightsUnknown { login: String },
    /// It belongs to this account, and may not create issues.
    LacksRight { login: String },
    /// GitHub does not take it.
    NotAccepted,
    /// GitHub could not be asked.
    NotChecked,
}

/// Where an issue is created. A fake in tests.
#[async_trait::async_trait]
pub trait IssueTracker: Send + Sync {
    /// Ask what a token is and may do in this repository.
    async fn check_token(&self, repository: &str, token: &str) -> TokenCheck;

    /// Create an issue under the account the token belongs to.
    async fn create_issue(
        &self,
        repository: &str,
        token: &str,
        title: &str,
        body: &str,
    ) -> Result<SentIssue, CreateIssueError>;

    /// Whether only the owner of the repository and the people they invited can
    /// open it. False also when GitHub does not say so.
    async fn is_private(&self, repository: &str, token: &str) -> Result<bool, PortError>;

    /// The text of an issue as it is now.
    async fn issue_text(
        &self,
        repository: &str,
        token: &str,
        issue_number: u64,
    ) -> Result<String, PortError>;

    /// Put the JPEG files of an issue into its repository, and give the address
    /// of each, in order. All of them are there, or none.
    async fn store_pictures(
        &self,
        repository: &str,
        token: &str,
        issue_number: u64,
        jpegs: &[Vec<u8>],
    ) -> Result<Vec<String>, PortError>;

    /// Replace the text of an issue.
    async fn edit_issue(
        &self,
        repository: &str,
        token: &str,
        issue_number: u64,
        body: &str,
    ) -> Result<(), PortError>;
}

/// The branch of the feedback repository that holds the pictures.
const PICTURE_BRANCH: &str = "attachments";

/// The first file of a feedback repository that has none.
const FIRST_README: &str = "# Feedback on Heem

Bug reports and suggestions that people sent from Heem. Each one is an issue.

The branch `attachments` holds the pictures of the issues.
";

/// How often the branch is moved again after somebody else moved it first.
const BRANCH_TRIES: usize = 3;

/// An issue as GitHub has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitHubIssue {
    /// The title.
    pub title: String,
    /// The text.
    pub body: String,
    /// `open` or `closed`.
    pub state: String,
}

/// The real GitHub.
pub struct GitHubIssues {
    client: Client,
    base_url: String,
    /// Sent instead of the admin's token: a stand-in never gets the real one.
    #[cfg(debug_assertions)]
    token_in_place: Option<&'static str>,
}

impl Default for GitHubIssues {
    fn default() -> Self {
        Self::new(GITHUB_API)
    }
}

impl GitHubIssues {
    /// A client for the API at `base_url`, without a trailing slash.
    pub fn new(base_url: &str) -> Self {
        Self {
            // A redirect is not followed: it would turn the post into a read.
            client: Client::builder()
                .connect_timeout(CONNECT_WAIT)
                .timeout(ANSWER_WAIT)
                .redirect(redirect::Policy::none())
                .build()
                .unwrap_or_default(),
            base_url: base_url.to_string(),
            #[cfg(debug_assertions)]
            token_in_place: None,
        }
    }

    /// For the drives of `scripts/`: a stand-in on this machine, reached
    /// without a proxy, which gets `token` in place of the admin's.
    ///
    /// Panics when the client cannot be built: falling back to the real GitHub
    /// would be worse.
    #[cfg(debug_assertions)]
    pub(crate) fn stand_in(base_url: &str, token: &'static str) -> Self {
        Self {
            client: Client::builder()
                .connect_timeout(CONNECT_WAIT)
                .timeout(ANSWER_WAIT)
                .redirect(redirect::Policy::none())
                .no_proxy()
                .build()
                .expect("the HTTP client of the GitHub stand-in cannot be built"),
            base_url: base_url.to_string(),
            token_in_place: Some(token),
        }
    }

    fn issues_url(&self, repository: &str) -> String {
        format!("{}/repos/{repository}/issues", self.base_url)
    }

    fn headers(request: RequestBuilder, token: &str) -> RequestBuilder {
        request
            // Marks the header as sensitive, so no log of the client shows it.
            .bearer_auth(token)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("User-Agent", "heem-server")
    }

    async fn send(request: RequestBuilder) -> Result<Value, PortError> {
        let (status, value) = Self::answer(request).await?;
        if !status.is_success() {
            return Err(refusal(status, &value));
        }
        Ok(value)
    }

    async fn answer(request: RequestBuilder) -> Result<(StatusCode, Value), PortError> {
        let response = request
            .send()
            .await
            .map_err(|error| PortError::unavailable(format!("cannot reach GitHub: {error}")))?;
        let status = response.status();
        Ok((status, response.json().await.unwrap_or(Value::Null)))
    }

    /// One issue.
    pub async fn get_issue(
        &self,
        repository: &str,
        token: &str,
        number: u64,
    ) -> Result<GitHubIssue, PortError> {
        #[cfg(debug_assertions)]
        let token = self.token_in_place.unwrap_or(token);
        let url = format!("{}/{number}", self.issues_url(repository));
        let value = Self::send(Self::headers(self.client.get(url), token)).await?;
        Ok(GitHubIssue {
            title: value["title"].as_str().unwrap_or_default().to_string(),
            body: value["body"].as_str().unwrap_or_default().to_string(),
            state: value["state"].as_str().unwrap_or_default().to_string(),
        })
    }

    /// Give an empty repository its first commit, on its default branch: a README.
    /// GitHub takes files for a branch only after that.
    async fn make_first_commit(&self, repository: &str, token: &str) -> Result<(), PortError> {
        let url = format!("{}/repos/{repository}/contents/README.md", self.base_url);
        let request = Self::headers(self.client.put(url), token).json(&json!({
            "message": "Say what this repository is for",
            "content": STANDARD.encode(FIRST_README),
        }));
        let (status, value) = Self::answer(request).await?;
        // Somebody else may just have been first.
        let is_there = matches!(
            status,
            StatusCode::CONFLICT | StatusCode::UNPROCESSABLE_ENTITY
        );
        if status.is_success() || is_there {
            return Ok(());
        }
        Err(file_refusal(repository, status, &value))
    }

    /// Close an issue.
    pub async fn close_issue(
        &self,
        repository: &str,
        token: &str,
        number: u64,
    ) -> Result<(), PortError> {
        #[cfg(debug_assertions)]
        let token = self.token_in_place.unwrap_or(token);
        let url = format!("{}/{number}", self.issues_url(repository));
        let request =
            Self::headers(self.client.patch(url), token).json(&json!({ "state": "closed" }));
        Self::send(request).await.map(|_| ())
    }
}

/// Why GitHub did not take a file.
fn file_refusal(repository: &str, status: StatusCode, value: &Value) -> PortError {
    // How GitHub refuses a token without this right. The issue was made with the
    // same token, so the repository is there.
    if matches!(status, StatusCode::FORBIDDEN | StatusCode::NOT_FOUND) {
        return PortError::refused(format!(
            "your token has no right to write files (Contents) in {repository}"
        ));
    }
    refusal(status, value)
}

fn refusal(status: StatusCode, value: &Value) -> PortError {
    let message = value["message"].as_str().unwrap_or("no message");
    PortError::other(format!("GitHub said {status}: {message}"))
}

/// The `sha` of an object GitHub answered with.
fn sha_of(value: &Value) -> Result<String, PortError> {
    value["sha"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| PortError::other("GitHub gave no name for what it stored"))
}

#[async_trait::async_trait]
impl IssueTracker for GitHubIssues {
    async fn check_token(&self, repository: &str, token: &str) -> TokenCheck {
        #[cfg(debug_assertions)]
        let token = self.token_in_place.unwrap_or(token);
        let request = Self::headers(self.client.get(format!("{}/user", self.base_url)), token)
            .timeout(TOKEN_ANSWER_WAIT);
        let Ok(response) = request.send().await else {
            return TokenCheck::NotChecked;
        };
        if response.status() == StatusCode::UNAUTHORIZED {
            return TokenCheck::NotAccepted;
        }
        if !response.status().is_success() {
            return TokenCheck::NotChecked;
        }
        // Only a classic token has this header; it names every right it has.
        let rights = response
            .headers()
            .get("X-OAuth-Scopes")
            .map(|rights| rights.to_str().unwrap_or_default().to_string());
        let value: Value = response.json().await.unwrap_or(Value::Null);
        let Some(login) = value["login"].as_str().map(str::to_string) else {
            return TokenCheck::NotChecked;
        };
        // GitHub says of a private repository that a token may not open that it
        // does not exist.
        let url = format!("{}/repos/{repository}", self.base_url);
        let opening = Self::headers(self.client.get(url), token).timeout(TOKEN_ANSWER_WAIT);
        match Self::answer(opening).await {
            Ok((StatusCode::NOT_FOUND, _)) => return TokenCheck::LacksRight { login },
            Ok((status, _)) if status.is_success() => {}
            _ => return TokenCheck::NotChecked,
        }
        match rights {
            None => TokenCheck::RightsUnknown { login },
            Some(rights)
                if rights
                    .split(',')
                    .any(|right| RIGHTS_FOR_ISSUES.contains(&right.trim())) =>
            {
                TokenCheck::Works { login }
            }
            Some(_) => TokenCheck::LacksRight { login },
        }
    }

    async fn create_issue(
        &self,
        repository: &str,
        token: &str,
        title: &str,
        body: &str,
    ) -> Result<SentIssue, CreateIssueError> {
        #[cfg(debug_assertions)]
        let token = self.token_in_place.unwrap_or(token);
        let request = Self::headers(self.client.post(self.issues_url(repository)), token)
            .json(&json!({ "title": title, "body": body }));
        let response = request.send().await.map_err(|error| {
            let certain = error.is_connect() || error.is_builder();
            let error = PortError::unavailable(format!("cannot reach GitHub: {error}"));
            if certain {
                CreateIssueError::NotCreated(error)
            } else {
                CreateIssueError::Unknown(error)
            }
        })?;
        let status = response.status();
        let value: Value = response.json().await.unwrap_or(Value::Null);
        if !status.is_success() {
            let message = value["message"].as_str().unwrap_or("no message");
            let error = PortError::other(format!("GitHub said {status}: {message}"));
            let refused = status.is_redirection()
                || (status.is_client_error() && status != StatusCode::REQUEST_TIMEOUT);
            return Err(if refused {
                CreateIssueError::NotCreated(error)
            } else {
                CreateIssueError::Unknown(error)
            });
        }
        let number = value["number"].as_u64().ok_or_else(|| {
            CreateIssueError::Unknown(PortError::other("GitHub gave no issue number"))
        })?;
        let url = value["html_url"].as_str().unwrap_or_default().to_string();
        Ok(SentIssue { number, url })
    }

    async fn is_private(&self, repository: &str, token: &str) -> Result<bool, PortError> {
        #[cfg(debug_assertions)]
        let token = self.token_in_place.unwrap_or(token);
        let url = format!("{}/repos/{repository}", self.base_url);
        let value = Self::send(Self::headers(self.client.get(url), token)).await?;
        // An internal repository says that it is private too, and is open to a
        // whole company.
        let is_internal = value["visibility"].as_str() == Some("internal");
        Ok(value["private"].as_bool() == Some(true) && !is_internal)
    }

    async fn issue_text(
        &self,
        repository: &str,
        token: &str,
        issue_number: u64,
    ) -> Result<String, PortError> {
        let issue = self.get_issue(repository, token, issue_number).await?;
        Ok(issue.body)
    }

    // GitHub has no way to add a file to an issue. The files become one commit
    // on a branch of their own: each file, a tree over the newest commit of the
    // branch, a commit, and then the branch moves to it, never by force.
    async fn store_pictures(
        &self,
        repository: &str,
        token: &str,
        issue_number: u64,
        jpegs: &[Vec<u8>],
    ) -> Result<Vec<String>, PortError> {
        #[cfg(debug_assertions)]
        let token = self.token_in_place.unwrap_or(token);
        let git = format!("{}/repos/{repository}/git", self.base_url);
        let get = |path: String| Self::headers(self.client.get(format!("{git}/{path}")), token);
        let post = |path: &str, body: Value| {
            Self::headers(self.client.post(format!("{git}/{path}")), token).json(&body)
        };
        // A repository without any commit takes no files this way, and says so.
        let (status, _) = Self::answer(get(format!("ref/heads/{PICTURE_BRANCH}"))).await?;
        if status == StatusCode::CONFLICT {
            self.make_first_commit(repository, token).await?;
        }
        let mut files = Vec::new();
        let mut addresses = Vec::new();
        for (position, jpeg) in jpegs.iter().enumerate() {
            let path = format!("attachments/{issue_number}/picture-{}.jpg", position + 1);
            let body = json!({ "content": STANDARD.encode(jpeg), "encoding": "base64" });
            let (status, blob) = Self::answer(post("blobs", body)).await?;
            if !status.is_success() {
                return Err(file_refusal(repository, status, &blob));
            }
            let sha = sha_of(&blob)?;
            addresses.push(format!(
                "https://github.com/{repository}/blob/{PICTURE_BRANCH}/{path}?raw=true"
            ));
            files.push(json!({ "path": path, "mode": "100644", "type": "blob", "sha": sha }));
        }
        let mut last_refusal = PortError::other("the branch was not moved");
        for _ in 0..BRANCH_TRIES {
            let (status, branch) = Self::answer(get(format!("ref/heads/{PICTURE_BRANCH}"))).await?;
            let newest = match status {
                // The first picture of the repository makes the branch.
                StatusCode::NOT_FOUND => None,
                status if status.is_success() => Some(sha_of(&branch["object"])?),
                status => return Err(refusal(status, &branch)),
            };
            let mut tree = json!({ "tree": files });
            if let Some(newest) = &newest {
                let commit = Self::send(get(format!("commits/{newest}"))).await?;
                tree["base_tree"] = json!(sha_of(&commit["tree"])?);
            }
            let tree = sha_of(&Self::send(post("trees", tree)).await?)?;
            let commit = json!({
                "message": format!("Pictures of feedback issue {issue_number}"),
                "tree": tree,
                "parents": newest.iter().collect::<Vec<_>>(),
            });
            let commit = sha_of(&Self::send(post("commits", commit)).await?)?;
            let moving = if newest.is_some() {
                let url = format!("{git}/refs/heads/{PICTURE_BRANCH}");
                Self::headers(self.client.patch(url), token)
                    .json(&json!({ "sha": commit, "force": false }))
            } else {
                let name = format!("refs/heads/{PICTURE_BRANCH}");
                post("refs", json!({ "ref": name, "sha": commit }))
            };
            let (status, moved) = Self::answer(moving).await?;
            if status.is_success() {
                return Ok(addresses);
            }
            last_refusal = refusal(status, &moved);
            // Somebody else moved the branch meanwhile: once more, over theirs.
            if !matches!(
                status,
                StatusCode::UNPROCESSABLE_ENTITY | StatusCode::CONFLICT
            ) {
                break;
            }
        }
        Err(last_refusal)
    }

    async fn edit_issue(
        &self,
        repository: &str,
        token: &str,
        issue_number: u64,
        body: &str,
    ) -> Result<(), PortError> {
        #[cfg(debug_assertions)]
        let token = self.token_in_place.unwrap_or(token);
        let url = format!("{}/{issue_number}", self.issues_url(repository));
        let request = Self::headers(self.client.patch(url), token).json(&json!({ "body": body }));
        Self::send(request).await.map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn no_connection_means_no_issue() {
        // Nothing listens on port 1.
        let github = GitHubIssues::new("http://127.0.0.1:1");
        let result = github.create_issue("a/b", "token", "title", "body").await;
        assert!(matches!(result, Err(CreateIssueError::NotCreated(_))));
        let check = github.check_token("a/b", "token").await;
        assert_eq!(check, TokenCheck::NotChecked);
    }

    /// A stand-in for GitHub that knows a few tokens.
    async fn fake_github() -> String {
        use axum::http::HeaderMap;
        use axum::response::IntoResponse;

        let user = |headers: HeaderMap| async move {
            let rights = match headers["authorization"].to_str().unwrap() {
                "Bearer classic" => Some("gist, public_repo"),
                "Bearer no-rights" => Some(""),
                "Bearer chosen-repositories" => None,
                "Bearer too-many-calls" => return StatusCode::FORBIDDEN.into_response(),
                _ => return StatusCode::UNAUTHORIZED.into_response(),
            };
            let mut answer = json!({ "login": "sam" }).to_string().into_response();
            if let Some(rights) = rights {
                answer
                    .headers_mut()
                    .insert("x-oauth-scopes", rights.parse().unwrap());
            }
            answer
        };
        let app = axum::Router::new()
            .route("/user", axum::routing::get(user))
            .route("/repos/a/b", axum::routing::get(|| async { "{}" }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await });
        format!("http://{address}")
    }

    #[derive(Clone, Copy, PartialEq)]
    enum FakeRepository {
        /// Without any commit.
        Empty,
        /// Without the branch for the pictures.
        NoPictures,
        /// Its branch for the pictures is moved once by somebody else.
        WithPictures,
    }

    /// A stand-in for GitHub's files, that keeps every request in order.
    async fn fake_files(
        repository: FakeRepository,
    ) -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
        use axum::extract::Request;
        use axum::response::IntoResponse;

        let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let kept = asked.clone();
        let answer = move |request: Request| async move {
            let line = format!("{} {}", request.method(), request.uri().path());
            let line = line.replace("/repos/a/b/git/", "");
            let again = kept.lock().unwrap().contains(&line);
            kept.lock().unwrap().push(line.clone());
            let first_commit = "PUT /repos/a/b/contents/README.md";
            let has_commit = kept.lock().unwrap().iter().any(|one| one == first_commit);
            let (status, value) = match line.as_str() {
                _ if repository == FakeRepository::Empty && !has_commit => {
                    (409, json!({ "message": "Git Repository is empty." }))
                }
                "GET ref/heads/attachments" if repository != FakeRepository::WithPictures => {
                    (404, json!({}))
                }
                "GET ref/heads/attachments" => (200, json!({ "object": { "sha": "head" } })),
                "GET commits/head" => (200, json!({ "tree": { "sha": "old" } })),
                "PATCH refs/heads/attachments" if !again => (422, json!({ "message": "moved" })),
                _ => (201, json!({ "sha": "new" })),
            };
            (StatusCode::from_u16(status).unwrap(), value.to_string()).into_response()
        };
        let app = axum::Router::new().fallback(answer);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await });
        (format!("http://{address}"), asked)
    }

    #[tokio::test]
    async fn pictures_become_one_commit_on_their_branch() {
        let jpegs = [vec![1], vec![2]];
        let (address, asked) = fake_files(FakeRepository::WithPictures).await;
        let github = GitHubIssues::new(&address);
        let stored = github.store_pictures("a/b", "token", 7, &jpegs).await;
        assert_eq!(
            stored.unwrap(),
            [1, 2].map(|number| format!(
                "https://github.com/a/b/blob/attachments/attachments/7/picture-{number}.jpg?raw=true"
            ))
        );
        // The files go once, and the branch is tried again over the new commit.
        let one_try = [
            "GET ref/heads/attachments",
            "GET commits/head",
            "POST trees",
            "POST commits",
            "PATCH refs/heads/attachments",
        ];
        let look = "GET ref/heads/attachments";
        let files = [look, "POST blobs", "POST blobs"];
        let expected = [&files[..], &one_try, &one_try].concat();
        assert_eq!(*asked.lock().unwrap(), expected);

        // The first picture ever makes the branch, and in a repository without any
        // commit a README goes first.
        let new_branch = [
            "POST blobs",
            look,
            "POST trees",
            "POST commits",
            "POST refs",
        ];
        for (repository, before) in [
            (FakeRepository::NoPictures, &[look][..]),
            (
                FakeRepository::Empty,
                &[look, "PUT /repos/a/b/contents/README.md"],
            ),
        ] {
            let (address, asked) = fake_files(repository).await;
            let github = GitHubIssues::new(&address);
            let stored = github.store_pictures("a/b", "token", 7, &jpegs[..1]).await;
            assert!(stored.is_ok());
            assert_eq!(*asked.lock().unwrap(), [before, &new_branch].concat());
        }
    }

    #[tokio::test]
    async fn a_repository_is_private_only_when_github_says_so() {
        let of = |body: &'static str| axum::routing::get(move || async move { body });
        let app = axum::Router::new()
            .route("/repos/a/private", of(r#"{ "private": true }"#))
            .route("/repos/a/public", of(r#"{ "private": false }"#))
            .route("/repos/a/silent", of("{}"))
            .route(
                "/repos/a/company",
                of(r#"{ "private": true, "visibility": "internal" }"#),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await });
        let github = GitHubIssues::new(&format!("http://{address}"));
        for (repository, expected) in [
            ("a/private", true),
            ("a/public", false),
            ("a/silent", false),
            ("a/company", false),
        ] {
            let is_private = github.is_private(repository, "token").await.unwrap();
            assert_eq!(is_private, expected, "{repository}");
        }
        assert!(github.is_private("a/gone", "token").await.is_err());
    }

    #[tokio::test]
    async fn a_token_is_told_apart_by_what_github_says() {
        let github = GitHubIssues::new(&fake_github().await);
        let login = || "sam".to_string();
        for (token, expected) in [
            ("classic", TokenCheck::Works { login: login() }),
            ("no-rights", TokenCheck::LacksRight { login: login() }),
            (
                "chosen-repositories",
                TokenCheck::RightsUnknown { login: login() },
            ),
            ("too-many-calls", TokenCheck::NotChecked),
            ("expired", TokenCheck::NotAccepted),
        ] {
            let check = github.check_token("a/b", token).await;
            assert_eq!(check, expected, "{token}");
        }
        // A repository the token cannot open.
        let check = github.check_token("a/private", "classic").await;
        assert_eq!(check, TokenCheck::LacksRight { login: login() });
    }
}
