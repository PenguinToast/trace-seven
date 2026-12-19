# Cold loads on a Standard board

The baseline is `21af40c0`. Both builds used the same media manifest and source tree, with only the browser data changes applied to the second build. The original `game.js` in this checkout was 9.96 MiB. These are local measurements of the production browser bundles.

## Browser downloads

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

The browser still needs the English card records across sets for search, legality checks and replay. Grouping their fields for compression preserved all 2,054 records, including catalog-only cards. Each selected text pack includes historical card text and rulings. On a cold non-English start the board can appear in English while the packs download, so the browser may also fetch English images.

## Time from navigation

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

## Switching languages during play

The production browser build passed a live two-seat install decision in all 80 [responsive configurations](CHECKS.md#responsive-ui-checks) in Chromium and WebKit, including short landscape phones and every Duo layout. We switched languages with a move pending, retried a failed download, let a late response arrive after selecting another language and returned to English. The socket and decision stayed active, and the server accepted the install. We also checked both preferred hands and resized from a Duo cover to the inner display and back with Settings open.

Separate Standard and Eternal games exercised all 12 translations, returned to English and restored Japanese after a reload. Standard needed no historical index. In Eternal the Japanese thumbnail and full-size preview worked with the historical index blocked. A corrupted German art pack failed its integrity check and the retry succeeded.

Thirteen configurations needed a second run tapping the exposed card edge because another card covered its center. Playwright selected language options directly. Native picker behavior, physical devices and screen readers were outside these checks.

## Reproduce

Build each revision separately. Copy the benchmark to the older checkout if necessary. From each `game/` directory, with Playwright and Chromium installed or `PLAYWRIGHT_MODULE` and `CHROMIUM` set as in [responsive UI checks](CHECKS.md#responsive-ui-checks), run

```sh
npm run build
./with-bun ./postgres run node --experimental-strip-types bench/coldLoad.mjs
LOCALE=ja ROUNDS=3 ./with-bun ./postgres run node --experimental-strip-types bench/coldLoad.mjs
```

The test creates and drops its own database schema. Each sample prints times in milliseconds and completed asset paths with encoded and decoded body sizes. It rejects requests for historical and unrelated language packs, including requests still in flight when the server accepts the move.
