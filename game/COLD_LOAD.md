# Cold loads on a Standard board

## Loading the selected language and deferring optional features

This comparison starts from `94e9fa7c`, **after** the [first pass](#first-pass). The baseline and target used the same seed, card art and media manifest. To reduce differences in host load, we ran the [mobile benchmark](bench/coldLoad.mjs) for both builds at the same time for each language, with up to four languages in parallel and a fresh browser per trial. We ran five trials in English and three in each of the 12 translations for each build. The [device profile and checkpoints](#time-from-navigation) were unchanged. All 82 runs decoded five opening cards in the selected language, tapped Keep and verified that the server had advanced to revision 1.

Every translated board previously requested seven English card images first. No board in the new build requested any other language's card art, historical text or art index, rulings or optional JavaScript module before the move was accepted. The benchmark checks the full request list against completed script, style and data responses. It also matches print URLs against the locales in the media manifest.

### All locales

Each cell shows before → after. Sizes cover all JS, CSS and JSON requested on this path. Times are median seconds from navigation on the gzip connection. **Playable** requires a reachable Keep control in the requested language. **With hand art** also requires the five faces to finish decoding. These are direct links to a Standard match. The timings include competition for bandwidth from fonts and images, which are excluded from the size totals.

| Language | Gzip KiB | Brotli KiB | Playable | Time saved | With hand art |
| --- | ---: | ---: | ---: | ---: | ---: |
| en | 1,705.1 → 1,369.0 | 1,516.2 → 1,212.4 | 11.42 → 9.02 | 21.1% | 14.36 → 12.05 |
| ca | 2,436.8 → 1,831.4 | 2,143.5 → 1,613.7 | 20.70 → 11.68 | 43.6% | 22.61 → 14.84 |
| de | 2,489.4 → 1,844.7 | 2,186.3 → 1,623.8 | 21.00 → 11.95 | 43.1% | 22.67 → 15.12 |
| es | 2,452.9 → 1,831.6 | 2,156.1 → 1,613.6 | 20.73 → 11.61 | 44.0% | 22.37 → 14.57 |
| fr | 2,461.8 → 1,848.5 | 2,159.7 → 1,624.5 | 20.71 → 11.73 | 43.4% | 22.36 → 15.28 |
| it | 2,439.0 → 1,828.6 | 2,145.2 → 1,612.1 | 20.72 → 11.58 | 44.1% | 22.60 → 14.84 |
| ja | 2,508.0 → 1,872.6 | 2,173.9 → 1,627.8 | 21.82 → 12.04 | 44.8% | 23.28 → 14.98 |
| ko | 2,491.9 → 1,860.8 | 2,169.1 → 1,622.2 | 21.35 → 12.04 | 43.6% | 22.82 → 15.33 |
| pl | 2,480.4 → 1,849.3 | 2,171.0 → 1,623.4 | 20.96 → 11.75 | 43.9% | 22.71 → 15.04 |
| pt | 2,428.3 → 1,825.5 | 2,136.1 → 1,609.2 | 20.61 → 12.06 | 41.5% | 22.20 → 14.89 |
| ru | 2,567.8 → 1,907.2 | 2,239.4 → 1,671.0 | 21.60 → 12.07 | 44.1% | 23.37 → 15.49 |
| zh-Hans | 2,495.0 → 1,860.6 | 2,164.0 → 1,617.2 | 21.27 → 11.83 | 44.4% | 22.77 → 14.65 |
| zh-Hant | 2,505.0 → 1,861.1 | 2,171.9 → 1,617.7 | 21.09 → 11.99 | 43.2% | 22.57 → 14.60 |

Median time to play fell by 41.5–44.8% across the 12 translations, with new medians between 11.58 and 12.07 seconds. English trials ranged from 10.89–11.89 seconds before to 8.98–10.05 after. Japanese trials ranged from 21.13–22.48 before to 11.98–12.66 after. Shared host load varied, so small differences between locales may reflect timing noise.

The entry script fell from 4,797,717 to 3,689,744 bytes raw, 1,541,958 to 1,198,199 bytes gzip and 1,361,508 to 1,050,752 bytes Brotli. The match HTML, outside the table above, grew by 143 bytes gzip for the module digests. The stylesheet was 204,073 → 203,702 bytes gzip. Japanese text fell from 797,424 to 490,904 bytes gzip. Its art index remained 24,753 bytes gzip.

The local checkout also picked up separate changes to card names and artwork during the comparison. Its startup files were within 0.5 KiB gzip of the isolated target in every language. The table excludes those concurrent changes.

Historical card text adds 51 KiB gzip for English and another 63 KiB for Japanese when needed. The rulings inspector uses 176 KiB for the English answers and 143 KiB for Japanese translations. The three optional modules in the measured build were approximately 199 KiB for hints, 107 KiB for secondary pages and 6 KiB for replay import, all gzip.

### Interaction checks

The production browser builds passed these checks across all 80 [responsive configurations](CHECKS.md#responsive-ui-checks), including short landscape phones and every iPhone Duo layout in the matrix.

- An Eternal game opened in saved Japanese with no English art. With an install pending and a ruling expanded, a language change from another tab kept the inspector and the choice open. A failed German ruling download left the English original readable. Reopening restored one German ruling. After returning to English the server accepted the install.
- Stat-only workshop searches needed no historical rules. A failed rules download showed a retry that preserved the query and restored the matching card text. This check used a simulated guest session and placeholder images.
- Home skipped the secondary screens. Both browsers rejected a deliberately corrupted script. Back and Forward worked during a stalled retry. We opened the deck editor, Campaign, profile, lobby, room workshop, puzzles, replay history and a legacy replay. We checked the admin gate and an incomplete share link without privileged access.
- A failed hint download could retry. Canceling while it loaded left the board unchanged. The suggested move and dismissal remained reachable in both browsers. Separate short landscape tests accepted an unaided move and ignored a late hint.

Two Chromium cases timed out on the first Eternal pass and passed on individual retries. Separate Standard and Eternal runs on Chromium and WebKit cycled through all 12 translations, including overlapping requests, reload, failure recovery and historical art fallback. Standard needed no historical data. The generated catalog was also compared with the source for all 13 languages, including reverse faces and full rulings.

The combined checkout passed another Standard and Eternal switch through all 12 translations with historical SVGs served by its running game server. A separate test process picked up newer, unbuilt renderer edits and returned 404 for two historical thumbnails. Local renderer changes require rebuilding the media manifest and browser packs together. The matching server returned the expected bytes.

The AI now uses structured public effects and card-specific tactics. All 853 AI tests passed. They include copied subroutines with no display captions and decisions that distinguish net damage from meat or core damage, and scoring from access. A separate check of historical draws and ICE pricing removed printed English rules before requesting advice.

These checks used emulated devices and automated language selection. The hint sweep resized within groups of similar input devices. Physical reach, native pickers, screen readers and live CDN behavior remain untested.

## First pass

The baseline is `21af40c0`. Both builds used the same media manifest and source tree, with only the browser data changes applied to the second build. The original `game.js` in this checkout was 9.96 MiB. These are local measurements of the production browser bundles.

### Browser downloads

Sizes in bytes. Gzip level 6 was served over HTTP and checked against Chromium Resource Timing. Brotli quality 5 is a separate size calculation with Node's zlib. Totals cover the script, stylesheet and JSON data requests on this path. They exclude the HTML shell, fonts, images, headers and match traffic.

| Asset | Before raw | After raw | Before gzip | After gzip | Before Brotli | After Brotli |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `game.js` | 10,439,168 | 4,781,477 | 3,909,682 | 1,536,115 | 3,636,954 | 1,356,216 |
| `game.css` | 893,793 | 893,793 | 203,700 | 203,700 | 190,706 | 190,706 |
| English total | 11,332,961 | 5,675,270 | 4,113,382 | 1,739,815 | 3,827,660 | 1,546,922 |
| Japanese data | 2,920,065 | 3,093,065 | 741,739 | 821,861 | 600,623 | 673,221 |
| Japanese total | 14,253,026 | 8,768,335 | 4,855,121 | 2,561,676 | 4,428,283 | 2,220,143 |

The Japanese download now includes localized labels and printing metadata previously in the script. Its two gzip responses were 797,108 and 24,753 bytes. English needed no data packs. Neither board requested a historical index or another language.

All 43,102 SHA-256 digests for historical and corrected SVG faces in the baseline manifest were present in the old script. None were present in the new one. A historical printing adds about 125 KiB gzip for that language's thumbnail and HD index. Corrected current cards use the current art pack. Across the 12 translations, a current art pack costs about 24 KiB gzip and a text pack costs 699–838 KiB gzip.

After the first pass the browser still needed the English card records across sets for search, legality checks and replay. Grouping their fields for compression preserved all 2,054 records, including catalog-only cards. Each selected text pack included historical card text and rulings. On a cold non-English start the board could appear in English and request English art while the packs downloaded.

### Time from navigation

The [benchmark](bench/coldLoad.mjs) opens a direct match link when the Corp chooses its opening hand. Both seats use real Standard decks (`spar-hb` and `spar-anarch`) with the same seed. Playable means the first animation frame with the Keep control enabled and reachable at its center. Japanese additionally requires the page in Japanese and the language catalog downloaded. The old build could partly translate the board before that point. The second checkpoint waits for both the control and all five card faces to decode. Each run taps Keep and checks that the server accepted the move.

Seconds. Medians and ranges from five runs per build in English and three in Japanese.

| Checkpoint | Before median (range) | After median (range) | Reduction |
| --- | ---: | ---: | ---: |
| English playable | 23.32 (22.99–24.05) | 11.02 (10.76–11.28) | 52.7% |
| English with hand art | 26.33 (25.91–27.10) | 14.22 (14.08–14.49) | 46.0% |
| Japanese playable | 32.68 (32.45–33.04) | 21.23 (21.17–21.82) | 35.0% |
| Japanese with hand art | 32.87 (32.62–33.24) | 22.72 (22.65–23.15) | 30.9% |

Chromium 149.0.7827.55 ran headless on macOS at 390 × 844 CSS pixels with touch, 3× display scale and a 4× CPU slowdown. CDP simulated 1.6 Mbps down, 0.75 Mbps up and 150 ms latency. Each run launched a fresh browser with the HTTP cache disabled, a valid test session cookie and the home screen tip dismissed. The local proxy streamed gzip for compressible responses. Images and fonts competed for bandwidth as usual.

This measures opening an existing match. It omits account setup and lobby navigation. Local server, proxy and WebSocket timing can differ from production. Shared host load varied throughout the runs. Absolute times apply to this emulation. No physical phone or live CDN was measured.

### Switching languages during play

The production browser build passed a live two-seat install decision in all 80 [responsive configurations](CHECKS.md#responsive-ui-checks) in Chromium and WebKit, including short landscape phones and every Duo layout. We switched languages with a move pending, retried a failed download, let a late response arrive after selecting another language and returned to English. The socket and decision stayed active, and the server accepted the install. We also checked both preferred hands and resized from a Duo cover to the inner display and back with Settings open.

Separate Standard and Eternal games exercised all 12 translations, returned to English and restored Japanese after a reload. Standard needed no historical index. In Eternal the Japanese thumbnail and full-size preview worked with the historical index blocked. A corrupted German art pack failed its integrity check and the retry succeeded.

Thirteen configurations needed a second run tapping the exposed card edge because another card covered its center. Playwright selected language options directly. Native picker behavior, physical devices and screen readers were outside these checks.

## Reproduce

Build each revision separately. Copy the benchmark to the older checkout if necessary. From each `game/` directory, with Playwright and Chromium installed or `PLAYWRIGHT_MODULE` and `CHROMIUM` set as in [responsive UI checks](CHECKS.md#responsive-ui-checks), run

```sh
npm run build
./with-bun ./postgres run node --experimental-strip-types bench/coldLoad.mjs
for locale in ca de es fr it ja ko pl pt ru zh-Hans zh-Hant
do
  LOCALE="$locale" ROUNDS=3 ./with-bun ./postgres run node --experimental-strip-types bench/coldLoad.mjs
done
```

Set `ALLOW_ENGLISH_ART=1` on the older build only to measure English prints requested before the selected language loads. The test creates and drops its own database schema. Each sample prints times in milliseconds and completed asset paths with encoded and decoded body sizes. It rejects requests for historical and unrelated language packs, including requests still in flight when the server accepts the move.
