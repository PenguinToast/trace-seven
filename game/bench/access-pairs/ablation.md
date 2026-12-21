# Does looking past a reveal help over a whole game?

**Exploratory.** We chose this comparison after seeing the first results of the [paired match study](matches.md). We reused its 343 NetrunnerDB deals, 870 Reboot deals and 506 extra Adam shuffles. We omitted the secondary panel of re-paired historical decks and did no further tuning.

The **control** is the updated Runner with one search option removed. It cannot plan different follow-ups for the possible outcomes of an uncertain breach or a first-success reveal. It retains the new access prices, safety checks and other policy changes. It can still plan through a predictable breach or choose a second run after seeing the result. Comparing the control with the original Runner measures those other changes together. Comparing the full Runner with the control isolates the added search option, including how it spends the limited search budget.

Unlike the [movement experiments](forks.md), each pilot plays the entire game. All three receive the same starting deal, engine, Hard Corp and turn-by-turn seat information until they choose differently.

## Wins and losses

**Planning through uncertain reveals recovered some wins lost by the other changes.** The full Runner still finished two wins behind the original in NetrunnerDB and one behind in Reboot. All 1,719 control games finished.

| Panel | Deals | Original wins | Control wins | Full wins | Control → full gained / lost | Change in percentage points (95% interval) |
|---|---:|---:|---:|---:|---:|---:|
| NetrunnerDB | 343 | 146 | 143 | 144 | 5 / 4 | +0.29 (−1.69 to +2.35) |
| Reboot | 870 | 408 | 404 | 407 | 18 / 15 | +0.34 (−1.00 to +1.72) |
| Extra Adam | 506 | 291 | 286 | 295 | 11 / 2 | +1.78 (+0.45 to +3.50) |
| All Adam, overlapping | 575 | 328 | 321 | 329 | 13 / 5 | +1.39 (−0.06 to +3.07) |

The last row combines the extra shuffles with 69 Reboot deals. The full Runner gained nine wins over the control in the extra Adam sample but lost one in those 69 games. Across all Adam games, the full Runner won just one more than the original. These descriptive [paired score intervals](../nrdbHoldout.py) do not account for choosing this comparison after seeing the main results.

## Attacks

The counts show original → control → full. A later steal is on a run started after another run in the same turn.

| Panel | Control and full traces differ | Jack-outs | Accesses | Steals | Later steals |
|---|---:|---:|---:|---:|---:|
| NetrunnerDB | 45 | 117 → 147 → 117 | 4,136 → 4,160 → 4,180 | 833 → 834 → 835 | 205 → 203 → 212 |
| Reboot | 166 | 151 → 282 → 242 | 12,357 → 12,402 → 12,477 | 2,541 → 2,524 → 2,532 | 795 → 804 → 836 |
| Extra Adam | 91 | 183 → 242 → 193 | 8,457 → 8,377 → 8,504 | 1,629 → 1,616 → 1,631 | 236 → 233 → 254 |

Adding the search option reduced jack-outs in every panel. Reboot still had 91 more jack-outs than with the original Runner. Its 32 extra steals on later runs relative to the control came with 24 fewer elsewhere. Counting only later steals would overstate the benefit.

## Two Adam turns

In `access-adam-v1-bonus-sizzler-bonus-adam-17`, the control ran the remote first and stopped at the ice. The full Runner opened turn 14 with Archives, installed Mimic and took Project Beale from the remote. It won on turn 19. The control lost on turn 17.

In `access-adam-v1-reboot-precon-18-reboot-precon-14-17`, both pilots saw Sweeps Week and Pup in HQ on turn 3. The full Runner spent a click and two credits trashing Jackson Howard beforehand. The control also installed Public Sympathy that turn. It won on turn 13. The full Runner lost on turn 14.

These examples show what changed on the first differing turn. Later choices and random outcomes can also account for the final result.

## Reproduce

From the repository root, summarize the [control outcomes and trace hashes](ablation.csv.gz) alongside the [original and updated games](results.csv.gz).

```sh
python3 -B game/bench/access-pairs/ablation.py
```

To replay, prepare the three pilot directories as in [the movement experiments](forks.md#reproduce). Then run

```sh
python3 -B game/bench/access-pairs/ablation.py --base "$study/before" --control "$study/control"
```

Append `--seed SEED` to check one deal. The replay checks every recorded field except CPU time. The [common counter](verify.py) hashes the Runner's chosen action keys, runs, steals, access receipts and looks at R&D. Access counts refer to logged individual receipts. A batch of cards in Archives need not produce one receipt per physical card.
