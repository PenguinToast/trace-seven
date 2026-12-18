# What delayed the public discard spread?

The original spread waited for the next frame even on a stationary desktop board. Our earlier 4–7 ms estimate charged the spread for work that also happened in the old animation. We stopped at the first update with cards, which was update 1 before and update 2 after. Across the same two updates, median CPU in those traces was 18.9 ms for both versions. This includes the rest of the turn change.

## Did the fixes help?

Forced layouts during launch fell from **seven to four** on both desktop boards. Whether you see the cards sooner depends on the board.

### Did the desktop result repeat?

Our first comparison, below, showed a small delay in appearance on ordinary boards and earlier appearance on crowded ones. We repeated the ordinary case on the final build (`381c4e4d`), alternating clients across six matched pairs of games. Averaged the two warm turns in each game before taking differences.

- All six pairs saved three synchronous layouts. CPU through the second board layer update fell by a median of 1.7 ms. Savings over the first 100 ms were less consistent (median 0.7 ms, three pairs improved).
- Chrome displayed the first cards 2.6 ms sooner in the median pair. Four of six pairs improved. First-use delivery was similar (52.2 → 51.3 ms).
- During warm card travel, every active frame interval on both clients met 16.7 ms (1,584 before, 1,661 after). Takeoff still missed the target. In the first 100 ms, late intervals went from 1/121 to 6/120. Chrome flagged fewer partial updates (11 → 8).

All six gaps lasted about 25 ms and ended with the first view of the new board. In the matched turns before the fix, Chrome delivered an additional partial frame of the old board. After the fix, five of those turns displayed the new board sooner. The cards arrived in that same frame or 8.3 ms later. Other animations already on screen could still stutter during the gap.

### Initial comparison

| Warm three-card discard | Layouts in first 100 ms | CPU through two updates | Time until Chrome displayed the cards | Moving intervals over 16.7 ms |
|---|---:|---:|---:|---:|
| Desktop | 9 → 7 | 15.4 → 14.5 ms | 35.7 → 39.0 ms | 0/563 → 0/519 |
| Crowded desktop | 9.5 → 7 | 19.4 → 17.2 ms | 53.2 → 42.7 ms | 2/558 → 2/558 |
| Portrait phone | 10.5 → 7.5 | 26.5 → 19.8 ms | 50.7 → 43.0 ms | 0/270 → 0/278 |
| Landscape phone | 7.5 → 5.5 | 19.0 → 18.2 ms | 41.2 → 38.3 ms | 0/272 → 0/286 |

These are medians and active compositor intervals from background Chrome 149 with hardware rasterization and Metal compositing on a shared M3 Max. Watched consecutive Runner turns as Corp. On desktop we repeated the same turns in reverse build order, giving four warm samples per client and scene. The crowded board had eight servers with 24 ice, five installed roots and eight cards in the rig. Phones are emulated at 390×844 and 667×320, with two warm turns per client and layout. A second set of phone trials confirmed the layout improvement but didn’t consistently show faster delivery.

This compares the original spread (`68b8ac34`) to the selected changes (`db6865f2`). Starting the clock when the game update reaches the client excludes network time. Both clients had submitted the cards by the second board layer update in every warm sample above. A cold portrait trial took 73 ms to display the first cards (50 ms before). Travel and cleanup also differ. On ordinary desktop, the worst warm interval over the whole effect was 41.7 ms during cleanup.

## Which work could we remove?

**A React commit on hidden-hand changes.** In a three-card public discard, the Corp’s saved fit for the opponent’s hand changed from eight slots to five. Every dimension was identical. The actual card count already comes from the game view. The second commit rendered the table, eight board cards, the hidden hand and decision UI. Saving capacity based on available width removed that commit. This applies when a card leaves or enters a hidden Grip, including through damage or draw.

**Measuring after inserting the effect.** Chrome’s layout stack pointed at a read of the mat’s scroll position when the interruption handler registered. Check the scroll position with the takeoff rectangle. If the board is at its scroll origin it can't clamp upwards, so skip the later read. Putting that read back added two layouts in the first 100 ms of the same desktop discard. The same handler serves discard, damage and R&D reveals.

On an already-scrolled board, take the final range after the hand starts moving. Reading it earlier on WebKit can give a larger range. Then the handler can mistake a deliberate one-pixel scroll for the browser clamping the mat.

Keep the outgoing sleeves in place through those measurements. Detaching before measuring added a synchronous layout on both the first and repeated mobile discards. Reuse the art in the held layer when the card takes off. On turn changes, check which click pips are visible before adding any lights.

When the fan size does change, update its CSS on the hand and let its slot subscribe to the new fit. The rest of the mat can stay memoized. [Gachapon gave us a clear example](gachapon.md) of a real resize that previously touched nearly every element.

## Should the spread start in the same update as the board?

We tried starting the discard immediately on a settled grid, as we already do for HQ trashes. On a crowded board it got the cards ready 3–6 ms earlier. Across ordinary and crowded boards, Chrome displayed them sooner in only four of eight warm pairs. It delayed display of the board itself in six. The paired median delay was 5.5 ms on an ordinary board and 4.0 ms on a crowded one. We kept the existing discard timing.

Reusing the ResizeObserver subscription skipped a fit callback but didn’t reduce layouts in the combined build. Moving R&D reveals and Gachapon transfers under the shared effects parent didn’t reduce style invalidation at mount or cleanup in either fixture. We left both alone.

## Short boards

Keep the tint and caption inside the mat. A single-line “Discarded” label keeps the destination and drops the origin on the narrowest mats. Pagination and reading time are unchanged. If space runs out, let the readable name overlap the card’s small rules text.

Check the return flight too. On 240 px and 241 px mats the caption cleared both panels, but a card could still cover the counters on its way back. Clip the moving cards at the seat edge on all layouts. Raising the panels also kept the counters visible, but hid the discard notice on portrait phones.

The rectangular crop needed no extra render pass. Chrome did no painting or raster work during 192 sampled frames of the cropped return on desktop and short landscape. The animated crop at the start, where the sleeve lifts out of the hand, still paints on both builds.

At 568×320 the old heading covered the Runner’s clicks and Heap count and the Corp’s credit balance. All stay visible now, including while the event notice is open. Checked actual paint order for both opponents, reduced motion, long names, four-digit balances and two-row notices across the responsive matrix. Also passed 108 live checks including natural completion and interrupting the return. During concurrent tests four input cases needed retries.

Across 3,740 matched hand states the before and after clients had identical board geometry. Covered Auto, Always and Off, HQ access and open hands. Onboarding tips interfered with six WebKit hit tests. With tips marked seen, all six matched too.

**Smallest portrait case.** At 320×480, a Russian turn prompt plus a declined-rewind reminder left 146 px of mat. To keep both balances visible, the final refinement (`381c4e4d`) shows an 83 px wide card (99 px before). Its name fits on two lines in the Chromium recording. One WebKit configuration needed three. The longest labels can cover the lower 44% of the print, mostly rules text. The illustration is still recognizable.

Passed all 384 cases around the affected height boundaries in English and 12 translations. Also checked with the condensed system font when Arial Narrow is unavailable. At mat heights of 188 px and above, the layout is identical to `db6865f2`.

## Related interaction checks

Across the full discard suite and the targeted tiny-board retests we checked 2,196 cases in 90 browser, viewport and input configurations.

- Ran first and repeated encounters from both seats on the crowded board in all 68 responsive configurations, including the ten Duo sizes. Checked first rail visibility, ice alignment, rotation and run end. One concurrent Chromium case at 385×571 timed out waiting for a run to end. It passed eight more trials there. We also tried the old build five times, without reproducing.
- During three-card damage, the second React commit rendered nine components, down from 20. The damage cue still updates. The first commit gained the context consumer (127 → 128).
- Checked sleeve handoff and privacy through damage and R&D sabotage in Chromium and WebKit. Both versions can mistake a programmatic one-pixel WebKit scroll for an automatic adjustment after the mat shrinks. Larger scrolls, taps and Escape still interrupt.
- One warm R&D reveal pair had the same five layouts on both clients. See [the reveal benchmark](../ui/table/MOTION.md#show-end-of-turn-discards) to repeat the consecutive-turn check. Tested on emulated phones.
