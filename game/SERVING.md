# How Trace Seven serves a game

This guide describes the Docker `runtime` target in this checkout. The earlier build at `11c045eef` defined 9,425 media URLs, including the notification icon, and zero historical card URLs. The historical redirects were introduced with the new card catalog so the browser can show a selected printing before its art pack arrives.

The browser uses one origin. Cloudflare serves fingerprinted media and the main JavaScript and CSS from its cache or R2. Bun serves pages, optional browser code and data, accounts and live games. PostgreSQL holds player and match state.

## Request paths

```mermaid
flowchart TD
    Browser["Player's browser"] <--> Edge["Cloudflare on the game domain"]
    Edge -->|"Canonical /static/ URL"| Cache["CDN cache"]
    Cache -->|"Cache miss"| R2["Public R2 bucket · immutable bytes"]
    Edge <-->|"Cloudflare Tunnel"| Tunnel["cloudflared in DigitalOcean Kubernetes"]
    Tunnel <-->|"HTTP and WebSockets via the game Service"| Proxy["nginx in each game pod · 8080"]
    Proxy <-->|"loopback · 4310"| Bun["Bun in the same pod"]
    Bun -->|"Pages, packs and modules"| Files["Files in the release image"]
    Bun -->|"Named media requests"| Index["Read-only SQLite redirect index in the image"]
    Bun <-->|"Accounts, commands and replays"| PG[("PostgreSQL")]
```

The [infrastructure template](https://github.com/PenguinToast/penguintoast-infrastructure/blob/726f609b3f1e1af4af129eba45c9749681d4227c/infrastructure/trace7/kubernetes/game-nginx.conf.tftpl) has one upstream and one catch-all location for the game hostnames. nginx handles forwarding headers, request size limits and WebSocket upgrades. It has no per-card routing rules. The [self-hosted example](deploy/nginx.conf) also terminates TLS.

### Opening a game

1. `GET /skirmish` returns the game HTML. `/` has its own opening page. A bookmark such as `/match/abc` opens the game shell and grants no access to the board by itself. The [public guides](routes.ts) have separate pages and need no game connection.
2. The HTML loads `/static/<sha256>.js` and `/static/<sha256>.css` with subresource integrity checks. The browser loads optional modules and data as needed, for example `/modules/pages/<sha256>.js` and `/packs/historical-fr/<sha256>.json`. Bun checks the requested hash against the file before allowing immutable caching. The historical pack maps print codes to image URLs. It contains no SVG bodies.
3. For a French card the board can use `/historical/fr/01001.svg` and the inspector `/historical/hd/fr/01001.svg`. While the pack loads or if it fails, Bun redirects the named URL to `/static/<sha256>.svg` with `307` and `Cache-Control: no-store`. Once the URL map arrives, new lookups use the fingerprint directly. Cards already on screen can keep their named URLs without reloading. The [notification worker](public/join-alerts.js) also relies on a named URL for its `/trace-192.png` icon.

Only canonical, query-free `/static/` URLs go to R2. The production game origin returns `404` for those URLs if they reach Bun. Game pods have no R2 credentials.

In the `runtime` image, `media-redirects.sqlite` maps each exact public path to a 32-byte SHA-256 digest. The built-in `node:sqlite` API in Bun and Node reads the file with a 256 KiB page cache. It needs no database service or startup scan. Lookups happen after protocol checks and request limits. The browser’s `/manifest.json` describes the game build, and player data stays in PostgreSQL.

Only local and packed servers load the full media JSON and build lookup maps in memory. Local play reconstructs historical SVGs from the checked-in archive and reads other media from disk. In offline CI the test client stages only the requested files in memory and the packed server reads them by digest.

See the [HTML build](build.mjs), [pack loader](browserData.ts), [print selection](ui/cards/printings.ts) and [HTTP file handler](server/files.ts).

### What a translated game downloads

The shared script includes English UI strings, stock card text and image fingerprints. This saves English players a separate request. The script contains no card images. A French game waits for `locale-fr` and `art-fr` before showing the first hand. If that download fails, [Settings](ui/i18n/language.tsx) offers a retry. The previous language stays active, or English on a first visit.

- **Historical images.** The first historical printing asks for `historical-fr` in the background. No English historical URL list or English copy of the image is needed. A named request costs an extra round trip to the game origin. If the list fails, redirects still work and a later lookup can retry the list after one minute. Other languages and the Settings retry are independent.
- **Historical text.** A historical match, inspection or rules search loads `rules-fr` and `rules-en`. The English source supports [bilingual search](ui/workshop/search.ts), original wording and [glossary links](ui/cards/PrintedRules.tsx). A Standard opening hand needs neither text pack. Looking up rulings separately loads the English ruling records and their translations.

With the December 19 catalog, the SQLite file takes 6.06 MB on disk. A local prototype embedded English historical URLs in the main script and merged translated URLs into each stock art pack. Compared with `56a0e78bd`, it added 103,200 bytes to every cold load and another 177,998 bytes for French before any historical card appeared. The lazy French image list is 177,867 bytes and the shared historical English text is 73,497 bytes. These are gzip level 9 body sizes. See the [Standard board measurements](COLD_LOAD.md) for browser timings.

The [browser build](browserPrintings.ts) now uses short, published historical paths as lookup keys for 1,925 older faces. The first visible card still goes through the same printing and language selection, with no wait for the URL list. The 137 older identity fronts keep direct URLs because profile portraits crop the original image. Another 36 workshop-only faces have only a scan. The server catalog, replay fingerprints and standalone walkthroughs keep their original references.

Compared with `fd1432486`, the shared script shrank from 1,282,899 to 1,216,885 bytes at gzip level 9 and from 970,967 to 909,461 bytes at Brotli quality 11. The language and art packs are unchanged. Replacing matching hashes or string literals with a single character and recompressing gives the following estimates in gzip bytes. Short historical paths are excluded from the fingerprint counts.

| Embedded metadata | Before | After |
| --- | ---: | ---: |
| 620 stock English thumbnail and zoom pairs | 48,711 | 48,353 |
| Older catalog base image fingerprints | 80,123 | 8,848 |
| Card titles and stock rules text | 43,772 | 42,245 |
| **All three masked together** | **171,235** | **99,258** |
| **Including English UI and gameplay strings** | **324,859** | **253,300** |

The last line also masks literals matching authored UI keys or translation keys in `locale-fr`, excluding the `local/` and `print/` identifiers. Some matching strings double as program identifiers. Compression shares repeated text across categories, so the estimates do not add up exactly. Moving strings to a pack would still require references in the script.

### Playing a turn

Account operations such as `/api/profile` use HTTP. The [game client](ui/client.ts) opens a same-origin WebSocket at `/` and sends `hello`. A player sends a `move` message on that connection. Bun checks the session, seat, branch, board revision and legal action, then commits the decision and retry receipt in PostgreSQL. Each replica sends authorized views to its own connected players. PostgreSQL notifications tell other replicas which state to reload without sending private boards through the notification channel. Replay reads have a separate queue.

See [transport](server/transport.ts), [command dispatch](server/commands.ts), [transactions](server.ts), [replica notifications](server/clusterEvents.ts) and [replay storage](REPLAY.md).

## Why one release has almost 79,000 media URLs

Each **logical route** is a row in `media-manifest.json` with a path, size and SHA-256. A **stored object** is identified by its digest and extension. Many paths use the same HTTP handler, and aliases share one object. These counts describe the available library. They exclude application endpoints, optional modules and packs, and say nothing about the number of requests during a game.

Local build at `baa3a659c`, counted from the [export inventory](deploy/media-paths.mjs) and manifest.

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

The unique media bodies total 11.96 GB before compression, including 9.98 GB of historical SVGs. The full media manifest is 10.29 MB. A code-only deployment with all media present transfers the manifest and checksum index between CI runners with zero generated image bodies. The deployment runner obtains changed bundles from the pinned image and missing tracked files from the release commit. A first seed or changed artwork can still require a large transfer.

The [handoff](deploy/media_handoff.py) uses a public inventory to select missing generated files. The digest-pinned production image omits `media-manifest.json`. Its `media-manifest.sha256` contains 64 hexadecimal digits followed by a newline. The [publisher](deploy/publish_media.py) compares that value with the SHA-256 of the raw handoff manifest, rechecks the bucket, verifies sources and SHA-256 readbacks, and checks the final inventory. A previously admitted object with matching size and ETag can be reused. A missing required body stops promotion.

The [release limits](deploy/media_limits.py) allow 200,000 logical routes including JS and CSS, 32 MiB per JSON manifest or handoff index, and 600,000 public objects across releases. The [per-object limits](deploy/check_public_assets.py) are 8 MiB for media and CSS and 12 MiB for JavaScript. These are validation bounds. See the [release workflow](README.md#release-workflow) for deployment and recovery.
