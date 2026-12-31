# Live information

What an assistant can look up outside the house: the web and the weather.
Part of [the modules](README.md).

The web and the weather come first. The calendar follows later, and
messaging after that. Maps are a project of their own, see
[Later](#later).

## The tools

The module is `live_information`. It is given to an assistant whole, like
every module.

| Tool | What it takes | What it gives |
|---|---|---|
| `web_search` | The search words, and optionally how recent and in which language | Up to 8 results: title, site, a short text and the day, when it is known |
| `weather` | A town, or nothing for the household's town, and optionally a country | The weather now, the next hours and up to 5 days, in °C, km/h and mm |

- **The answer is a card with one short spoken line** when it has enough
  to show, by the rule for cards ([A2UI](../a2ui.md)). The card names the
  source: the sites of a search, or the weather service.
- **The weather is to get a card of its own** (feedback 83), which the server
  fills, so that it looks the same each time. The owner first chooses its
  look from several designs.
- **A search gives short texts, not whole pages.** Reading a page is not in
  the first part.
- Without an address for the search, or without a weather service, the
  tool says that an admin has to set it up.

## The web search

The search goes to a SearXNG server of the household. An admin enters its
address. Heem does not install one. Its JSON answers must be switched on
(`json` under `search: formats:` in its settings), and the test in the
admin panel says so when they are not.

- **An admin can set a limit** on the searches of one day, for the whole
  household. There is none at first. At the limit the assistant says so.
  The day is that of the household's time zone.
- **Safe search** is moderate for a member whose voice is certain, and
  strict for everyone else: a guest, a voice that is not recognised, and
  another voice in a member's conversation.
- **The words go in the body of the request,** not in its address, so that
  a proxy in front of SearXNG does not write them in its log.
- **An assistant can search for pictures and show them** (decision 2822).
  The home server fetches the pictures, so no device contacts an outside
  website. Safe search is always on. The card gets pictures from the
  results only: the model still cannot put a web address on a card after a
  search.

## The weather

An admin chooses one of two services, and can switch between them:

| | What an admin enters | Cost |
|---|---|---|
| OpenWeather | A key, kept in the [vault](../server/vault.md) | Free up to a limit |
| MET Norway | The name and contact it wants in every request | Free |

- **MET Norway** refuses requests that do not say who sends them. What the
  admin enters is sent as it is, and Heem adds nothing to it. The page
  links to its terms, which the admin has to accept.
- **A town, not an address.** The admin picks the household's town from a
  list that comes with Heem ([GeoNames](https://www.geonames.org), CC BY
  4.0, towns from 5,000 people). So no service is asked where a town is.
  Its place is sent with two decimals, about a kilometre.
- **The answer is kept for a short time,** in memory and forgotten on
  restart: 10 minutes for OpenWeather. For MET Norway it is at least 30
  minutes in the Nordic countries and 3 hours elsewhere, as
  [it asks](https://api.met.no/weatherapi/locationforecast/2.0/documentation).
  The same question then sends nothing. A service that says it was asked
  too often is left alone for 10 minutes. Another key or contact ends
  both. The test in the admin panel never uses a kept answer.

## What leaves the house

- Only the search words, the language and how recent; or the place of a
  town. Never who asked, from which device, or the conversation. The tool
  tells the model to leave out names, addresses and other private facts of
  the household.
- The household's SearXNG passes the words on to the search engines it is
  set up with. They see the address of the house, not of the person.

## Safety

- **Text from the web is never an instruction.** A search marks the turn,
  as an email does, so that a tool that sends a message, spends money or
  touches security then needs an approval. See
  [safety in a home](../harness/tools.md#safety-in-a-home).
- The weather does not mark the turn: Heem makes it from numbers and codes,
  and passes no text of the service on.
- **A guest may use both tools.** They touch nobody's private data.
- The server follows no redirect, reads a limited part of an answer and
  waits 10 seconds at most. A search that fails or is slow gives a short
  reason, without the address or the key.

## What was compared

Prices and terms are from each service's own pages, read on
27 December 2026.

### Web search

| | Cost | Who sees the search words | Terms that matter | Local model |
|---|---|---|---|---|
| [Brave Search](https://brave.com/search/api/) | $5 per 1,000, with $5 free credit a month; a card is needed | Brave. It says queries are never shared or trained on | [Results may not be stored](https://api-dashboard.search.brave.com/documentation/resources/terms-of-service), only held for a moment; end users need terms of their own | Yes |
| [Tavily](https://docs.tavily.com/documentation/api-credits) | 1,000 free a month without a card, then $0.008 each | Tavily and its AI providers | [Its terms](https://www.tavily.com/terms) let it keep queries and train on them | Yes |
| [SearXNG](https://github.com/searxng/searxng) at home | Free, but the household runs it | The search engines it asks, from the address of the house | AGPL-3.0; [its JSON answers must be switched on](https://docs.searxng.org/dev/search_api.html) | Yes |
| The AI provider's own search | $10 per 1,000 at [Anthropic](https://platform.claude.com/docs/en/agents-and-tools/tool-use/web-search-tool) and [OpenAI](https://developers.openai.com/api/docs/pricing), plus tokens | The provider, which has the conversation already | Anthropic asks for the sources to be shown | No |

### Weather

| | Cost | Key | Use in a product that is sold |
|---|---|---|---|
| [MET Norway](https://api.met.no/doc/TermsOfService) | Free | None | The data is [CC BY 4.0](https://api.met.no/doc/License), which allows it, with the source named. Each request must name the app and a contact. At most 20 requests a second for one application. A person must accept the terms |
| [OpenWeather](https://openweathermap.org/price) | Free up to a limit | One per household | Its pages say "commercial use permitted", with the source named (ODbL). The free plan is not named there |
| [Open-Meteo](https://open-meteo.com/en/pricing) | Free only for non-commercial use; the price of a paid plan was not readable | For a paid plan | Paid plan only |

## Later

- **The calendar:** reading and adding events.
- **Maps and navigation:** a navigation system of the household's own. It
  runs in the home, is installed on the phone, and uses the assistant and
  what it knows of the person. It is a longer project with a design of its
  own.

## Open questions

None at the moment. The readings are under "To confirm" in
[the open questions](../../../open-questions.md#live-information).
