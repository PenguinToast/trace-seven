# Does the browser make the same plays?

The AI module served by the local game chose the same action as the source policy on **459 of 459 decisions**. Every bot score, plan, reason and memory update matched. This included 52 decisions with at least two server visits in the selected plan and 32 with one visit.

| Input | Decisions | Plans with 2+ visits |
|---|---:|---:|
| [Paired accesses](../../tests/ai/accessPairs.test.ts) | 106 | 32 |
| [Tagged access](../../tests/ai/taggedAccess.test.ts) | 6 | 0 |
| [Consecutive runs](../../tests/ai/runSequence.test.ts) | 107 | 20 |
| Reboot Skirmish, both seats | 240 | 0 |

## How we compared decisions

We recorded the acting seat’s view, prior memory, opponent list and variation roll at each call to `decide` during the 16 tactical tests and one complete Hard Skirmish. The match used seed `served-access-reboot-precon-15-reboot-precon-7-0`. Engineering the Future made 112 decisions and Exile made 128. To replay the match from `game/`, run

```sh
REBOOT=1 CORP=reboot-precon-15 RUNNER=reboot-precon-7 ./with-bun bun bench/historicalSkirmish.ts 1 served-access
```

We replayed the recorded inputs in Node 25.6.1 and in a fresh Chromium 149.0.7827.55 profile. Chromium loaded the built module and its dependencies from the game on port 4310. We compared the JSON results of `decide`, the updated memory and the hint from `recommend(view)`. Chromium matched Node in every field. Bun 1.4.4 differed only in one hint score, by 1.78 × 10⁻¹⁵, with the same suggested move. The comparison covers these inputs and gives no estimate of match strength.

## Local build of the access policy

After `npm run build` and a server restart, `/healthz` returned `ok`. The WebSocket greeting matched the engine ID from the build and included **The cost of access**. The browser build ID matched the local page. The script, stylesheet, AI module and all 12 language packs matched the built files byte for byte at their hashed URLs.

- Engine `last-address/4-f2528c3a7033fbb7a3e56e37314f0e72`
- Browser build `02267a495d865983ad1533ecd85803a29439b672bbfa10b899787a6faab7f0b0`
- AI module SHA-256 `f151719af1957b6e2f2e76fe335532dfe2dae1fc1fd3239e4c2b2fb07d3cfbbf`

The table compares the emitted `packs/ai.js` with the preceding local build, using Node’s `zlib` to compress each file separately. Sizes exclude shared dependencies.

| Bytes | Previous | Updated | Change |
|---|---:|---:|---:|
| Uncompressed | 765,396 | 785,929 | +20,533 |
| gzip level 9 | 273,466 | 281,163 | +7,697 |
| Brotli quality 6 | 245,511 | 252,718 | +7,207 |

## Hosted Corp installs · December 20, 2026

Recording Iris Capital’s opening play exposed a separate problem. The recorder treated a host as a server and could reject the install. After the fix, the built browser AI again matched the 459 recorded decisions. That browser build was `bfd50338313c787f0c88f8ea6fb91d8e5b099bcd67a7ef7feeaa21daedd015c2`. A concurrent AI edit changed the server version at restart, so we checked this build’s browser assets and exercised the recording fix on disposable servers.

We used the [shared Playwright runner](../../tests/audit/responsive.mjs), two signed-in test accounts and seed `multirun-proof-v1-bonus-iris-bonus-adam-0` from the [saved deals](../sequences/deals.jsonl.gz). At decision 4, the Corp selected CDO Portfolio in HQ and installed it on Consolidation. The Runner still saw a facedown card. After the Runner conceded, we checked the host in the replay caption, slider description and Moves list. We selected the host’s name to highlight it on the board, stepped back and forward, switched perspectives, and opened and dismissed the full log. The Runner’s caption and slider kept the installed card’s name private.

These interactions worked in **all 80 emulations** in the [responsive checks](../../CHECKS.md#responsive-ui-checks). Each used English with the right hand and German with the left. Coverage included all ten iPhone Duo sizes, short landscape phones, both hinge orientations, safe areas and both mixed-input profiles. We resized flat touch layouts with the picker or Moves list open, and checked the chosen side at 660×660 and 660×659. The touch-primary hover test passed on retry after moving the mouse onto the card.

We also delayed the install until decision 124, with 12 servers on the board. The source and the host option were visible together at 594×368, 600×600 and 951×585 in both Chromium and WebKit. In the German 600×600 Chromium case the replay check timed out. A screenshot confirmed the caption, but we did not finish navigating that longer replay.

The German **Spielzüge** label exceeded its button border by up to six CSS pixels at 720×540, 768×1024 and 1180×820 in both browsers, at 844×390 with safe areas in Chromium, and in the longer 594×368 replay. We checked the screenshots and label bounds and tapped the button in those layouts. The text stayed legible and the list opened. Physical devices were not tested.
