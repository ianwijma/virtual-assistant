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

/// Where an issue is created. A fake in tests.
#[async_trait::async_trait]
pub trait IssueTracker: Send + Sync {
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
            .header("Authorization", format!("Bearer {token}"))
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
    }
}
