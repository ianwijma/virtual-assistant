# Media sources

Where the music of the media player comes from, and how it reaches the
player. Research from the package "Research: media sources", checked on
12 December 2026 against each platform's own terms, and measured on public
demo servers where possible. The player is described in
[a2ui](a2ui.md). The choices are decisions 1522 to 1526.

## The choice

| Source | Built in the first release | How |
|---|---|---|
| OpenSubsonic servers (Navidrome, Gonic, LMS, Ampache, Airsonic-Advanced and others) | Yes | One integration, plain HTTP |
| Jellyfin | Yes | Its own integration, plain HTTP |
| YouTube | Yes, video only | Official search API (YouTube Data API v3) and YouTube's embedded player in the media player card |
| Plex | No. Looked at again after the first release | |
| Spotify | No. Built after the first release, as a client the user adds | See [Spotify](#spotify) |

## Terms and licence

| Source | Terms | Own player, audio only | Works without the cloud |
|---|---|---|---|
| OpenSubsonic | Open spec (Apache 2.0). We speak HTTP only, so the GPL or AGPL of the servers does not bind Heem | Yes | Yes |
| Jellyfin | GPL 2 server, no API terms. HTTP only | Yes | Yes |
| Plex | Only a personal, non-commercial licence. No developer agreement found. Needs an online plex.tv account. Remote streaming is behind Plex Pass | Yes | No |
| YouTube | Developer Policies III.G.2.5 permits selling a device that runs an API client. Conditions below | No, video only | No, and needs a key |

YouTube's conditions:

| Rule | What it means for the player |
|---|---|
| III.I.7: no separating audio from video | No audio-only play |
| III.I.9: no background play | Playing stops when the card is hidden or the screen is off |
| Embedded player rules | The video stays visible, at least 200 by 200. The player is not covered or restyled |
| III.D.1: no credentials in open-source projects | The owner of each install brings their own Google API key, kept in the vault |
| Extraction against the terms | yt-dlp, NewPipe, Invidious and Piped are not used |

## How music reaches the player

| | Self-hosted servers | YouTube |
|---|---|---|
| Path | Server adds the login from the vault and passes the stream on, to Heem's own player | The device runs YouTube's player inside the card |
| Login on the device | Never. Stream and cover URLs carry credentials in the query, so the server passes them on | Only the video id |
| Plays on with the screen off | Yes | No |
| Search | Server's own search | Official search API, with the install owner's key |

In a webview, YouTube's embedded player needs a valid Referer, or it
fails with error 153. Some music videos block embedding.

## Measured

| Server | What worked |
|---|---|
| Navidrome demo (v0.65.0, `openSubsonic: true`) | Password and token login. `search3` returns songs with a `coverArt` id. `stream` with `format=raw` and a Range header returns 206 `audio/mpeg`. `getCoverArt&size=200` returns a JPEG |
| Navidrome, transcoded | `format=opus&maxBitRate=96` returns 200 `audio/ogg` and ignores Range. Seeking a transcoded stream needs `timeOffset` |
| Jellyfin demo | `POST /Users/AuthenticateByName` with the `Authorization: MediaBrowser Client=…, Device=…, DeviceId=…, Version=…` header returns an access token. `/Items?searchTerm=…&includeItemTypes=Audio&recursive=true` works. `/Audio/{id}/stream?static=true` with Range returns 206 `audio/flac`. `/Audio/{id}/universal` (transcode to mp3) works only with the token in the header, not as `api_key` in the query. Cover art not verified |

## Code to use

Finding from the research, not a decision: rust crates looked at were
opensubsonic 0.7.1, submarine, jellyfin-sdk and plex-api. None is mature
enough. Plain `reqwest` and `serde` suffice: four or five calls per
integration. The one new dependency is `md-5`, for the OpenSubsonic login
(see [The first release](#the-first-release)).

## The first release

How the package "Media sources" works in the first release (decisions
1880 to 1890).

| Subject | What is built |
|---|---|
| Stream address | A device's player fetches a stream with a random play token in the stream address, as an `<audio>` element sends no Bearer header. The token is kept in memory, so it is forgotten on a restart, and is valid for 12 hours |
| Who may use a source | The whole household. Access per person comes later, in a table of its own |
| Who may connect | An admin only connects, tests and removes a source |
| Jellyfin login | The vault keeps only the access token. The password is used once and dropped |
| OpenSubsonic login | Token and salt (md5), with the new dependency `md-5`. The API-key way comes later |
| Raw or converted | The stream is sent raw (`format=raw` or `static=true`), with Range requests, so seeking works. Converting comes later |
| YouTube keys | At most one per install. YouTube is one connected source, with the install owner's key in the vault |
| What the tool searches | Tracks and albums. The tool finds tracks, and also an album, and returns the album's tracks. Artists and playlists come later |
| YouTube on a device without a screen | YouTube results are left out there (`with_screen`) |
| The card | The tool returns the found tracks or videos in exactly the shape the media player card takes: `source_id`, `item_id`, `title`, `media_kind`, and the artist, the album and the length when known. It does not build a card: the assistant puts the items in a `MediaPlayer` unchanged. A card holds one or more tracks, or one YouTube video |
| Browsing | The messages with which a device browses a source's albums and artists are built in the first release, beside search (`media.find`) |

## Not verified

| Subject | What |
|---|---|
| Plex | Terms on third-party apps beyond the general licence. Some Plex pages refused our reader |
| YouTube | That the embedded player runs in our desktop and Android webviews. The exact search quota cost |
| Jellyfin | Cover art |

## Spotify

Not in the first release (decision 1525). It is built after it.

| Rule | What it means |
|---|---|
| Developer Policy III.3 (effective 7 January 2027): "Do not create an agent or assistant (including any AI agent or AI assistant) or any SDA that enables a user to control Spotify with their voice, eyes, haptics, or any other gesture or biological output" | Covers the Web API, the Web Playback SDK and embeds |
| Policy IV.2 | No commercial use of streaming apps |
| Web Playback SDK | Not in commercial projects without Spotify's prior written approval |
| Hardware SDK (eSDK) | Organisations only, through a systems integrator or with Alexa or Google Assistant |

Heem may not ship a Spotify client:

| Client | Why not |
|---|---|
| Soloist (official headless Connect client, August 2026) | "Do not redistribute Spotify Soloist archives or binaries directly". Builds expire after 90 days |
| Desktop client | Licensed for personal, non-commercial use |
| librespot | Unofficial (MIT). Its README says use is "probably forbidden" |

Comparable projects: Home Assistant uses the Web API with the user's own
client id. Music Assistant plays through librespot or Soloist.

### After the first release

The idea: the user adds a Spotify client in a container on the server,
with their own Premium account. Heem controls it from outside and passes
its sound on to the device. Heem ships only its own side.

| Variant | Control | Sound | Weak points |
|---|---|---|---|
| A: Soloist | Local WebSocket: status, now, queue, pause, play, volume. Plays one Spotify URI | PipeWire or PulseAudio | No search. Expires every 90 days |
| B: desktop client under a virtual screen | MPRIS or UI automation | Captured | Untested, fragile |
| C: go-librespot | REST API and WebSocket events | Raw named-pipe output. Published container image | Search is experimental and off by default. Breaks when Spotify changes things |

For the user the terms stay unclear in all three: personal, non-commercial
use; "You agree that you will not redistribute, sell or or transfer the
Spotify Service or the Content"; and the assistant ban. There is a risk of
breakage or an account ban. Which variant is built is not decided.

Not verified:

| What |
|---|
| Whether the Developer Policy covers Soloist |
| A pipe or stdout output of Soloist |
| MPRIS and headless behaviour of the desktop client |
| Whether Spotify would give written approval |
| Widevine in our webviews |

## Open questions

- Which of the three container routes brings Spotify to the media player
  after the first release: Soloist, the desktop client, or go-librespot?
  The user adds the client; Heem ships only its own side.
