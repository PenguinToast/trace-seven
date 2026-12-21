# Playing the revised Runner with both seats updated

The [exit study](README.md) tests Runner changes against a fixed engine and Hard Corp. After the Runner was frozen, revision `2e3dfd035` changed how hosted Corp installs and replay receipts are represented. We compared the experimental combination with the local game at `4fc6c32d4`, using its engine and both Hard pilots.

**All 23 pairs matched on every submitted choice, both event streams and the outcome.** The table counts each deal once.

| Sample | Deals | Choices | Corp events | Runner events | Runner wins |
|---|---:|---:|---:|---:|---:|
| `nrdb` | 4 | 1,002 | 1,128 | 1,145 | 2 |
| `oldr` | 4 | 892 | 1,134 | 1,161 | 3 |
| `new` | 4 | 1,114 | 1,471 | 1,495 | 3 |
| `reboot` | 4 | 1,137 | 1,547 | 1,570 | 3 |
| `adam` | 4 | 1,469 | 1,963 | 1,982 | 3 |
| Three additional deals | 3 | 452 | 670 | 687 | 2 |
| **Total** | 23 | 6,066 | 7,913 | 8,040 | 16 |

In both versions, a card was hosted on Iris Capital’s Consolidation. Neither Full Immersion RecStudio nor Awakening Center had a hosted card at any observed decision. The latter two deals check those deck lists but do not verify play on those hosts.

## How to repeat the check

Within each of the five panels in the [deal manifest](deals.jsonl.gz), we took zero-based rows `floor(j * (N - 1) / 3)` for `j = 0, 1, 2, 3`, where `N` is the panel size. We then appended the first deal in manifest order for each of the following Corp cards. We chose the rule before looking at the outcomes. None of the three additions duplicated a selected deal.

| Corp card | Seed |
|---|---|
| Iris Capital | `exit-v1-reboot-v1-bonus-iris-bonus-adam-0` |
| Full Immersion RecStudio | `exit-test-v1-c2fc22e603e8404a2cfa` |
| Awakening Center | `exit-v1-v1-986979dba80c935b690f` |

SHA-256 of the original lines in that selection order is `4910bfcb9d6e02c76d4871191e392d592953087e1eac9d815e023df8ca5eb2ad`.

Use the [earlier replay comparison](../access-pairs/deployed.md#repeat-the-comparison) on these 23 deals. The study engine and Corp use `970b84768` with the updated `engine/projection.ts`. For the Runner in those games, take `bf6001b2e` and copy in the two `ai/reply*.ts` files and the revised `ai/runner/{breachGoals,exitComparison,itinerary,runSequence}.ts` from `4fc6c32d4`. The frozen version of `exitComparison.ts` differs from that copy only in a TypeScript annotation. Use the unmodified `4fc6c32d4` for both pilots and the engine in the second game of each pair.

Each submitted choice includes the acting seat, turn, phase, key, kind and label. After each choice we compared the ordered JSON events for both seats. At game end we compared the winner, ending condition, turns, decision count, scores, stack size and tags. This local check covers the selected deals only. It does not test save restoration, the production service or every way to install on a host.

## Separate check of the Cell Portal repair

In the [first study](../access-pairs/matches.md), `access-cross-v1-00e5ef5e0014fa3c0ea5` stalled. We replayed it with the original Runner and the frozen Runner from the exit study. They made the same 4,000 choices before the limit and remained on turn 25. At repeated opportunities to jack out of HQ the Corp still had five credits while the Runner’s balance kept growing. The extra credit each time prevented the old check from recognizing a loop.

With the repair at `af0941e01`, the first different choice was decision 411 (zero-based). The Runner jacked out after seeing its balance rise from one credit to two and then three while the Corp’s stayed at five. **The Runner won 9–3 on turn 29 after 612 choices.** Changing the Runner alone against the study engine and Corp produced the same choices, event histories and result as using the repaired game for both seats.

The only changed entries in the compiled card hints were `cell_portal` and `reboot_cell_portal`. Only the check for repeated optional decisions reads the new hint. To check the effect on the exit study, we selected every registration with either print in the Corp list. All four had the historical print. The frozen Runner, repaired Runner on the study engine and fully updated game matched on **1,071 choices, 1,310 Corp events, 1,349 Runner events and all four Runner wins**. Two games offered a Cell Portal jack-out. This comparison did not exercise the Reboot print.

We made this repair after the exit policy and comparison were frozen. We kept the stalled pair and the reported results of both studies unchanged. To repeat the check, use [prepare.sh](prepare.sh) for the frozen pilots and the study engine. Filter the [exit manifest](deals.jsonl.gz) by the two prints above and add the stalled seed from the [first manifest](../access-pairs/deals.jsonl.gz). Keep the 4,000-decision limit and record an unfinished game if it is reached.

## Separate check of the repeated access repair

In `exit-test-v1-bf11f79430e0b4c8a1c1` the Corp trashed Ganked! to force an encounter with Drafter, which installed Ganked! again in the same remote. Each installation gave the card a fresh handle and added one access to the breach. With the original or frozen Runner, the choices and events were identical up to the 4,000-decision limit. On turn 7 the Corp selected Drafter 548 times in one run.

With the repair at `1184ad741`, the Corp recognizes the same optional choice when the source returns to the root and the remaining accesses and other resources have not changed. It chose Drafter at decisions 167 and 174, declined at 181 (the first difference), then chose Drafter again on turn 10. **The Corp won 7–2 on turn 12 after 292 choices.** Updating only the Corp with the fixed engine and frozen Runner gave the same choices, events and outcome as updating both pilots and the engine.

For this check we selected every confirmation deal with Ganked! (28), Space Camp (8) or Award Bait (2). The latter two can offer the Corp a choice of ice to advance during access. In the **37 previously completed games**, every submitted choice (10,718), both event streams and the full outcome matched between the frozen experiment and the repaired game. In the earlier study we checked the access records for these three designs in both arms of all 27 matching deals. Only Space Camp was accessed repeatedly within one run, and only in Archives, where it was not installed. We did not rerun those earlier games.

This is a check of the repeated-decision safeguard. The unfinished pair stays in the records, and the frozen comparisons are unchanged. To repeat the check with the same three designs, filter the [confirmation manifest](deals.jsonl.gz) for `ganked`, `space_camp` or `award_bait` in the Corp list and use the same engine, pilot and comparison procedure as above.
