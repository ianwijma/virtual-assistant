//! The voices a cloud provider offers to the holder of a key.

use heem_core::ports::PortError;
use serde::Deserialize;

use super::cartesia::API_VERSION;
use super::status_error;

const ELEVENLABS_URL: &str = "https://api.elevenlabs.io/v2/voices";
const CARTESIA_URL: &str = "https://api.cartesia.ai/voices";

/// How many pages of 100 voices are read at most.
const MAX_PAGES: usize = 5;

/// A voice of a cloud provider.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CloudVoice {
    /// The provider's own id.
    pub id: String,
    /// The name to show.
    pub name: String,
    /// The language it was made for, for example `en`.
    pub language: String,
}

/// One page of a list: its voices, and what the next page is asked with.
type Page = (Vec<CloudVoice>, Option<String>);

/// The voices of an ElevenLabs account. `Refused` when the key is not good, or may not
/// read voices.
pub async fn elevenlabs_voices(api_key: &str) -> Result<Vec<CloudVoice>, PortError> {
    let client = reqwest::Client::new();
    all_pages(|next| {
        let mut query = vec![("page_size", "100".to_string())];
        query.extend(next.map(|token| ("next_page_token", token)));
        let request = client
            .get(address(ELEVENLABS_URL, &query))
            .header("xi-api-key", api_key);
        page("elevenlabs", request, read_elevenlabs)
    })
    .await
}

/// The English voices of Cartesia, which has many hundreds: the first ones in its own
/// order. `Refused` when the key is not good.
pub async fn cartesia_voices(api_key: &str) -> Result<Vec<CloudVoice>, PortError> {
    let client = reqwest::Client::new();
    all_pages(|next| {
        let mut query = vec![("limit", "100".to_string()), ("language", "en".to_string())];
        query.extend(next.map(|voice_id| ("starting_after", voice_id)));
        let request = client
            .get(address(CARTESIA_URL, &query))
            .header("X-API-Key", api_key)
            .header("Cartesia-Version", API_VERSION);
        page("cartesia", request, read_cartesia)
    })
    .await
}

/// The address of a page.
fn address(url: &str, query: &[(&str, String)]) -> reqwest::Url {
    reqwest::Url::parse_with_params(url, query).expect("a fixed address")
}

/// Read page after page, until the last or the limit.
async fn all_pages<F>(
    mut ask: impl FnMut(Option<String>) -> F,
) -> Result<Vec<CloudVoice>, PortError>
where
    F: Future<Output = Result<Page, PortError>>,
{
    let mut voices = Vec::new();
    let mut next = None;
    for _ in 0..MAX_PAGES {
        let (page, following) = ask(next.take()).await?;
        voices.extend(page);
        if following.is_none() {
            break;
        }
        next = following;
    }
    Ok(voices)
}

/// Ask for one page. No error holds the key.
async fn page(
    provider: &'static str,
    request: reqwest::RequestBuilder,
    read: fn(&[u8]) -> serde_json::Result<Page>,
) -> Result<Page, PortError> {
    let failed = |error: reqwest::Error| {
        PortError::unavailable(format!("{provider}: {}", error.without_url()))
    };
    let response = request.send().await.map_err(failed)?;
    if !response.status().is_success() {
        return Err(status_error(provider, response.status().as_u16()));
    }
    let body = response.bytes().await.map_err(failed)?;
    read(&body).map_err(|error| {
        PortError::unavailable(format!(
            "{provider}: the voice list cannot be read: {error}"
        ))
    })
}

#[derive(Deserialize)]
struct ElevenLabsPage {
    voices: Vec<ElevenLabsVoice>,
    next_page_token: Option<String>,
}

#[derive(Deserialize)]
struct ElevenLabsVoice {
    voice_id: String,
    name: String,
    #[serde(default)]
    labels: Option<ElevenLabsLabels>,
}

#[derive(Deserialize)]
struct ElevenLabsLabels {
    language: Option<String>,
}

fn read_elevenlabs(body: &[u8]) -> serde_json::Result<Page> {
    let page: ElevenLabsPage = serde_json::from_slice(body)?;
    let voices = page
        .voices
        .into_iter()
        .map(|voice| CloudVoice {
            id: voice.voice_id,
            name: voice.name,
            // A voice the person made has no label. The model speaks English with any.
            language: voice
                .labels
                .and_then(|labels| labels.language)
                .unwrap_or_else(|| "en".to_string()),
        })
        .collect();
    Ok((voices, page.next_page_token))
}

#[derive(Deserialize)]
struct CartesiaPage {
    data: Vec<CartesiaVoice>,
    next_page: Option<String>,
}

#[derive(Deserialize)]
struct CartesiaVoice {
    id: String,
    name: String,
    language: String,
}

fn read_cartesia(body: &[u8]) -> serde_json::Result<Page> {
    let page: CartesiaPage = serde_json::from_slice(body)?;
    let voices = page
        .data
        .into_iter()
        // Asked for English, Cartesia also gives voices made for another language.
        .filter(|voice| voice.language == "en")
        .map(|voice| CloudVoice {
            id: voice.id,
            name: voice.name,
            language: voice.language,
        })
        .collect();
    Ok((voices, page.next_page))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lists_of_both_providers_are_read() {
        let (voices, next) = read_elevenlabs(
            br#"{"voices":[
                {"voice_id":"a1","name":"Sarah","labels":{"language":"en"},"category":"premade"},
                {"voice_id":"b2","name":"My own","labels":{}}
            ],"has_more":false,"total_count":2,"next_page_token":null}"#,
        )
        .expect("readable");
        assert_eq!(voices.len(), 2);
        assert_eq!(
            (voices[0].id.as_str(), voices[0].name.as_str()),
            ("a1", "Sarah")
        );
        assert_eq!(voices[1].language, "en");
        assert_eq!(next, None);

        let (voices, next) = read_cartesia(
            br#"{"data":[
                {"id":"c3","name":"Daniel","language":"en"},
                {"id":"d4","name":"Hans","language":"de"}
            ],"has_more":true,"next_page":"d4"}"#,
        )
        .expect("readable");
        assert_eq!(voices.len(), 1);
        assert_eq!(voices[0].id, "c3");
        assert_eq!(next.as_deref(), Some("d4"));
    }
}
