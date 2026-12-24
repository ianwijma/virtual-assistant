//! The AI providers an assistant can name.

use std::collections::HashMap;
#[cfg(debug_assertions)]
use std::net::IpAddr;
use std::sync::{Arc, Mutex};

use heem_ai::openrouter::OpenRouterProvider;
use heem_core::ports::ai::AiProvider;
use heem_protocol::vendor_tools::VendorToolName;

use crate::vault::Vault;

/// The name the OpenRouter API key is stored under in the vault.
pub const OPENROUTER_VAULT_SECRET_NAME: &str = "openrouter_api_key";

/// The provider name of OpenRouter.
pub const OPENROUTER: &str = "openrouter";

/// The provider name of Ollama.
pub const OLLAMA: &str = "ollama";

/// The provider name of Claude Code, the vendor's tool.
pub const CLAUDE_CODE: &str = "claude_code";

/// The provider name of Codex, the vendor's tool.
pub const CODEX: &str = "codex";

/// The providers the admin panel lists, each with whether it needs an API key.
/// The order is the one the admin panel shows.
pub const LISTED_PROVIDERS: [(&str, bool); 4] = [
    (CLAUDE_CODE, false),
    (CODEX, false),
    (OPENROUTER, true),
    (OLLAMA, false),
];

/// The vendor tool behind a provider name. `None` for the other providers. Such
/// a provider is "set up" when the tool is installed and signed in.
pub fn vendor_tool(provider_name: &str) -> Option<VendorToolName> {
    match provider_name {
        CLAUDE_CODE => Some(VendorToolName::ClaudeCode),
        CODEX => Some(VendorToolName::Codex),
        _ => None,
    }
}

/// The words the admin reads for a vendor tool, in a refusal or a test result.
pub fn vendor_tool_title(tool: VendorToolName) -> &'static str {
    match tool {
        VendorToolName::ClaudeCode => "Claude Code",
        VendorToolName::Codex => "Codex",
    }
}

/// The models of a vendor tool. A fixed list, pinned with the tool version
/// (decision 1809). Empty for the other providers.
pub fn vendor_models(provider_name: &str) -> &'static [&'static str] {
    match provider_name {
        CLAUDE_CODE => &["sonnet", "opus", "haiku"],
        CODEX => &[
            "gpt-6.2-sol",
            "gpt-6.2-astra",
            "gpt-6.1-terra",
            "gpt-6-luna",
        ],
        _ => &[],
    }
}

/// For the drives of `scripts/`: the address of a stand-in for OpenRouter on
/// this machine. A release build does not read it, and
/// `scripts/check-release-fakes.sh --server` proves it.
#[cfg(debug_assertions)]
const TEST_OPENROUTER_URL_VARIABLE: &str = "HEEM_TEST_OPENROUTER_URL";

/// What a stand-in gets in place of a real key or token: none ever reaches it.
#[cfg(debug_assertions)]
pub(crate) const STAND_IN_SECRET: &str = "not-a-real-secret";

/// Every test setting that names an address. The server does not start when one
/// cannot be used.
#[cfg(debug_assertions)]
pub(crate) fn check_test_addresses() -> Result<(), String> {
    test_address(TEST_OPENROUTER_URL_VARIABLE)?;
    test_address(crate::media::TEST_YOUTUBE_URL_VARIABLE)?;
    test_address(crate::feedback::TEST_GITHUB_URL_VARIABLE)?;
    Ok(())
}

/// A stand-in's address, when the variable is set. A key goes there, so only a
/// loopback address is taken.
#[cfg(debug_assertions)]
pub(crate) fn test_address(variable: &str) -> Result<Option<String>, String> {
    let Some(address) = std::env::var_os(variable) else {
        return Ok(None);
    };
    let loopback = |address: &str| {
        reqwest::Url::parse(address).is_ok_and(|url| {
            url.host_str()
                .and_then(|host| host.trim_matches(['[', ']']).parse::<IpAddr>().ok())
                .is_some_and(|ip| ip.is_loopback())
        })
    };
    match address.to_str() {
        Some(address) if loopback(address) => Ok(Some(address.to_owned())),
        _ => Err(format!(
            "{variable} must be a loopback address, such as http://127.0.0.1:18434/"
        )),
    }
}

/// OpenRouter with this key. `None`: the test setting cannot be used.
fn openrouter(api_key: String) -> Option<OpenRouterProvider> {
    #[cfg(debug_assertions)]
    if let Some(address) = test_address(TEST_OPENROUTER_URL_VARIABLE).ok()? {
        // A redirect or a proxy would take the conversation off this machine.
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .build()
            .ok()?;
        let stand_in = OpenRouterProvider::with_base_url(STAND_IN_SECRET.to_owned(), address);
        return Some(stand_in.with_http_client(client));
    }
    Some(OpenRouterProvider::new(api_key))
}

/// The AI providers, by the name an assistant's record gives. A provider that was
/// put in with [`AiProviders::insert`] wins. OpenRouter is built from the vault,
/// and Ollama from its default address on this machine.
/// A clone shares the inserted providers with the original.
#[derive(Clone)]
pub struct AiProviders {
    vault: Vault,
    inserted: Arc<Mutex<HashMap<String, Arc<dyn AiProvider>>>>,
}

impl AiProviders {
    /// No providers put in yet. `vault` holds the API keys.
    pub fn new(vault: Vault) -> Self {
        Self {
            vault,
            inserted: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Use this provider for the name. It replaces an earlier one. It works while
    /// the server runs.
    pub fn insert(&self, name: impl Into<String>, provider: Arc<dyn AiProvider>) {
        self.inserted.lock().unwrap().insert(name.into(), provider);
    }

    /// Whether the vault holds the API key of a provider that needs one.
    pub fn has_key(&self, name: &str) -> bool {
        name != OPENROUTER || self.vault.get(OPENROUTER_VAULT_SECRET_NAME).is_some()
    }

    /// Whether a name is a provider this server can serve: OpenRouter, Ollama,
    /// or one put in with [`AiProviders::insert`].
    pub fn is_supported(&self, name: &str) -> bool {
        name == OPENROUTER || name == OLLAMA || self.inserted.lock().unwrap().contains_key(name)
    }

    /// The provider for a name. `None` when there is none, or when OpenRouter has
    /// no key in the vault yet.
    pub fn get(&self, name: &str) -> Option<Arc<dyn AiProvider>> {
        if let Some(provider) = self.inserted.lock().unwrap().get(name) {
            return Some(provider.clone());
        }
        if name == OPENROUTER {
            let key = self.vault.get(OPENROUTER_VAULT_SECRET_NAME)?;
            return Some(Arc::new(openrouter(key)?));
        }
        if name == OLLAMA {
            // No message stores another address yet.
            return Some(Arc::new(heem_ai::ollama::OllamaProvider::new(
                heem_ai::ollama::DEFAULT_BASE_URL.to_string(),
            )));
        }
        None
    }
}
