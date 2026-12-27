//! A search with the household's SearXNG.

use heem_core::ports::PortError;
use heem_core::ports::live_information::{SafeSearch, SearchRecency, WebSearch, WebSearchResult};
use reqwest::header::CONTENT_TYPE;
use reqwest::{StatusCode, Url};
use serde_json::Value;

use super::outside;

/// How an error names it.
const NAME: &str = "the search server";

/// The most results the model gets.
const RESULTS_MOST: usize = 8;

/// The most characters of a title, and of the text of a page.
const TITLE_CHARS: usize = 160;
const EXCERPT_CHARS: usize = 400;

/// Search. Only what is in `search` is sent.
pub async fn search(
    http: &reqwest::Client,
    base_url: &str,
    search: &WebSearch,
) -> Result<Vec<WebSearchResult>, PortError> {
    let url = Url::parse(&format!("{base_url}/search"))
        .map_err(|_| PortError::other("the address of the search server is not valid"))?;
    // A form in the body, and not in the address: a proxy in front of the search
    // server writes addresses in its log. The words are put in the form the way a
    // query is, on an address that is never asked for.
    let mut form = url.clone();
    {
        let mut query = form.query_pairs_mut();
        query
            .append_pair("q", &search.query)
            .append_pair("format", "json")
            .append_pair(
                "safesearch",
                match search.safe_search {
                    SafeSearch::Moderate => "1",
                    SafeSearch::Strict => "2",
                },
            );
        if let Some(recency) = search.recency {
            query.append_pair(
                "time_range",
                match recency {
                    SearchRecency::Day => "day",
                    SearchRecency::Month => "month",
                    SearchRecency::Year => "year",
                },
            );
        }
        if let Some(language) = &search.language {
            query.append_pair("language", language);
        }
    }
    let request = http
        .post(url)
        .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(form.query().unwrap_or_default().to_owned());
    let answer = outside::send(request, NAME).await?;
    if answer.status == StatusCode::FORBIDDEN {
        return Err(PortError::refused(
            "the search server gives no JSON answers: add json to formats, under search, in its \
             settings.yml",
        ));
    }
    if answer.status.is_redirection() {
        return Err(PortError::refused(
            "the search server sends us to another address: enter its final address",
        ));
    }
    if !answer.status.is_success() {
        return Err(PortError::unavailable(format!(
            "the search server answered {}",
            answer.status.as_u16()
        )));
    }
    let body = answer.json(NAME)?;
    let Some(found) = body["results"].as_array() else {
        return Err(PortError::unavailable(
            "the answer of the search server cannot be read",
        ));
    };
    if found.is_empty()
        && body["unresponsive_engines"]
            .as_array()
            .is_some_and(|engines| !engines.is_empty())
    {
        return Err(PortError::unavailable(
            "nothing was found, and some search engines did not answer the search server",
        ));
    }
    Ok(found
        .iter()
        .filter_map(result_of)
        .take(RESULTS_MOST)
        .collect())
}

/// One result, or nothing when it has no address of a web page.
fn result_of(found: &Value) -> Option<WebSearchResult> {
    let url = Url::parse(found["url"].as_str()?).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = url.host_str()?;
    Some(WebSearchResult {
        title: plain(&found["title"], TITLE_CHARS),
        site: host.strip_prefix("www.").unwrap_or(host).to_owned(),
        excerpt: plain(&found["content"], EXCERPT_CHARS),
        published_on: found["publishedDate"]
            .as_str()
            .and_then(|date| date.get(..10))
            .and_then(|day| day.parse::<jiff::civil::Date>().ok())
            .map(|day| day.to_string()),
    })
}

/// A text on one line, cut to `most` characters.
fn plain(value: &Value, most: usize) -> String {
    let words = value
        .as_str()
        .unwrap_or_default()
        .split(|one: char| one.is_whitespace() || one.is_control())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    words.chars().take(most).collect()
}
