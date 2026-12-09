//! Creating issues on GitHub.

use heem_core::ports::PortError;
use reqwest::{Client, RequestBuilder};
use serde_json::{Value, json};

use super::store::SentIssue;

/// The address of the GitHub API.
const GITHUB_API: &str = "https://api.github.com";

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
    ) -> Result<SentIssue, PortError>;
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
            client: Client::new(),
            base_url: base_url.to_string(),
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
    ) -> Result<SentIssue, PortError> {
        let request = Self::headers(self.client.post(self.issues_url(repository)), token)
            .json(&json!({ "title": title, "body": body }));
        let value = Self::send(request).await?;
        let number = value["number"]
            .as_u64()
            .ok_or_else(|| PortError::other("GitHub gave no issue number"))?;
        let url = value["html_url"].as_str().unwrap_or_default().to_string();
        Ok(SentIssue { number, url })
    }
}
