# Cold loads on a Standard board

The first playable frame is the one where the player can tap **Keep** in their chosen language. Track first content separately. A loading screen can advance first paint without shortening the wait for Keep. Also record when all five opening cards have decoded and whether the server accepted the tap.

## Keep optional work off the opening board

| Change | Existing path | What to preserve |
| --- | --- | --- |
| First paint | [Shell](openingShell.ts), [entry](main.tsx), [loading bar](ui/LoadingBar.ts) | The shell can paint before the full stylesheet arrives. Enable the sheet after the first frame or immediately in a hidden tab. Mount React once styles are ready. Keep the public guide links usable while Home loads. |
| Interface or card text | [Pack builder](ui/localeData.ts), [translator](ui/i18n/translator.ts), [language provider](ui/i18n/language.tsx) | Validate template slots before hashing. Use the selected dictionaries directly. Wait for the initial locale and art before painting the hand. Subsequent switches keep the current screen and translator until their replacements are ready. |
| Historical or Reboot text | [Historical demand](ui/cards/historicalRules.ts), [match artwork](ui/cards/artwork.ts), [search](ui/workshop/search.ts) | Keep titles and metadata synchronous. Fetch the historical rules for a match that needs them, an inspector or a rules query. A stats-only search can run without them. Refresh the active translator when the text arrives. |
| Card art | [Printing selection](ui/cards/printings.ts), [browser catalog](browserPrintings.ts), [image sizes](ui/cards/cardArt.ts) | Respect the match’s visible printing pins. Use a logical URL while a historical art index is unavailable. A pinned older print can need this path even in Standard. Keep the credit, thumbnail and original on the same printing. |
| Rulings | [RulingList](ui/shared.tsx) | The inspector requests the English index. Expand the list to fetch the selected translation. Keep the English original readable if that request fails. |
| Secondary screens, hints or replay files | [Pages](ui/pages.ts), [hint controls](ui/table/useTableControls.ts), [replay reader](ui/table/replayFile.ts) | Use a dynamic import at the point of need. Put shared code in a small independent module. Import types with `import type`. |

[The linker](ui/linkModules.ts) folds **all shared JavaScript chunks** into the initial script. A static import can therefore move a whole screen into the initial download even when the browser still requests a separate pages module later. [The production build](ui/bundle.ts) checks which sources contributed bytes to the entry and shared chunks. It rejects page implementations re-exported by the page index, the hint policy and traits, replay import and promotion, the match engine and raw language or ruling data. The diagnostic reports each file’s contribution before final bundling and compression.

When introducing another optional entry, check its implementation in `checkOpeningScript` and update the [module delivery tests](tests/media/files.test.ts). The build check covers specific dependencies. Run the benchmark as well to catch a new fetch on startup or growth in code that already ships.

The HTML pins [JSON packs](browserData.ts) and [optional scripts](ui/loadModule.ts). The two ordered module tags let the browser fetch the generated catalog and UI together. Each file has independent subresource integrity. The UI reads the verified catalog synchronously and shares it and its React contexts with optional modules. Keep standalone walkthroughs self-contained. Both loaders verify the download, share pending requests and allow retry after failure. The 30-second timeout applies to JSON packs. An obsolete URL can require a refresh to load the matching shell. Rebuild the browser and media manifest together after changing the renderer or artwork.

Run `node --experimental-strip-types tests/audit/updateReload.mjs` from `game/` with the [responsive browser setup](CHECKS.md#responsive-ui-checks). Pass `chromium` or `webkit` to run just that engine. The walkthrough uses the reload fixture below to check a release-only reconnect, translated history, background requests without executing future code, and refresh from the notice or the dialog.

## Reproduce

From `game/`, use the [responsive browser setup](CHECKS.md#responsive-ui-checks) for Playwright and Chromium. Build each revision separately with the same media and the release Rust server. Run the same rounds on both, alternating builds under similar machine load.

```sh
unset DATABASE_URL TEST_DATABASE_URL
npm run build
cargo build --locked --release --manifest-path rust/Cargo.toml -p trace7-server --bin trace7-server
node --experimental-strip-types --test tests/media/files.test.ts
./postgres run node --experimental-strip-types bench/coldLoad.mjs
for locale in ca de es fr it ja ko pl pt ru zh-Hans zh-Hant
do
  LOCALE="$locale" ROUNDS=3 ./postgres run node --experimental-strip-types bench/coldLoad.mjs
done
```

[The benchmark](bench/coldLoad.mjs) requires this checkout’s private PostgreSQL socket. Each round uses a fresh disposable schema and loopback ports. The [Rust test harness](rust/seeded.mjs) prepares the Standard opening with Overtime, Wrecking Crew and seed `cold`. The release server then loads that save and serves the board. Set `CARGO_TARGET_DIR` consistently for both commands if you use a separate build directory.

Group samples by build and locale. Each round reports `backend: "rust"`.

Each round starts a fresh Chromium with the HTTP cache disabled, touch, 390 × 844 CSS pixels, 3× display scale and 4× CPU slowdown. The gzip proxy and throttling simulate 150 ms latency, 200,000 bytes/s down and 93,750 bytes/s up. The default is five rounds in English. Set `TIMELINE=1` for request and WebSocket timings.

- Compare median `playableMs` and `artMs` from navigation. The control must be enabled and hit-testable at its center. The benchmark waits for the five localized images, taps Keep and verifies revision 1 on the server. Account setup and lobby navigation are outside the timing.
- Sum the encoded sizes in `assets` for JS, CSS and JSON. Count HTML separately. Fonts and images compete for bandwidth but are outside those totals. Report the browser version, build revisions, compression and sample sizes. The proxy uses gzip. Report offline Brotli estimates separately.
- A stock English opening uses the catalog and UI scripts, one stylesheet and no JSON packs. Other locales may add their own text and art. The benchmark checks requested paths against completed responses and rejects historical packs, unrelated art, extra scripts and page errors. Reserve `ALLOW_ENGLISH_ART=1` for comparisons against older builds that first painted English cards.

## Reload across builds

Run [the reload benchmark](bench/reload.mjs) from `game/` after building the browser. It uses the same Playwright setup as the cold benchmark. Set `BASELINE` to another build's public directory with matching media to include a comparison. For an older build with a single script, only `game.js`, `game.css`, `manifest.json`, `index.html` and `pages/game.html` are needed.

```sh
BASELINE=/path/to/previous/game/public ROUNDS=3 node --experimental-strip-types bench/reload.mjs
BASELINE=/path/to/previous/game/public BASELINE_IDENTITY=1 ROUNDS=3 node --experimental-strip-types bench/reload.mjs
```

Each sample uses a fresh Chromium context with HTTP caching enabled. The [loopback server](bench/reloadOrigin.mjs) serves the built files and a second generation with a one-character label edit, a new UI script URL and matching integrity. Account and socket messages are fixtures. The reference engine deals the same Standard hand with seed `cold`, Overtime and Wrecking Crew. After a cold visit and an unchanged reload, the socket reconnects to the second generation. The control omits the next build's download hashes. With prefetch enabled, the benchmark waits for the background download before tapping **Refresh**. Then it taps **Keep** and verifies both the legal move and revision 1 on screen.

These are medians from three samples per row on Windows with Chromium 149, a 390 × 844 touch viewport, 3× display scale, 4× CPU slowdown, 100 ms latency, 1,000,000 bytes/s down and 200,000 bytes/s up. The gzip runs alternated order. A separate run used uncompressed JS and CSS to simulate the former CDN policy. The old build was `16779475c`. The split build used UI script `3a583dc8c543` and catalog `7745919e59bd`.

| Delivery | Cold to Keep | Same build to Keep | UI edit to Keep | JS and CSS bytes on edited reload | Keep click to revision 1 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Single script, uncompressed | 8.08 s | 1.76 s | 6.75 s | 4,134,366 | 218 ms |
| Single script, gzip | 4.19 s | 1.70 s | 3.94 s | 1,279,775 | 223 ms |
| Split, gzip | 4.03 s | 1.66 s | 3.26 s | 923,831 | 211 ms |
| Split, gzip, prefetch complete | 4.18 s | 1.66 s | 2.35 s | 0 | 229 ms |

Prefetch transferred 923,831 bytes before Refresh in a median 1.08 seconds. Reload times start at navigation. The byte totals count encoded bodies only when the browser reports a nonzero transfer size. All 36 opening hands decoded and all 12 Keep actions succeeded. The small sample cannot establish a difference in board update speed. Production networks and the Rust database path are outside this measurement.

## Resolve a browser error

For React errors, start with the first three script locations. If those
point into React's own update code, check the final two for the nearest
components with a matching script. Older clients only report the error
stack. The browser sends up to five locations and omits component names,
page text and raw stacks.

For a production trace, use the LF sources from Git in a separate directory. A Windows checkout can add carriage returns to multiline artwork strings and change the script hash.

For each browser frame, take the module hash prefix and one-based line and column from the trace. Use the browser release the player loaded. A tab can outlive a server release. Start in `game/` with that revision's locked dependencies, `media-manifest.json` and `public/rulings.json` from the matching [build](#reproduce).

```sh
node --experimental-strip-types maintenance/symbolicate.mjs HASH:LINE:COLUMN
```

For the first frame, use the values of `frame1.module`, `frame1.line` and `frame1.column` separated by colons. Pass additional frames separated by spaces to resolve a whole stack together. The [offline tool](maintenance/symbolicate.mjs) rebuilds the scripts in memory and checks each hash prefix against the final JavaScript. It accepts 12 to 64 lowercase hexadecimal characters and requires a unique match. On a mismatch, check the release and generated inputs before using any source location.

The [resolver](ui/browserMaps.ts) follows the linked script through the import rewrites to the original source token. The opening script and each optional module have their own hash. Normal builds generate no source maps. The tool writes nothing to the public site.

## Check interruptions

Follow the [responsive matrix](CHECKS.md#responsive-ui-checks) for affected interactions. Use the production browser build. Standalone table walkthroughs embed the catalog and cannot detect a missing lazy pack.

- Hold the catalog, UI script and CSS independently, check first paint and reduced motion, then fail each. Verify the refresh control appears on failure or after a 25-second wait and retains a match URL and its fragment.
- Switch languages mid-install, including from a second tab. Hold a reply until after a later switch. Keep the socket, selection, open inspector and revision. Accept the same move. Changing the log clock alone should leave the translator unchanged.
- Interrupt translated text, art and historical rules separately. When the preferred locale fails, the displayed language still needs its own rules. Retry from the same search or decision. Block the historical image index and inspect the thumbnail and full print.
- Inspect a card that has appeared only as text. Hold the original response and check that the selected thumbnail fills the same box. A sustained touch can preload that one thumbnail after 120 ms. Cancel on early release or scroll and skip the preload on data-saving connections. Avoid warming hidden cards or a whole list. Also let the original finish first and switch cards mid-request.
- Navigate away from a loading screen, cancel a hint and retry a failed script. A late response must leave the current decision and screen intact. Check an old tab across a build change and verify stale requests cannot mix releases.

## Release cleanup since build 268

These are historical comparisons, measured locally on Chromium 149. Each row compares one change with its own baseline. The benchmark excludes live CDN behavior and physical devices. Varying machine load limits comparisons between trials.

| Change and starting point | English median to Keep | Japanese median to Keep | Other observations |
| --- | ---: | ---: | --- |
| Move translated text and art to packs (`21af40c0`) | 23.32 → 11.02 s | 32.68 → 21.23 s | Five English and three Japanese runs per build. The entry shrank from 3,909,682 to 1,536,115 gzip bytes. |
| Defer optional screens, strategy and historical data (`94e9fa7c`) | 11.42 → 9.02 s | 21.82 → 12.04 s | Across 82 runs in 13 languages, every hand decoded and Keep succeeded. The new build skipped unrelated art and optional scripts. |
| Paint the opening bar (`368c6436`) | 9.24 → 9.29 s | 12.28 → 11.72 s | First content moved from 8.31 to 0.70 s in English and 8.22 to 0.41 s in Japanese. Five English and three Japanese runs per build. |
| Reuse validated dictionaries (`33900e0e1`) | 9.69 → 8.93 s | 12.46 → 11.78 s | Three runs per language and build. JS fell by 22,375 gzip bytes. Five cards decoded at 12.70 → 11.97 s in English and 15.37 → 14.55 s in Japanese. |

The detailed per-language tables, trace intervals and earlier test limitations are preserved in `git show 963b62750:game/COLD_LOAD.md`. See [the release checks](CHECKS.md) for subsequent runs.
