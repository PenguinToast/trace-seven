# How Trace Seven serves a game

In the [production image](deploy/Dockerfile), the browser uses the game origin for assets and play. Cloudflare serves fingerprinted media, scripts, CSS and data packs from its cache or R2. The [Rust server](rust/README.md#native-server) `trace7-server` handles pages, accounts and live games. PostgreSQL holds player and match state. The workshop can also request [public decklists](SECURITY.md#netrunnerdb-and-retekidb-links) directly from their providers.

Node builds the TypeScript browser client and runs the [ruling checks](rulingChecks.mjs) that supply evidence for the inspector. The [release workflow](deploy/README.md) uses a separate [Node client](deploy/check-native.mjs) to check the published routes, security headers and guest reconnects against two Rust replicas. The production container needs no JavaScript toolchain. Use a disposable database for [local server checks](README.md#development-checks).

## Request paths

```mermaid
flowchart TD
    Browser["Player's browser"] <--> Edge["Cloudflare on the game domain"]
    Edge -->|"/static/ and rewritten /modules/ and /packs/ URLs"| Cache["CDN cache"]
    Cache -->|"Cache miss"| R2["Public R2 bucket · immutable bytes"]
    Edge <-->|"Cloudflare Tunnel"| Tunnel["cloudflared in DigitalOcean Kubernetes"]
    Tunnel <-->|"HTTP and WebSockets via the game Service"| Proxy["Envoy in each game pod · 8080"]
    Proxy <-->|"loopback · 4310"| Rust["trace7-server in the same pod"]
    Rust -->|"Pages and local fallback files"| Files["Files in the release image"]
    Rust -->|"Named media requests"| Index["Read-only SQLite redirect index in the image"]
    Rust <-->|"Accounts, commands and replays"| PG[("PostgreSQL")]
```

The [production Envoy configuration](https://github.com/PenguinToast/penguintoast-infrastructure/blob/main/infrastructure/trace7/kubernetes/game-envoy.yaml.tftpl) handles forwarding headers, request size limits and WebSocket upgrades. It has no per-card routing rules. The [self-hosted nginx example](deploy/nginx.conf) also terminates TLS.

### Opening a game

1. `GET /skirmish` returns the game HTML. `/` has its own opening page. A bookmark such as `/match/abc` opens the game shell and grants no access to the board by itself. The [public guides](routes.ts) have separate pages and need no game connection.
2. The HTML requests the catalog and game scripts in parallel under separate `/static/<sha256>.js` URLs and loads `/static/<sha256>.css`. Each has its own integrity check. The catalog executes first. The browser loads optional modules and data as needed, for example `/modules/pages/<sha256>.js` and `/packs/historical-fr/<sha256>.json`. The historical pack maps print codes to image URLs. It contains no SVG bodies.
3. For a French card the board can use `/historical/fr/01001.svg` and the inspector `/historical/hd/fr/01001.svg`. While the pack loads or if it fails, the server redirects the named URL to `/static/<sha256>.svg` with `307` and `Cache-Control: no-store`. Once the URL map arrives, new lookups use the fingerprint directly. Cards already on screen can keep their named URLs without reloading. The [notification worker](public/join-alerts.js) also relies on a named URL for its `/trace-192.png` icon.

On both domains the edge rewrites supported module and pack URLs to canonical, query-free `/static/<sha256>.<ext>` keys before routing to R2. Direct requests to the production Rust server for `/static/` return `404`. Game pods have no R2 credentials.

In the `runtime` image, `media-redirects.sqlite` maps each exact public path to a 32-byte SHA-256 digest. The [Rust media handler](rust/assets/src/media.rs) opens it read-only through `rusqlite` with a 256 KiB page cache. It needs no database service or startup scan. Lookups happen after protocol checks and request limits. The browser’s `/manifest.json` describes the game build, and player data stays in PostgreSQL.

Only local and packed servers load the full media JSON and build lookup maps in memory. Local play reconstructs historical SVGs from the checked-in archive and reads other media from disk. Packed mode reads approved files by digest and extension from `media-objects/`.

### Optional downloads

Use the shared loaders. Both reuse pending and successful downloads, verify SHA-256 and let a later call retry after failure.

- Both [game shells](build.mjs) pin the gameplay JSON pack hashes. [`loadPack`](browserData.ts) fetches each pack with a 30-second timeout. The server greeting separately pins release translations. Opening **What’s new** in a translated game fetches just that language’s `/static/<sha256>.json`. If unavailable, the original notes remain readable.
- The [HTML build](build.mjs) pins the `pages`, `ai` and `importReplay` module hashes. [`loadModule`](ui/loadModule.ts) loads a module with subresource integrity before importing its exports. It adds a numbered `?retry=` on subsequent attempts to avoid reusing a failed module request.

The [HTTP handler](rust/assets/src/routes.rs) accepts that query only for modules and checks hashes against the local files. In production the edge maps retries to the original bytes. An open tab can fetch an older module or translation for the first time after its game pod has retired. Browser files remain public for 30 days after their last release reference. Keep the integrity check on retries. Local servers have only the current build.

### What a translated game downloads

The two opening scripts include English UI strings, stock card text and image fingerprints. They contain no card images. A French game waits for `locale-fr` and `art-fr` before showing the first hand. The [language provider](ui/i18n/language.tsx) keeps the game mounted and the previous language active during a switch. If the download fails, Settings offers a retry. A first visit falls back to English. A late response cannot override a newer selection.

- **Historical images.** The first [historical printing](ui/cards/printings.ts) outside the stock art pack asks for `historical-fr` in the background. No English historical URL list or English copy of the image is needed. A named request costs an extra round trip to the game origin. If the list fails, redirects still work and a later lookup can retry the list after one minute. Other languages and the Settings retry are independent.
- **Historical text.** A French historical match, inspection or rules search loads `rules-fr` and [`rules-en`](ui/cards/historicalRules.ts). The provider requests text for the displayed language even while another language is pending. The English source supports [bilingual search](ui/workshop/search.ts), original wording and [glossary links](ui/cards/PrintedRules.tsx). A Standard opening hand needs neither text pack. Looking up rulings separately loads the English ruling records and their translations.

The [browser catalog](browserPrintings.ts) uses short, published historical paths as lookup keys where possible. Older identity fronts keep direct image references for portrait cropping. Keep the server catalog, replay fingerprints and standalone walkthroughs independent of this optimization. Follow the [cold load checks](COLD_LOAD.md) when changing entry points or packs.

### Playing a turn

Account operations such as `/api/profile` use HTTP. The [game client](ui/client.ts) opens a same-origin WebSocket at `/` and sends `hello`. A player sends a `move` message on that connection. The server checks the session, seat, branch, board revision and legal action, then commits the decision and retry receipt in PostgreSQL. Each replica sends authorized views to its own connected players. PostgreSQL notifications tell other replicas which state to reload without sending private boards through the notification channel. [Replay reads](rust/server/src/native/archive.rs) share at most two of the eight game connections on a replica.

The [WebSocket transport](rust/server/src/ws/wire.rs) normally sends a Ping every 30 seconds. When a reconnect supplies a signed previous connection ID for the same identity, the replacement also probes after six quiet seconds. This helps keep the connection open across short network idle limits without running a game command. Traffic can defer a probe up to the normal 30-second interval. Only one Ping is outstanding at a time. The server still allows 30 seconds for a Pong.

### Changing replicas during play

For a routine deployment, bring up the replacement before withdrawing the old endpoint. Keep its proxy available to existing streams while Rust drains. A tab opts in with `handoff: true` in its greeting. On `restart`, it pauses new sends, keeps the current table and drafts mounted and replies with `restartAck`. WebSocket ordering puts commands already on the wire ahead of the acknowledgement. The server finishes those commands and sends their replies before closing that socket. An idle player can reconnect while another player waits for a write.

After acknowledgement, the server sends 1001 (Going Away) and allows up to a second for the closing handshake. The restart notice already told the tab to reconnect promptly. Some WebKit clients treat 1012 as an abnormal close. Older clients without the handshake still use 1012 to distinguish a restart. Server metrics count both planned paths as restarts.

The new socket authenticates again and reopens the player's current view before releasing waiting commands. Input collected during the pause keeps the chosen action, revision, branch and request ID. Only its first transmission uses the new connection ID. For an interrupted write the tab resends the original bytes, including the old connection ID, under the [retry ledger](SECURITY.md#retry-ledger). A replayed receipt alone cannot refresh a board. An invalid choice, an expired session or lost permission still requires a real response from the server.

The [server](rust/server/src/main.rs) waits up to a second for pause acknowledgements. In parallel it finishes active HTTP requests for up to four seconds before stopping the account dispatcher. The total shutdown budget is six seconds. An older tab uses ordinary reconnect and receipt recovery. After eight seconds without a successful handoff the new tab shows the ordinary offline state. The tab never persists waiting commands across a reload or a player change.

The client renews active chat subscriptions before sending a queued message and rechecks the account for changes from another tab. An upload can still be buffered at the proxy when the old game exits. The [profile client](ui/profile.ts) retries an interrupted account read or versioned profile save once after one second. The save uses the same account ID, version and payload. A concurrent or already committed save returns the current profile for reconciliation. Credential changes and tip claims never take this retry path.

When the socket rejects the session, the [account screen](ui/account.tsx) refreshes the identity once. A second rejection pauses at **Retry** so a browser that cannot send the session cookie will not loop. The client counts an authentication message and the corresponding 4001 close once. An accepted `hello`, a sign-in change or an explicit retry resets this limit. Refreshing a guest token in another tab does not.

If the [live decoder](ui/liveMessages.ts) rejects a board, the client keeps the last readable position, settles the failed watch and asks the player to reopen the game. It can still display a later valid update. It sends one [delivery diagnostic](monitoring/README.md#reproducing-a-failure) per socket without retrying the move or replaying the diagnostic across a reconnect.

When tracing is enabled, the [browser](ui/socketTraces.ts) and server negotiate `socketTraces` in `hello`. During automatic reconnection the tab returns the previous signed connection ID from memory to the same origin. The [server](rust/server/src/native/metrics/trace/socket.rs) validates it against the current identity. Only a short digest appears in the private [connection traces](monitoring/README.md#did-a-player-lose-a-live-board). Reloading or opening another tab starts a separate chain.

The browser acknowledges the active board after accepting its fresh watch response and subsequent revisions. It updates visibility and clears the receipt on leaving the table. Rust matches each receipt against the authorized board and recent sent revisions. These messages are best effort, have their own budget and never enter the game queue or retry ledger. A close records the last acknowledged revision and visibility. A linked reconnect records the handshake and the first restored board separately. Neither signal authorizes access or changes any save.

See [WebSocket transport](rust/server/src/ws.rs), [command dispatch](rust/server/src/native/commands.rs), [retry receipts](rust/server/src/native/receipts.rs) and [replica notifications](rust/server/src/native/cluster.rs).

Since schema 29, `native_rooms`, `native_matches` and `native_steps` hold playable state. The [historical reader](rust/server/src/native/matches/legacy.rs) authenticates retained recordings in `native_archives` and checks access before returning a perspective. It cannot turn a recording into a live game. The recording reader marks historical multiplayer results with `archivedRoom`. These retain both seats and any confirmed replay permissions. Lobby and result views omit unanswered offers because the retired rooms cannot accept votes. See [replay storage](REPLAY.md) and the [recovery procedure](deploy/README.md#native-database-recovery).

## Media inventory

Each **logical route** is a row in `media-manifest.json` with a path, size and SHA-256. A **stored object** is identified by its digest and extension. Many paths use the same HTTP handler, and aliases share one object. These counts describe the available library. They exclude application endpoints, optional modules and packs, and say nothing about the number of requests during a game.

### Example from build `baa3a659c`

The [export inventory](deploy/media-paths.mjs) and manifest gave these counts for one local build. Count the candidate manifest again when planning a release.

| Media family | Logical routes | Unique objects |
| --- | ---: | ---: |
| Historical and Reboot SVG faces | 60,080 | 59,716 |
| Stock WebPs under `/translations/` | 15,464 | 15,464 |
| Originals under `/art/objects/` | 2,685 | 2,685 |
| Voice clips | 474 | 474 |
| Heist art | 193 | 193 |
| Home art, portraits, playmats and root assets | 78 | 77 |
| **Media manifest** | **78,974** | **78,609** |
| **Static release including main JS and CSS** | **78,976** | **78,611** |

- [Historical printings](historicalPrints.ts) include 1,405 historical fronts and 4 extra faces, 635 Reboot fronts and 18 extra faces, 246 alternate print codes and 3 corrected editions. That gives 2,311 face codes. For 2,308 codes, English plus 12 translations each have a board and an HD image. Three corrected editions already have English stock images. The SVG count is **(2,308 × 13 + 3 × 12) × 2 = 60,080**. The 653 Reboot faces account for the increase from 43,102.
- Fourteen pairs of codes share artwork, for example `50001/1` and `59001`. Across 13 languages and two sizes these account for 364 duplicate SVGs. The two Barlow font licenses share one text object.
- [Stock printings](server/printDetails/stockZoom.ts) include 620 thumbnails in each of 13 languages and 617 HD WebPs in each of the 12 translations. This gives **620 × 13 + 617 × 12 = 15,464**. English enlargements are under `/art/objects/`. The three corrected translations use the SVG pairs above.

## What crosses the release boundary

In the [example build](#example-from-build-baa3a659c), the unique media bodies totaled 11.96 GB before compression, including 9.98 GB of historical SVGs. The full media manifest was 10.29 MB. A code-only deployment with all media present transfers the manifest and checksum index between CI runners with zero generated image bodies. The deployment runner obtains changed bundles from the pinned image and restores missing direct files from the [release asset lock](ASSETS.md) or its checked-out fonts and icons. A first seed or changed artwork can still require a large transfer.

The [handoff](deploy/media_handoff.py) uses a public inventory to select missing generated files. The digest-pinned production image omits `media-manifest.json`. Its `media-manifest.sha256` contains 64 hexadecimal digits followed by a newline. The [publisher](deploy/publish_media.py) compares that value with the SHA-256 of the raw handoff manifest, rechecks the bucket, verifies sources and [stored SHA-256 checksums](deploy/README.md#public-asset-verification), and checks the final inventory. It reuses earlier verification for admitted objects with matching size and ETag. A missing required body stops promotion.

The [release limits](deploy/media_limits.py) allow 200,000 logical routes including browser files, 32 MiB per JSON manifest or handoff index, and 600,000 public objects across releases. The per-object limits are 12 MiB for [game.js](deploy/check_public_assets.py) and 8 MiB for every other file, including [optional scripts and packs](deploy/browser_files.py). See the [release workflow](README.md#release-workflow) for deployment and recovery.
