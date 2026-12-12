# Media sources

Where the music of the media player comes from, and how it reaches the
player. Research from the package "Research: media sources", checked on
12 December 2026 against each platform's own terms, and measured on public
demo servers where possible. The player is described in
[a2ui](a2ui.md). The choices are decisions 1522 to 1524.

## The choice

| Source | Built in the first release | How |
|---|---|---|
| OpenSubsonic servers (Navidrome, Gonic, LMS, Ampache, Airsonic-Advanced and others) | Yes | One integration, plain HTTP |
| Jellyfin | Yes | Its own integration, plain HTTP |
| YouTube | Yes, video only | Official search API (YouTube Data API v3) and YouTube's embedded player in the media player card |
| Plex | No. Looked at again after the first release | |
| Spotify | Not decided yet. See [Spotify](#spotify) | |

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

Rust crates looked at: opensubsonic 0.7.1, submarine, jellyfin-sdk and
plex-api. None is mature enough. Plain `reqwest` and `serde` suffice:
four or five calls per integration, and no new dependency.

## Not verified

| Subject | What |
|---|---|
| Plex | Terms on third-party apps beyond the general licence. Some Plex pages refused our reader |
| YouTube | That the embedded player runs in our desktop and Android webviews. The exact search quota cost |
| Jellyfin | Cover art |

## Spotify

Not yet decided. The owner has not chosen. The finding is added here when
it is put to the owner.

## Recommendation

1. Build OpenSubsonic and Jellyfin in the first release.
2. Leave Plex out of the first release: unclear terms, and it needs the
   cloud.
3. Build YouTube as video only, through the official player, with the
   install owner's own key.
4. Spotify is decided separately.

The owner chose 1 to 3 on 12 December 2026.

## Open questions

- To research: whether Spotify can feed the media player. See
  [Spotify](#spotify) and question 69 in
  [the open questions](../../open-questions.md).
