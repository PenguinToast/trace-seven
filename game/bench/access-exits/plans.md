# When the Runner plans to access two servers

In 1,213 primary games the final Runner displayed such a plan on **326 turns**. It had a successful run at both sites on 199, logged distinct accesses at both on 162 and won on the first steal on 14. It stole at one or both planned sites on **115 turns**, including nine where it took agendas from both. Those nine came from eight different identities, none Adam.

These are ordinary decisions from the [whole-game comparisons](README.md). The pilots reached different positions and displayed plans on different turns. Use the [matched decisions](forks.md) to compare alternatives at the same position.

| Panel (games per pilot) | Pilot | Turns | Both successes | Both accesses logged | First wins | Steal here only | Steal there only | Steal at both |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Primary (1,213) | Original | 40 | 37 | 13 | 1 | 3 | 20 | 0 |
| Primary | Intermediate | 329 | 207 | 171 | 14 | 40 | 69 | 9 |
| Primary | Final | 326 | 199 | 162 | 14 | 41 | 65 | 9 |
| Two new lists (100) | Original | 1 | 1 | 0 | 0 | 0 | 1 | 0 |
| Two new lists | Final | 20 | 8 | 8 | 1 | 2 | 2 | 0 |
| New Corp list (300) | Original | 8 | 7 | 0 | 0 | 0 | 5 | 0 |
| New Corp list | Final | 52 | 26 | 17 | 2 | 8 | 11 | 0 |
| Extra Adam (506) | Original | 39 | 36 | 0 | 0 | 0 | 20 | 0 |
| Extra Adam | Final | 167 | 103 | 50 | 5 | 12 | 32 | 2 |

## What counts

Take the first movement decision **per game and turn** where the Runner chooses Continue and the displayed sequence calls for accessing the current server, then a different server. Use the first such different server as the target. Other branches of a plan may end sooner or elsewhere. This excludes a jack-out followed by a return to the same server.

Count both successes only when the current run succeeds here and a later, separate run that turn succeeds at the target. Identify each run by its starting decision. Count cards by both run identity and origin. Count a first win when a steal at the current server ends the game before another run. One turn may yield several steals at either site.

An empty Archives breach can succeed without revealing a card. The log can also omit individual accesses in an Archives batch. Steals have separate receipts, and a breach can reveal cards without counting as a successful run. The access counts require a logged card at each site.

## First two-site steal outside Adam

We took the first qualifying two-site steal in [manifest](deals.jsonl.gz) order for the final Runner on the two primary panels. We replayed the game up to the recommendation and verified each Runner action key.

On turn 19 of `exit-v1-v1-e34a64272b58de5f5195`, Chaos Theory trails Harmony Medtech 0–1. The goal is six points. She has passed the last ice on R&D with 11 credits and three clicks left. The single remote holds a card with two advancements behind two unidentified ice. Six three-point agendas remain unaccounted for. HQ and R&D each hold five cards. All three copies of Plan B are already in Archives.

The seat-based estimate at decision 304 puts an agenda at the remote over 99% of the time and at the top of R&D 50% of the time. Neither card's identity is known. Should she approach R&D or jack out?

<details>
<summary>What happened at the two servers?</summary>

She continued and stole Priority Requisition from R&D. She then ran the remote and stole a second copy of Priority Requisition, winning 6–1. The receipts identify different runs and card origins despite the identical titles.

</details>

## When the second attack was a fallback

We also took the first final-pilot turn in the primary panels with a steal here, no immediate win and no logged access at the next server. On turn 13 of `exit-v1-v1-470926a6a1089ef52725`, Chaos Theory has one credit and two clicks at an unidentified card with one advancement. At decision 168 the displayed plan says to access the remote, gain a credit and try R&D through Hortum.

<details>
<summary>Why did she stop after one server?</summary>

She stole Armored Servers, went from two points to four and took four credits from Magnum Opus. An R&D run was legal on either remaining click. The chance of an agenda on top barely changed, from 22.1% to 22.2%, and the planner had priced breaking Hortum at two credits.

The decision tree explains the apparent miss. All four possible agenda outcomes, including Armored Servers, ended the proposed sequence at the remote. Only the no-steal branch, with 18.2% of the forecast probability, called for an R&D run. The text shows the branch with the most visits. Here the actual reveal made the extra visit unnecessary under the plan. Chaos Theory won on turn 18.

We checked the decision tree against the recorded itinerary and the later menus. To see those branches in a replay, inspect `found.replies` and `found.probabilities` in [chooseItinerary](../../ai/runner/itinerary.ts) at decision 168. The reply labels are four occurrences of `finish` and one of `credit`.

</details>

## Reboot example

Turn 3 of `exit-v1-reboot-v1-bonus-archer-bonus-apex-2`. At decision 39 Apex trails 0–1. Corroder has cleared Ice Wall. The unadvanced card in the remote is unknown. There are four credits and two clicks left. Almenara guards R&D. The Runner trashed a card there on the preceding turn and has no information about the next card. It can approach the remote or jack out.

<details>
<summary>Which cards did it see?</summary>

The final pilot chose to approach and proposed running R&D next. Apex stole Project Atlas, paid one credit to break Almenara and stole Oaktown Renovation. It ran R&D again, paid one more credit and stole Adaptive Netbranes. It earned six points that turn and won 8–1 on turn 4. The displayed plan covered the first two runs. The third was a later decision.

</details>

## Reproduce

From `game/`, run `python3 -B bench/access-exits/plans.py` to summarize the [qualifying turns](plans.jsonl.gz). Each row includes the decision, proposed sequence, run identifiers, card origins and receipts. To extract them from full match logs, pipe the JSONL output of [play.mjs](../access-pairs/play.mjs) into the same script with `--arm B`, `--arm Release` or `--arm Final` for the original, intermediate or revised Runner.
