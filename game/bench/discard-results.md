# End-of-turn discard spread

This report records the original implementation. See [the follow-up](discard-mount.md) for the current layout, profile and correction to the CPU comparison.

## Does it meet 60 fps?

While cards were moving, **99.74%** of delivered frame intervals met 16.7 ms (99.46% before). The longest was 25 ms. Chrome flagged zero partial updates during that movement. From the turn update through cleanup, **99.63%** met the target (99.58% before). These comparisons use warmed repeats. The p95 interval for the whole transition held at 16.67 ms in both layouts on both builds.

| Warm frame delivery | Desktop before | Desktop after | Phone before | Phone after |
| --- | ---: | ---: | ---: | ---: |
| Over 16.7 ms during the whole transition | 7/1,263 | 11/1,976 | 3/1,129 | 3/1,848 |
| Over 16.7 ms while cards moved | 5/683 | 3/1,007 | 2/619 | 2/952 |
| Worst gap during movement | 41.7 ms | 25 ms | 16.701 ms | 25 ms |
| Worst gap through cleanup | 41.7 ms | 108.3 ms | 25 ms | 25 ms |

The new effect gives you longer to read without delaying your next action. That also means more frames per discard. The moving-card counts exclude the stationary pause. All counts exclude idle intervals when Chrome needed no new frame.

Chrome could composite the cards, labels and tint directly. The shared crop as a card leaves the hand still paints on the main thread.

We repeated four scene pairs in reverse order. The 108 ms desktop gap started after the overlay disappeared, with only 0.28 ms of renderer CPU in that interval. It didn’t reproduce. Neither did the slower facedown takeoffs.

**Correction to the original 4–7 ms estimate.** We counted through the first layer update containing the cards. The old flight appeared in update 1 and the spread in update 2, so only the spread was charged for two updates. With equal endpoints, desktop public-discard CPU through update 2 was 18.9 → 18.9 ms in these same traces (29.9 → 22.6 ms in reverse). The traces establish later appearance. They don’t establish 4–7 ms of additional CPU.

An eight-card public discard at 667×320 took 8.6 s across three pages at the default speed. Changing pages on a warm repeat incurred no layouts or paints. One of 253 intervals took 33 ms. The first exposure met 16.7 ms throughout both page turns.

### Setup

Headless Chrome 149 used Metal on an M3 Max with hardware compositing and rasterization verified. Each trial watched a real opponent discard the same cards at the default Steady speed with decorative art loops off. Alternated builds across both seats, desktop and emulated touch, and one and three cards. Measured 16 first exposures and 32 warm repeats in the same matches. These are offscreen compositor deliveries on a shared Mac. Treat small differences cautiously.

## Readability, privacy and input

| Check | Result |
| --- | --- |
| Responsive matrix | 544/544 scenes with legal match snapshots. Both opponent views, one and eight cards, animated and reduced motion across 68 configurations from the [responsive checks](../CHECKS.md#responsive-ui-checks), including short landscape, safe areas and every iPhone Duo layout. |
| Long names | 104/104 scenes in English and all 12 translations at 320×568 and 568×320. Every public title fit, including on the last of six pages. |
| Final flip regression check | 256/256 animated Runner discards. One, three and eight cards on all 68 layouts, plus longest titles on the two small viewports. Checked which side was visible during the turn and the position and opacity at the transition to and from the stationary print. |
| Live two-player matches | 36/36 in Chromium and WebKit at 320×568, 594×368 and 1440×900. Discard one, three or eight as either player. Inspect and reset the selection, confirm by touch or keyboard, start the next turn during the spread, and interrupt by rotating, scrolling or pressing Escape. |
| Visibility | Only confirmed Grip discards show faces and announce names. HQ discards show anonymous backs and announce the count. Checked artwork, announcements, replay exports and imports, including an open-hand replay from the Runner seat. |
| Mid-flip appearance | Sampled both engines through the turn, including either side of the edge-on frame. The sleeve covers the whole interior of the public card until the midpoint. Swapping the underlying artwork affected only the antialiased outline (within one CSS pixel of the edge). Hidden discards never mount artwork. |
| Other reveals | R&D trashing faceup and facedown, damage to Grip, single cuts and multi-card recaps passed at 1440×900 and 382×580, including Escape and natural cleanup. |

Decision buttons stay clear. On four layouts (320×568, 568×320, safe 667×320 and 812×320), the mat is only 188–225 px tall. To keep card titles legible, the caption can briefly cover resource or pile counts. The underlying controls still receive taps. These checks used emulated devices and live regions in the page. Physical phones and native screen readers were untested.

The production build, `npm run check`, append-only release-note validation and 414 targeted engine, UI and replay tests passed.

### Why wait for scrolling?

We tried starting the spread in the same update whenever no pan was active. On a scrolled 568×320 mat a turn change could still move the hand afterward. In both Chromium and WebKit that scroll canceled the 1.4 s animation in its first 17 ms. We kept the wait.

A settled live match exposed a second cause. The Runner was watching the Corp discard while scrolled to the bottom of the mat. A mutation observer keeping the hand in view corrected `scrollTop` from 314 to 315, even though the mat and pile stayed still. That one-pixel adjustment canceled three of six spreads. Skipping automatic bottom corrections of one pixel or less removed every scroll write in the same six trials. All six animations finished and landed on the pile.

With that fix, the Corp discard played to completion across all 56 mobile configurations. Eleven short-screen configurations also passed Runner discard, R&D trash and damage checks with and without deliberate scrolling. Used wheel input in Chromium and Page Up in mobile WebKit. Turn changes still made larger adjustments (including 2 px and 25 px), and the animations landed on the pile. Profiling the original 568×320 failure yielded three full playbacks with all 460 delivery intervals at or below 16.7 ms.

Skipping a small correction didn’t lose the next larger one. Drawing into mandatory discard moved the bottom by up to 159 px. All 54 layouts with a change larger than one pixel finished within one pixel of the bottom. Nine additional checks on crowded boards, including scrollable tablets, passed natural completion and scroll interruption.

On WebKit at 385×571, whether the board stayed pinned to the bottom through the turn change varied between runs. The distribution of final scroll positions was the same before and after the fix.

## Builds compared

Each after build starts with `ed780960` and adds only the discard changes. The baseline for each pair is that revision's production client (`20b70cb1`).

The initial responsive matrix used `7d94d8f0`. The localized and live input checks used `ae14cd20`, which also guards the short fallback flight when another reveal takes precedence in an open-hand replay. The last change affects how the public cards swap sides while turning.

The desktop timings, reversed controls and full flip checks used `b830baae`. The scroll fix only affects layouts with a scrollable mat. The touch measurements above use fresh before/after pairs with that fix (`2cb86797`), as do the short-landscape page test and scrolled-board check. Earlier matched results for both layouts on `b830baae` had 99.70% on-time delivery while cards moved and 99.61% through cleanup.

The videos sample real game states every 1/60 second to show pacing. The after side uses `2cb86797` in all three. For the same match before and after the scroll fix, all three layouts were pixel-identical at every sampled pose, including takeoff. Measure delivered frames separately with Chrome tracing.

## Tracing a partial frame to the flip

The first spread looked smooth at 60 fps, but on every warmed three-card phone trial Chrome reported two partial updates per card. They followed the card stagger and coincided with the instant each card turned edge-on. There was no corresponding layout, extra face paint or checkerboarding. By the last card's flip, the animated crop that lets a card lift clear of the hand had already finished.

In four warmed trials per variant, Chrome flagged 24 partially updated slots around the flips with the original spread, 24 with two 90° turns, and zero when the public face remained paintable beneath the sleeve. All three had a 16.7 ms p95 delivery interval. A partial slot can include both a reported drop and a presentation at the same timestamp, so count each slot once.

Relying on backface culling for that sleeve exposed a WebKit bug. It sometimes kept painting the sleeve past the midpoint, then popped to the art. The final spread sets the sleeve opacity to zero when the card reaches 90°. The back and front still rotate together at the same speed.
