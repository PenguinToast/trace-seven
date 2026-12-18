# Why did Gachapon restyle the board?

When Gachapon left the rig, the Runner's hand could extend five pixels farther into the gap. On the Corp's screen, Chrome recalculated styles for **590 elements** to make that adjustment. Applying the clearance directly to the hand reduced the count to **37**, with identical board and hand positions.

## Giving the hand five pixels of clearance

React was changing `--opponent-extra` on the table, so the rest of the board inherited a value used only by the opponent's hand. We marked that write and measured its enclosing React callback in three interleaved trials per version.

| Where the clearance lives | Elements styled in the callback | Median style CPU | Median CPU for the entire callback |
|---|---:|---:|---:|
| Table | 590 | 5.10 ms | 6.21 ms |
| Opponent's hand | 37 | 0.38 ms | 1.31 ms |
| Opponent's hand, updated through React context | 37 | 0.37 ms | 1.04 ms |

Most of the saving came from limiting inheritance. With context, the board also skipped rendering on this hand-only adjustment. In a separate diagnostic we counted 17 component renders on refit, seven after the change. Each callback still required one layout. All nine trials matched on board and hand bounds before activation and again at the install prompt.

## Preparing for a hand arrival

Gachapon moves six cards from Stack to Set aside. Setting `data-preparing` on the table for this transfer triggered two unnecessary style passes, touching 212 and 244 elements. It still waits for the board to stop scrolling. Only transfers **to a hand** set that attribute to hide the arriving card until its animation takes over.

Chrome's invalidation trace also named a run-tracer selector that depended on the presence of an inline style. We tested this separately from the preparation change, leaving the clearance on the table and reversing trial order on the second pass. These counts include synchronous style updates across the entire activation.

| Change tried | Element counts in the two trials | Mean style CPU |
|---|---:|---:|
| Neither change | 1,343 · 1,343 | 12.1 ms |
| Replace the run-tracer selector | 1,304 · 1,304 | 11.3 ms |
| Skip table preparation for this transfer | 927 · 927 | 9.4 ms |
| Both | 885 · 888 | 9.1 ms |

Replacing the selector reduced the largest pass from 590 to 551 elements. Suppressing the clearance write altogether in a diagnostic replay eliminated that pass. We left the selector unchanged. With preparation conditional and clearance scoped to the hand, the full-activation count fell to 374–393. We checked through cleanup for displaced work. No style pass after the first 120 ms of the transfer touched more than 62 elements.

## What did the Corp see in these trials?

These measurements predate the [public card grid](../ui/table/MOTION.md#show-a-public-group). The following describes the baseline used for the hand-clearance comparison.

On desktop, Gachapon moves one sleeve to Set aside. [Set-aside events](../ui/table/zoneMoves.ts) produce one flight per batch, regardless of how many cards are in it. The Corp can open Set aside during the Runner’s install choice to see all six public cards.

The Price trashes four cards from the Stack. The Corp sees the first card cut. All four leave the same spot, and the [trash animation](../ui/table/trashFlight.ts) skips additional cuts from the same origin. The recap for deck losses only covers R&D.

With player details collapsed on the 390 × 844 phone, the Stack has no visible origin for The Price’s cut. Gachapon’s fallback starts 27 px from Set aside, below the 28 px minimum for a flight. Set aside and Heap still open. The Runner gets the eligible install choices immediately on both layouts.

## Reproducing the measurement

Watch from the Corp seat at 1440 × 900 with the match log and chat open. Use Steady speed and let artwork and fonts load. Activate Gachapon from a rig containing Unity and Buzzsaw. Leave the install choice open. Record from just before activation through 280 ms after both animations clear.

In GPU-accelerated Chrome on macOS, sum `elementCount` and thread CPU time from `UpdateLayoutTree` events inside JavaScript calls. An element can be counted more than once. We collected selector attribution separately. Host load varied, so the repeated counts give a firmer comparison than small timing differences.

## What stayed the same?

We measured the context variant on `b36dbe82` and checked gameplay on `db6865f2`. Subsequent changes only affect end-of-turn discards on very short mats. On desktop and phone, both players saw the same Gachapon and The Price choices, readouts and final piles as before. For The Price, we compared clients watching the same match because the game varies which anonymous sleeve leaves the fan. All sampled card positions matched. Individual screenshots showed small rasterization and selection-highlight differences.

In Chromium and WebKit, we also followed a Mutual Favor reveal into the Grip and a Rejig return from the rig. We checked both seats at 1440 × 900, 390 × 844 and 568 × 320. While the board was preparing to animate, the new card didn't flash early in the fan. No cards stayed hidden after the animation finished, after Escape or with reduced motion. Only the Runner could see the face in the fan.
