//! Creating issues on GitHub.

use std::time::Duration;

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
    /// Ask what a token is and may do.
    async fn check_token(&self, token: &str) -> TokenCheck;

    /// Create an issue under the account the token belongs to.
    async fn create_issue(
        &self,
        repository: &str,
        token: &str,
        title: &str,
        body: &str,
    ) -> Result<SentIssue, CreateIssueError>;
}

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
        let response = request
            .send()
            .await
            .map_err(|error| PortError::unavailable(format!("cannot reach GitHub: {error}")))?;
        let status = response.status();
        let value: Value = response.json().await.unwrap_or(Value::Null);
        if !status.is_success() {
            let message = value["message"].as_str().unwrap_or("no message");
            return Err(PortError::other(format!("GitHub said {status}: {message}")));
        }
        Ok(value)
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

#[async_trait::async_trait]
impl IssueTracker for GitHubIssues {
    async fn check_token(&self, token: &str) -> TokenCheck {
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
        assert_eq!(github.check_token("token").await, TokenCheck::NotChecked);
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
        let app = axum::Router::new().route("/user", axum::routing::get(user));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await });
        format!("http://{address}")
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
            assert_eq!(github.check_token(token).await, expected, "{token}");
        }
    }
}
