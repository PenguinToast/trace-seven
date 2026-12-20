# Playing unfamiliar decks

For the separate offline, two-sided neural player, see [Training and evaluating a neural pilot](bench/neural/README.md). Skirmish and hints still use Architect.

Architect combines short tactical searches, estimates based on public card effects and deck composition, and a small learned model for the Runner. A bot knows its own starting deck and gets the legal actions and observations available to its seat. For fixed **Hard Skirmish** the server also supplies the opposing starting list as card counts, including custom decks. This separate input never enters a human hint, seat projection or observation history. Neither pilot gets hidden hand contents, facedown identities, the seed or shuffled order. Rewinds restore earlier observations and leave registered counts unchanged.

## Reboot through New Normal

For the replay study of uncontested scores and the paired deck tests, see [Could the Runner have stolen it?](bench/uncontested-remotes.md).

Before advancing an ambush on Hard, the Corp asks whether it would put any plausible agenda in that server and leave it with that many counters. [Would the Corp put the winning agenda here?](bench/credible-scores.md) explains that decision, its limits and what still ended games when both new pilots played.

[Should I spend four credits for one card?](bench/funding-the-steal.md) explains how the Runner weighs a blind run. For the previous paired Reboot and historical NetrunnerDB results, see [Budgeting a complete run](bench/layered-runs.md). [Scoring windows and Adam](bench/score-windows.md) describes the previous Runner at `d638f2594`. [Planning against unrezzed ice](bench/ice-horizon.md) covers breaker preparation and probing for a paid rez at `426e370d3`. The [previous Runner comparison](bench/runner-reevaluation.md) explains the spending and access changes at `53a0856f4`. The earlier two-seat benchmark below uses the Runner at `8fce942e2`.

Skirmish and hints use the active [Reboot](REBOOT.md) print for the cost, strength, abilities, agenda value and deck counts. A patch with the same rule can reuse its public estimates. An explicit replacement doesn't inherit an outdated estimate. Added facts about shared cards are also available to the other formats. The opponent model counts each seen reverse as its registered front and doesn't subtract pieces created outside the deck. No search gets the order of an unseen pile.

Examples of decisions that now depend on the effects in play include spending a discount only once across a pair of drawn breakers, using a bonus install before its window closes, paying for a run before counting access income, and banking enough to advance or rez while spending restricted credits only on eligible costs. A score trigger can supply lethal damage with the revised multiplier. A grouped search can choose its second target based on what the first pick enables. Tactics handle many individual prompts. Expensive or disruptive effects can still be misvalued, particularly after several runs, optional triggers or changes in board state.

### Planning several runs this turn

The Hard Skirmish Runner can value a run for what it makes possible later in the turn. It might leave after the outermost ice, spend the click it earned there to draw, then attack another server. The first move must work across the modeled Corp replies. The Runner can choose the destination of the next run after it sees what the Corp rezzes and how much the Corp spends.

[When should the Runner jack out and run again?](bench/run-sequences.md) walks through two decisions, explains how to add a new effect and links to paired tests on unfamiliar decks. This search covers up to three visits this turn. The longer-range preparation below can still start saving or digging several turns before that.

### Planning a run across turns

For a layered server, [routeHorizon](ai/runner/routeHorizon.ts) compares preparing the rig and bank now with digging for one or two complementary tools. [routeOdds](ai/runner/runs.ts) uses the same passage estimate as the live run evaluator. It shares the Corp's rez budget and the Runner's remaining clicks, grip, credits and limited breaks across the encounters and the steal. It can make sense to prepare for an empty remote, deny an imminent score, or try to win from a central. The additional forecast uses the registered Corp list in Hard Skirmish. It is a bounded estimate and can miss routes.

An installed program can gain counters, weaken its host or require a choice of strength. The [install projection](ai/runner/installEffects.ts) prices the choice when the install happens. One physical breaker has one setting across the whole run. The quick checks for winning runs, effect search and longer rig plans share this projection. When the game asks for a target or payment, the Runner follows the plan if the choice is still legal. Whole-run quotes also assign run-start strength, combine limited breaks with clicks on a single layer and budget for beating fixed traces, including any income the Corp could collect on the way in.

A protected card that sits unscored suggests the Corp is waiting for something. The [scoring forecast](ai/runner/scoreWindow.ts) remembers the public Corp balance from earlier Runner turns. If the Corp could have scored a candidate agenda and passed, the Runner discounts it. If a credit shortage explains the delay, it remains a threat when the Corp recovers. Leaving a card without ice is weaker evidence when the Corp may have no way to protect it.

To add an effect, describe the restriction or payoff in the rules and expose a seat-visible value on any declaration menu. A breaker can specify a target rule, allowed ice types or a marked bypass. A complete subroutine may carry `safeToFire` and an immediate `runnerGain`. Leave unclassified or harmful rows unmarked. A planned play or activation can pass a server or search title to the resolving [choice](ai/intent.ts). The physical source must match and the target must still be offered. Subsequent actions are ranked again from the current seat's observations. See the [limits and regression cases](bench/layered-runs.md#what-the-planner-can-infer).

### Coverage and checks

From `game/`, run the following.

```sh
./with-bun bun bench/rebootMetadata.ts > /tmp/reboot-effects.jsonl
for level in 0 1 2; do
  REBOOT=1 LEVEL=$level GRADES=1 ./with-bun bun --smol bench/architectPool.ts
done
```

The [inventory](bench/rebootMetadata.ts) checks 350 shared prints, 365 patches with unchanged text, 136 patches with different text (including deck limits), 120 new deck-eligible designs and 14 additional faces. The last group has 13 reverses and one outside-deck upgrade. It reports overlapping sources of information, including 165 ice previews and 63 breaker profiles. Four designs need only printed values or deckbuilding rules (Sunny, The Professor, Custom Biotics and Vanity Project). The shared goal in Harmony Medtech comes from the seat's live score target. The inventory checks for missing inputs and lost inherited fields. An effect can still be incomplete or have the wrong weight.

The [midgame probe](bench/architectPool.ts) used 63 identities and directed 908 opening plays at each difficulty. It directed a visit to the new server and a rez where applicable, then let both pilots resolve the remaining decisions. Easy, Regular and Hard completed 18,043, 18,805 and 19,067 decisions respectively with no failures. Hard also completed 39,808 decisions across 2,014 Unlimited positions. These tests check reachability, legal choices and termination in the supplied positions. They can't tell how often the bots would choose that first play.

### Paired Hard matches

B is the previous pilot at `9d6626659`. Each shuffle uses the same rules, registered deck order and action menus across both old seats, each replacement alone and both replacements together. Set `BASELINE` to the absolute path of the earlier `game/ai.ts`. Use `TRACE` with a printed seed to inspect a match.

```sh
REBOOT=1 BASELINE="$B" ./with-bun bun bench/historicalSkirmish.ts 4 reboot-native
REBOOT=1 DECKS=bench/rebootExpansion.json PLAYS=1 BASELINE="$B" ./with-bun bun bench/historicalSkirmish.ts 4 reboot-extra
```

The first test crossed all 25 community preconstructed decks and [four former Trace Seven presets](bench/rebootFixtures.json) (15 Corps × 14 Runners). The benchmark keeps the original deck IDs and card order for those four so the seeds still reproduce the same deals. The four are no longer in the game library. These are fresh shuffles of previously tested lists. They include only eight of the 120 new designs. The second crossed [18 custom decks](bench/rebootExpansion.json) built after freezing the pilots to cover all 120 designs (8 Corps × 10 Runners). These lists emphasize card coverage. Neither sample represents the distribution of decks in competition. Each pair played four shuffles. The [paired 95% intervals](bench/nrdbHoldout.py) describe uncertainty for these deals, in percentage points. Four shuffles per matchup are too few to rank individual pairings.

| Lists | Seat changed | Fixed opponent | Wins before → after | Gained / lost | Difference in win rate (95% interval) |
| --- | --- | --- | ---: | ---: | ---: |
| Presets, 840 deals | Runner | B | 209 → 310 | 175 / 74 | +12.02 (+8.43 to +15.64) |
| Presets | Runner | Updated | 205 → 289 | 152 / 68 | +10.00 (+6.61 to +13.43) |
| Presets | Corp | B | 631 → 635 | 57 / 53 | +0.48 (−2.00 to +2.96) |
| Presets | Corp | Updated | 530 → 551 | 85 / 64 | +2.50 (−0.35 to +5.38) |
| Custom, 320 deals | Runner | B | 105 → 156 | 90 / 39 | +15.94 (+9.14 to +22.65) |
| Custom | Runner | Updated | 87 → 142 | 96 / 41 | +17.19 (+10.19 to +24.06) |
| Custom | Corp | B | 215 → 233 | 60 / 42 | +5.62 (−0.57 to +11.82) |
| Custom | Corp | Updated | 164 → 178 | 64 / 50 | +4.38 (−2.18 to +10.92) |

All 4,640 games finished. Against B, Runner flatlines fell from 59 to 34 on the presets and from 33 to 20 on the custom lists. Thirteen of 14 preset Runners gained wins. Siphon MaxX lost one. Classic RP held at 52/56 against B and fell from 46 to 42 against the updated Runner. News Cycle gained one against B. These results support improved Runner play. The Corp intervals include zero.

On the custom lists, each pilot played its seat in 640 games counting both versions of its opponent. The new Corp voluntarily played all 59 new non-identity Corp designs, up from 53. The new Runner played all 53, up from 46. All eight new identities were represented. This count uses offered actions of kind `play`, so a card fetched or installed during another effect needn't count. It establishes use at least once, without establishing good timing, full ability coverage or the value of any individual change.

As a check on shared effects in Unlimited, take the first 40 deals per `corpTag` from the [earlier NetrunnerDB panel](bench/nrdbAttrition.py), in file order, with the same panel hash below. Prefix each seed with `reboot-transfer-1-` and play all four combinations using `bench/nrdbTour.ts play`. All 960 games finished. Against B, Corp wins rose from 174 to 177 of 240 (+1.25 points, −2.33 to +5.00). Runner wins stayed at 66 (0, −4.68 to +4.68), including a rise from 14 to 15 of 40 against Potential Unleashed. These shuffles were fresh. The decks were seen in earlier work. Neither seat showed a clear change.

### Decisions visible in replays

On turn 14 of `reboot-native-reboot-nbn-reboot-precon-5-1`, the Corp used a click to dig with 15 credits. Smear Campaign was among the draws that made a score possible. After drawing it, the Corp installed it, played two copies of Biotic Labor, advanced three times and scored the agenda. It had four credits left before the score effect. The actual move order differed from the initial forecast.

On turn 16 of `reboot-extra-bonus-sizzler-bonus-noise-1`, two copies of CommunaLink Rollout in the **Corp's** score area raised the Runner's hand limit from five to seven. Noise chose Lab Rat for its income. The initial penalty would leave room for two cards. The Corp went on to win on points. The [rig tests](tests/ai/rebootRig.test.ts) also exercise rejection with a low hand limit and acceptance with a Brain Cage. Neither condition depends on a specific partner for Lab Rat.

### Card choices and privacy

Keyhole's private inspection lists the titles the Runner may choose, without physical card identifiers that could track a later hidden install. Only the deciding seat gets those titles. Multiple delayed effects from the same physical copy after a run receive distinct keys based on their persisted creation order. Single effects keep their original keys.

The changed inspection and ordering interactions passed all 80 [responsive profiles](CHECKS.md#responsive-ui-checks) in Chromium and WebKit, including short landscape phones and iPhone Duo layouts. The isolated table harness exercised inspection, selection, duplicate titles, both hands, touch, keyboard and pointer, with 60 rotations or fold transitions. Keyhole had another 48 compact portrait and landscape checks in 12 languages. Refragmenter had 240 walkthroughs with one or two installed copies, including reversing the effects, submitting their order and resolving an individual effect. The affected decisions in a Sonia match survived save and restore with identical keys. These checks didn't exercise physical devices, screen readers or a networked match.

## Finding combinations in Hard Skirmish

The pilot grades the legal menu, then [searches](ai/search.ts) for a better sequence. A move has a precondition, a change to the small projected state, an optional physical source that can be spent once, and an optional live offer. Only a live offer can start the sequence. Later moves can become affordable along the way. The search merges states with the same balances, timing and spent copies, and visits at most 256 states and eight steps per search. It stores no game-engine snapshot. Offline reviews show a forecast when the search changes the move or supplies a search target. The pilot commits one decision and evaluates the actual board again.

- Both sides use [resource effects](ai/resources.ts). The [Corp](ai/corp/discovery.ts) can use the same [agenda steps](ai/corp/scoreSteps.ts) to get points or to trigger tags or damage before another attack. Spending a counter that forbids basic advancement changes which later actions are possible. It can keep an agenda in HQ and bank for a fast score next turn. A rez on the scoring server can reduce the requirement. Both goals can now use [tag steps](ai/corp/tagSteps.ts), including stored powers, required tags and a limited trace budget. The scorer considers extra points from overadvancing and whether a temporary tag leaves time for a payoff. The attack search can forfeit an agenda to replay another score trigger, losing the sacrificed card's benefits.
- The [Runner](ai/runner/discovery.ts) tests setups against the existing run and steal estimates. The rig, memory, grip, money and remaining clicks after setup must support the attack. It also looks for a way to clear dangerous tags when basic income alone is too slow. It distinguishes known points from a promising unrevealed remote or a blocked multiaccess route. [Stack recovery](ai/runner/recycle.ts) can combine a shuffle event with a return from the heap or a replay ability and the [same funding steps](ai/runner/setup.ts) used to prepare a run.
- [Drawing or searching](ai/dig.ts) uses the same goals. Subtract accounted-for cards from the starting list, then test which remaining prints unlock a continuation **after paying for the draw**. If the count doesn't reconcile, skip this estimate. A viable sequence must consume each missing copy, including any duplicates already held. [Hand probabilities](ai/drawOdds.ts) account for repeated titles, overlapping ways to succeed and known R&D positions. Each unordered hand sampled without replacement earns the value of its best usable line once. The miss estimate accounts for hand overflow. Two searches can compose when both targets fit their respective filters and both costs and charges are available. Only the first target is kept in private seat memory, and only the matching legal prompt can use it. A speculative draw awards no agenda points.
- [Funding ice](ai/corp/fundedDefense.ts) compares current offers against the cost of useful stops inside the attacked server and on a scoring remote. It considers the Runner's ways through, non-credit rez costs, and when an income payment arrives. No combination of cards in the decklist is required.

New cards can join existing searches by exposing [single-card facts](engine/cards/README.md#planning-effects). Coverage depends on which effects we model. Tactical rules still handle unmodeled costs, variable targets, complex choices and longer strategies. A forecast can fail if a later prompt picks a different target, a hidden card interrupts the play or the Runner disrupts the next turn. The pilot compares up to three draw offers, a repeat of a basic draw, two search sources and their feasible pairs. Per draw it probes up to eight single titles, 16 pairs and eight triples. It prioritizes likely combinations and treats unexplored hands as misses. The odds are exact for the combinations it found. The forecast allows for two consecutive basic draws but can stop after the first. It doesn't evaluate a general tree of future draws and searches. The action values used alongside those probabilities are heuristics. The Runner limits the number of route estimates, and projected plays may use printed costs until the live menu prices them.

### Why the Runner lost to the Potential Unleashed grinder

At `21af40c0` the Runner lost 38 of 44 studied games against the classic grinder. It finished 35 of those losses with an empty stack, including 28 flatlines. The extra card lost per instance of net damage makes many cheap runs expensive over time. An empty stack also makes grip costs for steals hard to meet. Three paired replays of `effects-pu-1` illustrate different ways to lose.

- Against Fisk in round two, changing only the Corp's turn-one Melange install to a credit restored a Runner win by exhaustion on turn 18. With the install, Dirty Laundry switched from HQ to R&D. Later the Runner spent six cards using Faust against Komainu and flatlined at six points.
- Against Kit in round zero, changing only the Corp's turn-13 Melange activation to Celebrity Gift restored a Runner win on points the next turn. In the losing game Snare! was waiting on R&D at the last click. The Runner policies had made the same decisions on the common prefix.
- With Hayley in round three, changing only the Runner's turn-21 Technical Writer cash-out to a draw restored a win with nine points on turn 25. Forcing the cash-out on the earlier Runner against the same Corp produced a 6–8 loss. The alternative plan got Film Critic into play. Without it, the Runner later couldn't pay the grip cost on Obokata Protocol.

These substitutions use hindsight to diagnose the decisions. The bot can't tell which unobserved card is on top. The [new risk estimate](ai/runner/grinder.ts) uses unlocated damaging copies, the number of cards accessed, known prizes, credit and grip costs, repeat damage through ice and available recovery clicks. It rewards cheap fresh accesses before defenses go up. An available agenda host changes the costs of taking a prize. Mandatory damage on access still applies. Occupied, facedown or suppressed hosts offer no protection. The strategy is available to other identities with damaging access effects.

With the Corp fixed at `21af40c0`, these are Runner results on the classic grinder. Run `CLASSICS=only CORP=pu-grinder CORP_PILOT="$B" RUNNER_PILOT="$P" ./with-bun bun bench/historicalSkirmish.ts 5 grinder-confirm-3` once per Runner pilot P. Use `4 effects-pu-1` for the diagnostic.

| Classic deals | Runner wins | Runner wins on points | Flatlines | Runner losses with empty stack |
| --- | ---: | ---: | ---: | ---: |
| 44 reused | 6 → 5 | 4 → 4 | 31 → 24 | 35 → 35 |
| 55 fresh | 9 → 15 | 4 → 9 | 32 → 25 | 36 → 34 |

The fresh comparison changed 13 losses to wins and seven wins to losses. The pilot still lost most games. Surviving a run and taking an agenda can compete for the same window. The revised Hayley played Levy on turn ten with five cards in hand, eight in the stack and three clicks left. The Corp scored Obokata next turn. Forcing just a run on the advanced remote first let her find a breaker, host the agenda for three points and reset the stack a turn later. She still flatlined on turn 22. The pilot estimated a 99.7% chance of an agenda, but the unseen ice might have been Komainu with an active House of Knives. That flatline risk left the run rated 1.92 against 16.1 for recovery. The setup search skips routes behind unrezzed ice. This can leave a real scoring window uncontested even when the pilot identifies the prize.

### Independent damage and comparison decks

Run the [archive preparation](#replaying-the-public-deck-tour) to create the tour index and shards. Use the same rules for every pilot. Here B is `21af40c0` and C includes the search for multiple pieces. The Corp is the first letter. Set B to the absolute path of that checkout's `game/ai.ts`. Use the current benchmark evidence collector with the old rules for exact replication.

```sh
./with-bun bun bench/nrdbTour.ts sample /tmp/tour/pool
python3 -B bench/nrdbHoldout.py prepare /tmp/tour/pool /tmp/effects
python3 -B bench/nrdbAttrition.py prepare /tmp/tour/pool /tmp/effects /tmp/pressure
C="$PWD/ai.ts"
play_pressure() {
  SEQUENCES=1 CORP_PILOT="$2" RUNNER_PILOT="$3" ./with-bun bun bench/nrdbTour.ts play /tmp/pressure/attrition.jsonl > "/tmp/pressure/attrition-$1.jsonl"
}
play_pressure BB "$B" "$B"
play_pressure BC "$B" "$C"
play_pressure CB "$C" "$B"
play_pressure CC "$C" "$C"
python3 -B bench/nrdbAttrition.py report /tmp/pressure
python3 -B bench/nrdbAttrition.py paths /tmp/pressure
```

The [split](bench/nrdbAttrition.py) assigns 240 deals to each of six Corp families. The last three exclude the marked damage packages. Each of 120 Potential Unleashed lists plays two opponents. The remaining 1,200 Corp and all 1,440 Runner lists are distinct. Publication years differ by at most one. No original tour pairing, prior paired panel, exact Worlds or classic fixture, or development list from this round is in this panel. These are new matches and shuffles held out of tuning. The original tour had played the archive and its grinder experiment had used every eligible Potential Unleashed list. This round's grinder development used separate lists. The deal file has SHA-256 `91c63f9bb694f4c0901fabf0039b313508ee006d724ffd0d49f69bc639321dc5`.

The paired 95% intervals account for the two opponents per Potential Unleashed list by widening the score interval where clustering by Corp within family gives a larger standard error. They are approximate and unadjusted for multiple comparisons. Identical initial shuffles can yield different later draws after an action changes. An empty stack means zero cards at game end. Depletion is neither necessary nor sufficient for a flatline.

All 5,760 games finished. Here the Corp stays at B. Each cell reads previous → candidate. The counts of changed Runner wins and their intervals were identical against Corp C.

| Public lists | Runner wins | Change in percentage points [95%] | Flatlines | Runner losses with empty stack |
| --- | ---: | ---: | ---: | ---: |
| Potential Unleashed | 76 → 87 | +4.6 [−2.0, +11.1] | 76 → 82 | 115 → 100 |
| Other net damage grinders | 79 → 73 | −2.5 [−7.1, +1.9] | 86 → 90 | 64 → 75 |
| Tag and bag | 61 → 60 | −0.4 [−2.3, +1.2] | 90 → 91 | 6 → 6 |
| Fast advance | 87 → 87 | 0.0 [−1.9, +1.9] | 8 → 8 | 8 → 9 |
| Glacier | 84 → 80 | −1.7 [−4.8, +1.1] | 24 → 21 | 22 → 22 |
| Asset spam | 86 → 85 | −0.4 [−2.6, +1.6] | 40 → 38 | 17 → 19 |
| All 1,440 | 473 → 472 | −0.1 [−1.5, +1.4] | 324 → 330 | 232 → 231 |

The Runner lost 17 fewer Potential Unleashed games on points, enough to offset six more flatlines. This fit the classic list's fresh win direction, though flatlines went in opposite directions. Wins against other packages declined by 12 in total. Changing the Corp alone flipped four wins each way against either Runner. With Runner B, both Corp pilots won 967 games. These results do not establish a general gain for either seat.

Against the other grinders, 13 of the 17 lost wins were flatlines. The Runner gained 11 elsewhere. In 12 of those 17 losses its first changed decision was a run or run event. Reverting just that decision restored five wins. In `attrition-v1-169c3608cf44ae9880ae`, Whizzard took two points from HQ on turn four and later flatlined. Spending two pool credits and three recurring credits to trash Hostile Infrastructure first restored an 8–2 win on turn ten. Early offense against cheap centrals can crowd out income or denial.

### Fresh grinder matchups

After the first panel, we tested a stricter reserve for early central runs and a revised price for trashing recurring threats. This trial used the separate development lists only. To advance it needed six extra wins in 200 deals and no more than two net losses in either family. It won 61 games against B to C's 62, gaining one against Potential Unleashed and losing two against other grinders. We kept C unchanged.

Prepare the replication with `python3 -B bench/nrdbAttrition.py pressure /tmp/tour/pool /tmp/effects /tmp/pressure /tmp/repeat`. Repeat the BB and BC games and both reports above using `/tmp/repeat` throughout. The 480 Runner lists, 240 other grinder lists and all shuffles are fresh relative to the first panel. Of 120 Potential Unleashed Corp lists, 117 recur. The input hash is `0e60fa2f3d403b85ededcfad5e2c2aeeb257f86c7a6b7bb3c4e4fea57069bea3`. All 960 games finished.

| Fresh deals | Runner wins | Change in percentage points [95%] | Flatlines | Runner losses on points | Runner losses with empty stack |
| --- | ---: | ---: | ---: | ---: | ---: |
| Potential Unleashed | 83 → 77 | −2.5 [−9.9, +4.9] | 88 → 75 | 69 → 88 | 123 → 123 |
| Other net damage grinders | 68 → 65 | −1.3 [−5.5, +2.9] | 100 → 97 | 72 → 78 | 63 → 72 |

The first panel's Potential Unleashed win gain reversed. Across both panels, clustering by Corp list, the Runner went from 159 to 164 wins in 480 deals against that identity (+1.0 percentage points [−4.1, +6.1]) and 147 to 138 against other grinders (−1.9 [−4.9, +1.1]). The estimates are descriptive. Preventing a flatline can cost the Runner time to contest an agenda.

Exploratory splits help locate the remaining problem. Against other grinders with Bio-Ethics Association or Hostile Infrastructure in the starting list, the Runner went from 31 to 25 wins in the first panel and 29 to 27 in the second. That accounts for eight of the nine net losses. In Potential Unleashed matchups with neither a reset nor an agenda host in the Runner list, wins changed by +8 then −3. Having the cards in a list doesn't tell us whether they were used. In the second panel, the Runner forecast recovery in 13 games, actually rebuilt the stack in 12 and won four of those.

### What the extra planning achieved

The following counts refer to the first six-family panel.

Against B, the Runner recommended a stack reset in 22 games, executed one within the forecast window in 20, and won seven of those. Eighteen of 18 concrete forecasts and nine of 11 draw-contingent forecasts reached a reset. Successive forecasts can lead to the same shuffle. These examples show the mechanism in multiple packages. Other decisions differed too.

- `attrition-v1-7e4e825a75ee4a06d791` against Potential Unleashed. Geist installed and used Same Old Thing to replay Levy on turn 20, rebuilt the stack to 32 and won 7–6 on turn 27.
- `attrition-v1-3fc31618f7065469419c` against glacier. Smoke drew for Levy on turn 18, restored 23 cards and won 9–0. The previous Runner had flatlined on turn ten.

Joint draws were rare. Against B, the Corp reported four draws with possible pairs in three games. It changed course after the first of two consecutive draws twice. One of the other two draws hit a singleton alternative. None hit a pair. Replaying those three deals with only singleton searches enabled preserved the two Corp wins. No Runner draw with a joint forecast changed the move in this panel. A forecast can be absent when the menu already preferred the same draw.

The [Corp](tests/ai/corpDig.test.ts), [Runner](tests/ai/runnerDig.test.ts), [heap recovery](tests/ai/recycle.test.ts) and [paired search](tests/ai/tutorDiscovery.test.ts) scenarios use real engine offers. They demonstrate successful combinations of two or three missing pieces, partial knowledge, substitutions, repeated copies, hidden-order independence and boundaries on funds, clicks, charges and draws. [Odds tests](tests/ai/drawOdds.test.ts) compare overlapping alternatives with enumerated hands. These checks establish capability. The public sample gives little evidence yet about the value of seeking multiple pieces.

## Earlier effect search at `21af40c0`

### RP opening decisions

In these comparisons, A is the older pilot at `88e9a942`, B is the previous pilot at `ec47e124`, and C refers to the initial effect search in `21af40c0`.

In the earlier 62 public RP deals against Runner A, switching the Corp from A to B lost 11 wins and gained seven. In those 11 losses B conceded 24 steals from HQ, 14 from R&D, two from remotes and one from Archives. Ten first disagreements happened on turn one. Letting A pick just the first differing action, then returning control to B, recovered nine wins. All five cases of first ice switching from R&D to HQ were among them.

The old schedule gave R&D a fixed preference. This undervalued repeated random samples from a small HQ and runs through Archives that breach HQ. The [replacement](ai/corp/glacierPlan.ts) estimates risk by pile, including the next R&D refresh. It also postpones support assets that would leave central ice unfunded and considers installing a spare layer before opening a two-turn scoring window. The central-run requirement is a fact on the identity.

| Reused RP deals | Corp A | Corp B | Corp C |
| --- | ---: | ---: | ---: |
| Fixed Runner A | 47 | 43 | 51 |
| Fixed Runner B | 40 | 44 | 42 |

Against Runner A, C recovered eight of the 11 regressions and retained six of B's seven gains. In four recovered games, forcing just B's R&D placement instead of C's HQ placement reversed the result. Conversely, putting the first ice on R&D would have saved four of the five wins C lost to B. Two involved putting the ice on HQ and two involved playing an early Hedge Fund. A fixed preference for either central would miss real threats.

To reproduce one counterfactual, use [the first differing decision](bench/firstDifference.ts). Each pilot keeps its own memory on the common prefix. The primary pilot remembers the substituted action, then resumes ordinary play. Omit `SWAP_FIRST_CORP` for the control.

```sh
TRACE=nrdb-04e6034a0badea4c6bad RUNNER_PILOT="$A" CORP_PILOT="$C" SWAP_FIRST_CORP="$B" \
  ./with-bun bun bench/nrdbTour.ts play /tmp/tour/pool/sample.jsonl
```

In this deal C put Quandary on HQ and won 8–2. Changing just that decision to R&D produced a 5–7 loss. B put it on R&D and lost 5–9. Forcing B to put it on HQ produced an 8–2 win. These replays isolate a specific decision on the studied deals. The independent panels measure how often the overall policy helps on different deals.

### Family holdout

Use the [public archive preparation](#replaying-the-public-deck-tour) below, then run in `game/`. The [split](bench/nrdbHoldout.py) fixes the decks and shuffle seeds before candidate tuning. Use the same engine for all configurations. `A` refers to the pilot at `88e9a942`, `B` to `ec47e124`, and `C` to the initial search. Run the commands in that checkout. The first letter selects the Corp. Set `A` and `B` to the corresponding absolute paths to `game/ai.ts`.

```sh
python3 -B bench/nrdbHoldout.py prepare /tmp/tour/pool /tmp/effects
C="$PWD/ai.ts"
series() {
  SEQUENCES=1 CORP_PILOT="$3" RUNNER_PILOT="$4" ./with-bun bun bench/nrdbTour.ts play "/tmp/effects/$1.jsonl" > "/tmp/effects/$1-$2.jsonl"
}
series families BB "$B" "$B"
series families BC "$B" "$C"
series families CB "$C" "$B"
series families CC "$C" "$C"
for cohort in rp mn; do
  series "$cohort" AA "$A" "$A"
  series "$cohort" AB "$A" "$B"
  series "$cohort" BA "$B" "$A"
  series "$cohort" BB "$B" "$B"
  series "$cohort" CA "$C" "$A"
  series "$cohort" CB "$C" "$B"
done
python3 -B bench/nrdbHoldout.py report /tmp/effects
```

The balanced panel has 40 distinct deals in each of 25 matchups. The Corp families are NEXT ice, Oversight with expensive ice, current denial, net damage ambushes and agenda exchange. The Runner families are Security Testing, Prepaid events, Blackmail recursion, Nexus link and The Twinning. Lists with **any** of those tags are excluded from the new development panels. Assignment is unique even when a list has several tags. The panels exclude RP and Making News from the balanced Corp sample and give each 400 fresh deals against opponents published within one calendar year. All 3,600 confirmation decks are distinct and excluded from both development and the previous paired samples. None repeats its original tour matchup.

This tests transfer across families held out of **this round of tuning**. The earlier public tour had already played the archive. The earlier 62 RP deals were used to investigate losses. Identities, individual cards and other tags can overlap between groups. The balanced panel includes cross-era matchups and is not weighted by publication frequency. A package label identifies cards in the list, not a guarantee about deck quality or play style.

### Results on fresh shuffles

These tables use the frozen candidate before the late-game correction below. Each row compares the same deals against a fixed pilot. Changes are percentage points with approximate paired 95% intervals. The intervals treat deals as independent and are unadjusted for multiple comparisons. Decks can share many cards.

| Balanced panel | Fixed opponent | B wins | C wins | B → C |
| --- | --- | ---: | ---: | ---: |
| Corp | B | 566 | 591 | +2.5 [+0.6, +4.5] |
| Corp | C | 567 | 593 | +2.6 [+0.7, +4.5] |
| Runner | B | 434 | 433 | −0.1 [−0.8, +0.6] |
| Runner | C | 409 | 407 | −0.2 [−0.8, +0.3] |

Against B the Corp gained wins in all five families. Per 200 deals, Oversight gained ten, net damage ambushes nine, agenda exchange three, current denial two and NEXT ice one. Runner changes ranged from two fewer wins with Nexus to one more with Prepaid and The Twinning. The evidence of a gain is for the combined Corp changes. The Runner learned new plays without a measurable win-rate gain.

| Public Corp lists | Runner | Completed pairs | Corp A wins | Corp B wins | Corp C wins | B → C |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Replicating Perfection | A | 399 | 316 | 322 | 332 | +2.5 [−1.5, +6.6] |
| Replicating Perfection | B | 400 | 253 | 273 | 267 | −1.5 [−6.0, +2.9] |
| Making News | A | 400 | 238 | 258 | 269 | +2.8 [−1.0, +6.6] |
| Making News | B | 400 | 233 | 257 | 266 | +2.3 [−1.9, +6.5] |

The earlier RP drop against Runner A did not repeat even for B. The new pilot gained against A and lost against B. The direction also varied on the historical RP list. Using `CORP=rp,original-nbn` with `bench/historicalSkirmish.ts 8 effects-confirm-1`, each Corp played 56 fresh deals per fixed Runner. On RP, B → C went 46 → 43 wins against A and 37 → 38 against B. On original NBN the corresponding counts were 27 → 34 and 23 → 29.

For the Potential Unleashed grinder, `CLASSICS=only CORP=pu-grinder BASELINE="$B" ./with-bun bun bench/historicalSkirmish.ts 4 effects-pu-1` tested 44 deals against 11 Runner lists. Against B, the new Corp went from 35 to 37 wins and from 29 to 32 flatlines. Against Corp B, the new Runner went from nine to eight wins. With both new pilots, 31 flatlines and seven scores yielded 38 Corp wins. The Runner still struggles with this deck.

### What the search changed

`SEQUENCES=1` records [forecasts and subsequent events](bench/sequenceEvidence.ts) outside the pilot. It covers decisions changed by the search and prompts for which the search supplied a target. Several forecasts can precede one result. Finishing the forecast goal doesn't require following every step.

Against B on the balanced panel, the Corp produced forecasts in 75 games. All 76 concrete same-turn score forecasts and eight next-turn ones reached the named score. Three of four concrete attacks flatlined. There were 45 speculative draws across 35 games. Five yielded a useful title, matching the sum of the estimated chances (5.00). In `sequence-v1-families-b9f3ec17ad9aaa4704b6` the Corp counted three usable agenda titles, with a combined hit chance of 22%. The highest-valued possibility was Accelerated Beta Test. It drew and scored Chronos Project. Against B with Making News, three of 59 draws hit (6.30 expected). None of the 38 speculative next-turn score forecasts there reached the named score. A good result when the piece is already held doesn't mean a draw to find it is worth a click.

The Runner produced forecasts in 34 games. For 55 concrete access plans the target server saw 48 successful runs and 37 steals within the forecast windows. In `sequence-v1-families-08c8c8ecc98ad7fd3ba6` Special Order found Zu.13 Key Master and the Runner stole SDS Drone Deployment. The one speculative Runner draw found an answer and reached its server without a steal. The panel offers little evidence about the strength of the Runner's draw choices.

For a control D, disable the `effect search` branch of [rank](ai/policy.ts) in a copy of C. Keep the revised defenses and other tactics. This does not reinstate the old score script. Replay each deal with a recorded forecast by the changed seat against B. The report accepts optional `families-DB.jsonl`, `families-BD.jsonl` and `mn-DB.jsonl` results and checks that the sets match. The selected subsets were small.

| Selected deals | Search off | Search on | Change |
| --- | ---: | ---: | ---: |
| Balanced Corp | 54/75 | 56/75 | +2.7 [−7.7, +13.2] |
| Balanced Runner | 17/34 | 18/34 | +2.9 [−14.0, +20.0] |
| Making News Corp | 67/92 | 74/92 | +7.6 [−1.3, +17.0] |

These replays show which outcomes the search could change. They don't establish a win-rate gain from search alone or from any one type of forecast.

### Late-game correction

The frozen candidate hit the 4,000-decision cap on `sequence-v1-rp-fcab86533b6bffe5d22b` against Runner A. The report explicitly excludes that deal for all three Corps in that row. Keep the failed result when reproducing this table. The newer code can finish the game.

With the Runner's stack empty, the Corp kept three six-advance agendas in HQ while recycling income and waiting for a safer remote. Its normal two-turn forecast could never finish one. From turn 30, the existing longer scoring plan is now also available when the stack is empty, the Corp holds enough agenda points in HQ and remotes to win, and its bank covers all outstanding rezzes and the remaining advances with 20 credits to spare. No identity or recycling mechanism is required. In the retest the Corp scored on turn 32 and won 9–4 in 696 decisions. This is a repair on a seen example.

We replayed all 123 public games with Corp C that hit the cap or reached turn 30. This covered every game in the main comparison that could have changed. All finished. One balanced deal flipped to a Corp win against both Runners. One RP deal against B flipped to a Runner win. With the correction the balanced Corp totals are 592 and 594, RP totals are 333/400 against A (B won 323) and 266/400 against B (B won 273). Making News totals are unchanged. Use the frozen results above to judge transfer. To reproduce them with `21af40c0`, omit only the `canRace(x, f)` disjunct from [glacierPlan](ai/corp/glacierPlan.ts) in the candidate copy.

## Planning across turns in Skirmish

Architect works backward from a possible score or flatline. It estimates the clicks, credits, counters and Runner access windows needed to finish. It ranks legal actions again at each decision. Replanning matters if the Runner trashes a grid, clears tags, installs a breaker or leaves an agenda alone. The estimates cover particular sequences. They do not enumerate every future board or predict hidden draws.

| Plan | Decisions |
| --- | --- |
| [Glacier and Replicating Perfection](ai/corp/glacierPlan.ts) | Budget for ice and upgrades before committing to an agenda. Count the click for a central run, even one the Runner abandons. Save a Nisei counter for an expensive repeat trip. Fixed six-advance agendas can start concealed, then use two full turns of advances. |
| [Tag planning](ai/corp/tagPlanning.ts) | Fund setup and keep the pieces for a follow-up score or tag kill. The search prices local discounts, tags and stored placements together. The [ice estimate](ai/corp/defense.ts) distinguishes the threat of tags from the cost of getting past them. |
| [Potential Unleashed and damage](ai/corp/grinder.ts) | Compare the Runner's remaining stack and grip with available damage. Use the discard pile and [Chronos Protocol](ai/corp/chronos.ts) to deny recovery. The [Runner](ai/runner/grinder.ts) can protect a stack reset, conserve cards and contest repeatable damage. |
| [Asset engines](ai/corp/assetPlan.ts) | Finance rezzes before searching, recycling and stacking scoring threats. Transfer counters from Mumbad Construction Co. when they fund a score. |
| [Weyland](ai/corp/weylandPlan.ts) | Use Jemison forfeits, time Oberth rezzes, recover credits with Blue Sun and defend an Off the Grid server through HQ. |
| [Fast scores and advancement](ai/corp/scoreDiscovery.ts) | Protect credit-dependent hand capacity, schedule basic advances before effects that lock them, and place counters after the lock. Separate tactics cover [Shutdown, Jackson and Diagnostics](ai/corp/diagnostics.ts) and [collecting advances from ice](ai/corp/comboPlan.ts). |
| [Runner engines](ai/runner/enginePlan.ts) | Choose targets for recursion, virus installs, selling to Aesop's, stealth and Data Leak Reversal. Plan Test Run into Scavenge, a Blackmail recovery or a [Caïssa move](ai/runner/caissa.ts). Coordinate [Apocalypse, DDoS and Hyperdriver](ai/runner/combos.ts). Spend credits on Personal Workshop before Nasir loses his pool and reload Overmind when it runs out. |
| [Apex, Adam and Sunny](ai/runner/miniFactions.ts) | Distinguish facedown fuel from live copies, manage directives and build link for Nexus. The Runner can see which of its own copies is facedown. Opponents still cannot see its identity. |

### Replaying the public deck tour

Run in `game/`. Keep data and results outside the repository. Downloads use the [public NetrunnerDB API](https://api.netrunnerdb.com/api/v3/public/decklists), ordered by creation time and ID, with bounded retries. Running the same download again resumes from the last complete record. A later snapshot can differ if a list is edited, deleted or published.

```sh
python3 -B bench/nrdbDecks.py /tmp/tour
./with-bun bun bench/nrdbTour.ts prepare /tmp/tour/decks.jsonl /tmp/tour/pool 16
for shard in /tmp/tour/pool/pairs-*.jsonl; do
  ./with-bun bun bench/nrdbTour.ts play "$shard" > "$shard.results"
done
CLASSICS=only ./with-bun bun bench/historicalSkirmish.ts 5 archetype-confirm-1
CORP=rp,original-nbn ./with-bun bun bench/historicalSkirmish.ts 16 rp-followup-2
```

Preparation checks current Unlimited legality after removing the separate identity slot. The public title is retained in the index and never affects play. The key hashes the identity and sorted card counts. The index records each duplicate's first publication, each rejected list's errors, and [overlapping card packages](bench/strategyTags.ts) for distinct playable decks. Untagged lists play too. Each side is sorted by UUID inside consecutive groups of 256 distinct publications. Lists are paired by position and the shorter side cycles. The two IDs determine the seed independently of sharding. This reaches every playable list but does not compare every possible opponent or guarantee contemporaneous opponents.

Both benchmarks accept absolute paths `CORP_PILOT` and `RUNNER_PILOT` to a checkout's `ai.ts`. Use `TRACE` with a printed seed to inspect a game. In the public tour, `RESUME` names a results file whose seeds are skipped. Append to it with `>>`. A nonfinite choice, exception or game over 4,000 decisions records an error and makes the process exit unsuccessfully. Replay errors without `RESUME` after fixing them. Use `CLASSICS=1` to mix the [23 original test decks](bench/classicArchetypes.json) with the historical lists or `CLASSICS=only` to isolate them. These experiments do not change the in-game deck library, saves or replays.

The following historical comparisons used the pilots through `ec47e124`. “Updated” in these tables refers to that earlier pilot.

### Why two earlier results fell

These are paired replays. The examples isolate individual failures. They do not explain every changed result.

- In `archive-review-rp-whizzard-1`, the historical Corp used Interns to install Nisei in an uniced server. On turn five it built elsewhere and valued an advance below another income asset. It ran out of R&D on turn 33. Forcing just one advance on turn five let the same pilot score Nisei next turn and win 7–0 on turn ten. The revised policy budgets for the scoring remote in advance and estimates whether the Runner can afford a second trip.
- With Psychographics and Closed Accounts, the earlier Corp priced Hunter as protection even when the Runner could simply take tags. In `tagtrain-original-nbn-original-anarch-1`, it paid to put Hunter over two remote ice and then lost five agenda points. On 49 development deals against the original Runner, disabling just the tag payoff in the defense estimate raised Corp wins from 29 to 37. Disabling the whole tag payoff classification yielded 39. The new policy counts only forced costs toward keeping the Runner out and can still exploit tags that stick.

The `rp-confirm-1` series informed the final NBN economy choices. The independent `rp-followup-2` series used 16 fresh shuffles against each of seven Runner lists. Corp wins below are out of 112 per cell. Original is `fb1b4310`, previous is `88e9a942`, and updated includes the planning changes. All seats played under the same rules.

| Deck | Fixed Runner | Original Corp | Previous Corp | Updated Corp |
| --- | --- | ---: | ---: | ---: |
| Replicating Perfection | Original | 105 | 104 | 108 |
| Replicating Perfection | Previous | 67 | 88 | 95 |
| Replicating Perfection | Updated | 31 | 72 | 67 |
| Original NBN | Original | 94 | 70 | 91 |
| Original NBN | Previous | 38 | 41 | 65 |
| Original NBN | Updated | 26 | 37 | 60 |

A second independent series, `gaps-3`, repeated the two adverse comparisons with 32 fresh shuffles per Runner deck. Against the updated Runner, RP won 142/224 with the updated Corp and 138/224 with the previous Corp. Against the original Runner, original NBN won 185/224 with the updated Corp and 193/224 with the original Corp. Combining these two samples gives RP 209 vs 210 wins and original NBN 276 vs 287 out of 336. Neither sample was used to tune these decks.

### Constructed archetypes

In `archetype-confirm-1`, 12 Corp and 11 Runner lists met on five shuffles per pairing. Each deal ran four times. Changing only the Corp raised its wins from 401 to 451 out of 660. Changing only the Runner raised its wins from 259 to 343. With both updated, the Corp won 372. The responding pilot also matters within an archetype.

| Corp deck | Both previous | Updated Corp, previous Runner | Previous Corp, updated Runner | Both updated |
| --- | ---: | ---: | ---: | ---: |
| Potential Unleashed grinder | 48 | 50 | 37 | 40 |
| Personal Evolution prison | 46 | 44 | 33 | 32 |
| Gagarin assets | 37 | 43 | 31 | 38 |
| Cerebral Imaging fast advance | 8 | 19 | 11 | 22 |
| Builder of Nations | 25 | 35 | 18 | 19 |
| Titan rush | 36 | 44 | 30 | 36 |
| Chronos Protocol | 31 | 31 | 23 | 18 |
| Blue Sun glacier | 39 | 42 | 28 | 38 |
| SYNC kill | 48 | 42 | 39 | 42 |
| Cybernetics Division | 34 | 34 | 32 | 33 |
| Jemison forfeits | 16 | 36 | 6 | 22 |
| New Angeles Sol | 33 | 31 | 29 | 32 |

Each cell counts Corp wins in 55 games. For Potential Unleashed, changing only the Corp increased flatlines from 41 to 49. Changing only the Runner cut them from 41 to 27, with five Runner wins through R&D exhaustion. SYNC lost six agenda wins against the previous Runner but flatlined it in 23 games with either Corp. Against the updated Runner, SYNC flatlines rose from 20 to 29. These measurements are specific to the lists. They do not establish that every change improves win rates.

### The NetrunnerDB sample

The December 19, 2026 snapshot began at 19:42 UTC and included 76,439 publications from September 2013 onward. The compact input has SHA-256 `b0593640be87dda2550194f16cd010c55af451d86536256e3142c2e11a71096d`. Of those lists, 776 contained a card or identity absent from the catalog, 371 failed deckbuilding checks and 2,572 duplicated playable lists. The 72,720 distinct playable lists contain every one of the 136 constructed identities and 1,878 other designs. There are 69 recognized packages. They overlap. Card presence does not establish which cards got drawn or whether their combos fired.

To compare one pilot at a time, use the same seed for the same decks with each of four combinations. The following selects the sample independently of outcomes and plays one of the four combinations.

```sh
./with-bun bun bench/nrdbTour.ts sample /tmp/tour/pool
RUNNER_PILOT=/path/to/previous/game/ai.ts ./with-bun bun bench/nrdbTour.ts play /tmp/tour/pool/sample.jsonl
```

The main sample takes deals whose first seed hash byte is below eight. For the identity and package breakdowns, also play `additional.jsonl`. This includes the first eight deals per identity and 32 per package in seed order, with duplicates and main-sample deals removed. Small groups contribute every available deal. This added 571 deals to the main 1,145. Exclude the extra deals from overall comparisons so the rare groups do not dominate them. If a pilot stalls, report that row and omit that seed from all four comparative counts.

The public tour and paired comparisons used the rules at `e2bd0a93` with this update's fixes. During development, frozen candidates played the tour in batches. After each policy change, deals with the affected lists or outcomes were replayed. Some deals also informed development. The tour measures coverage and observed outcomes across a fixed archive. The named fresh shuffle sets above were reserved for independent comparisons.

Every one of the 37,447 distinct matchups finished with both updated pilots, for 10,434,257 decisions. The longest lasted 1,893 decisions. The Corp won 23,028 games and the Runner 14,419. There were 32,191 wins on points, 4,670 flatlines, 583 wins by R&D exhaustion and three through Superdeep Borehole. The matches used 35,273 distinct Corp lists and 37,447 distinct Runner lists. A second check on the newer shared engine reproduced all 224 two-sided RP and NBN outcomes, plus 92 tour matches chosen to cover every design and package. All recorded metrics were identical. The directed card audit passed at every fixed difficulty.

Two main-sample and one additional deal stalled with previous pilots. All three completed with both updated. On the 1,143 complete main-sample deals, changing only the Corp raised wins from 710 to 718 (73 gains, 65 losses). Changing only the Runner raised wins from 433 to 453 (65 gains, 45 losses). These small net changes are much less conclusive than the gains on the curated lists. Examples from the combined package and identity samples show both gains and regressions.

| Seat and group | Matched deals | Previous wins | Updated wins |
| --- | ---: | ---: | ---: |
| Corp, RP identity | 62 | 47 | 43 |
| Corp, Making News identity | 56 | 35 | 40 |
| Corp, glacier | 269 | 169 | 162 |
| Corp, Archives traps | 40 | 30 | 26 |
| Corp, Museum recursion | 57 | 39 | 48 |
| Corp, net damage grinder | 62 | 53 | 51 |
| Runner, Apocalypse | 49 | 9 | 18 |
| Runner, Medium | 100 | 38 | 54 |
| Runner, Siphon recursion | 146 | 52 | 63 |
| Runner, virus recursion | 141 | 53 | 69 |

For all 163 distinct Potential Unleashed lists, a fresh seed with `grind-` prefixed to the public deal played under all four pilot combinations. The Runner's response made the larger difference.

| Corp | Runner | Corp wins / 163 | Flatlines | Runner wins / 163 |
| --- | --- | ---: | ---: | ---: |
| Previous | Previous | 130 | 103 | 33 |
| Updated | Previous | 133 | 111 | 30 |
| Previous | Updated | 111 | 53 | 52 |
| Updated | Updated | 119 | 61 | 44 |

One of these replays exposed a loop where Marilyn kept R&D alive but the Corp refused every agenda install. With R&D nearly empty, the Corp now looks for a lethal score and accepts the risk of exposing an agenda. The failing deal completed in 469 decisions with a lethal Philotic score. The other results still held after retesting the affected games.

The tour also exposed genuine rules issues. Shi.Kyū now supplies its numeric damage to the seat making the choice. Councilman rechecks affordability after Spark takes a credit. Copied Media Blitz triggers retain the agenda rule and the operation's identity, including across a save and reload. A forced chain of Wormholes with no other subroutine terminates. A Corp with a choice prioritizes a reachable effect. Pools before version 7 keep their earlier Councilman and Wormhole menus. A pool-7 recording paused inside a forced loop or made when Councilman was unpayable could have different menus on replay.

## Historical decks

The same pilots play the original faction decks, historical tournament lists and custom decks. They rank the options offered by the current rules engine. [Public card hints](engine/publicHistoricalHints.ts) and [breaker estimates](ai/specialBreakers.ts) let both seats plan for abilities even before the menu offers them.

- The [Corp](ai/corp/historical.ts) can fund a score from HQ with extra clicks, stored advancement or a grid in the scoring server. It checks Clot, looks for lethal sequences after a tag or steal, and can shuffle exposed agendas out of Archives. The central defense forecast includes extra accesses, growing viruses, bypasses and runs on Archives that reach HQ.
- The [Runner](ai/runner/historical.ts) can fetch a missing breaker, use a program from the heap during an encounter, choose where to collect run income and spend counters or grip cards across layers of ice. It weighs tag punishment, access damage, steal costs, hosting an agenda and trashing a scoring upgrade.
- In a [trace](ai/trace.ts), a tie favors the Runner. Both sides consider the stakes and recurring credits. A reversed trace can even fund the Corp's reply. [Psi bids](ai/psi.ts) distinguish a blocked steal from damage, a redirect or an extra access. [Repeatable ice swaps](ai/iceSwap.ts) stop when no pair improves the placement.

These are estimates. A card without a specific tactic uses general priorities for its type, printed effects and the purpose of the choice. The pilots can miss combinations that need several setup turns, misprice shared stealth or virus counters and decline unusual optional abilities. The depth and information limits below still apply.

### Reproduce the checks

Run these from `game/`.

```sh
./with-bun bun bench/architectPool.ts
LEVEL=1 TRACE=1 ./with-bun bun bench/architectPool.ts '^(escher|mandatory_seed_replacement)$'
./with-bun bun bench/historicalSkirmish.ts 2 archive-review
CROSS_ERA=1 ./with-bun bun bench/historicalSkirmish.ts 1 archive-review
```

The [pool audit](bench/architectPool.ts) gives each constructed design a legal midgame position, directs the opening play, a run on its server and a rez when available, then checks both pilots' decisions for three player turns or until the game ends. It fails on missing plays, illegal picks, nonfinite scores or a stall. Use `LEVEL=0`, `1` or `2` for Easy, Medium or Hard. `GRADES=1` prints opening scores. The directed plays exercise cards the pilot might reasonably hold on that board. They do not measure strength or cover every branch of a card.

The [match benchmark](bench/historicalSkirmish.ts) plays the seven original faction decks and [nine Worlds lists from 2014–16](bench/historicalWorlds.json) under the game's current rules and errata. Each tournament list includes its source URL. One round crosses nine Corps with seven Runners. Set `BASELINE` to the absolute path of an earlier checkout's `game/ai.ts` to replay each deal with both earlier pilots and with each side changed separately. Set `TRACE` to a printed seed to inspect decisions, or filter by `CORP`, `RUNNER` and `LEVEL=easy|medium|hard`.

### Results on the historical lists

All 136 identities and 1,878 other constructed designs passed the pool audit at each of the three fixed difficulties. The full games used Hard, two deals per pairing and the `archive-review` seeds. The earlier pilot came from `fb1b4310`. Both versions played under the same rules, including the fix for Parasite repeatedly trying to trash ice that cannot be trashed.

Each cell gives **Corp wins / Runner wins** on the same 126 deals. All 504 games finished.

| Corp pilot | Earlier Runner | Updated Runner |
| --- | ---: | ---: |
| Earlier | 102 / 24 | 58 / 68 |
| Updated | 106 / 20 | 66 / 60 |

The Runner gained wins with all seven lists against the earlier Corp. The Corp gains were smaller and varied by list. Replicating Perfection fell from 12 to 9 wins against the earlier Runner but rose from 8 to 10 against the updated Runner. The original Shaper deck won only 3 of 18 games against the updated Corp. With two deals per pairing, these results show where to inspect decisions and give little precision for individual matchups.

`CROSS_ERA=1` pairs each historical Worlds deck with the opposite side of Worlds 2026 lists 02, 03 and 06 from the game library. All 108 games finished on one deal per pairing with the same four pilot combinations. Against an unchanged earlier opponent using a 2026 list, the historical Runners rose from 3 to 10 wins in 12 deals and the historical Corps from 9 to 11 in 15. With both pilots updated, the historical Runners won 8 of 12 and the historical Corps won 11 of 15.

## Which Skirmish tactics transfer

Easy and higher Corp pilots reserve room for the mandatory draw when considering optional draws and filters. They limit how many agendas they put into Archives for a payoff and avoid sacrificing an agenda to trash a resource. Easy keeps its simpler install priorities.

At Medium depth and above, the Corp checks its own income and advancement payoffs before opening more remotes. It can prepare a payout, use a click refund or plan a protected score with Mitosis or Kakurenbo. Medium sees the rig and its own deck. Only fixed Hard can check for an unplayed breaker in the opposing list. Medium Runner budgets for known trash and steal costs, checks for a winning Archives run and remembers a missed card after limited access. Easy Runner keeps its previous policy.

The server checks match type separately from difficulty. Skirmish rules stay out of campaign games, lessons, puzzles, Heists and human hints.

### Avoiding repeated failures

The [Runner planner](ai/runner/runs.ts) budgets each layer from the outside in. It accounts for limits on printed breaks, subroutines added during an encounter, and credit losses before and after the break. Two copies of Afshar on HQ need four regular credits with Buzzsaw. Spend one on the outer stop, lose two, then spend the last credit on the inner stop. The last loss can empty the pool without undoing that break. Away from HQ, the same breaker can clear both rows on each copy for two credits total.

Passing the ice is only part of the decision. When a single central access would spend the last three or more credits and the Corp needs multiple scores, [Hard scales its bonus for a winning steal](ai/runner/closing.ts) by how likely the Runner is to find one. Known agendas, extra accesses and an imminent Corp win retain their urgency. The estimate uses the starting list and the Runner's observations. It cannot predict which unknown cards the Corp chose to keep.

At every Skirmish difficulty, the [Runner remembers failed approaches](ai/runner/retries.ts) across turns. It compares a proposed run with up to eight actual failures on the same server, using the same run source, rig and visible defenses. A bigger bank, more cards, fewer tags or weaker defenses can justify another try. Starting earlier alone won't fix an empty bank at ice without a click payment. The same check applies when looking ahead to an install or income play. Learning requires a matching run start and outcome in the Runner's own transcript. Gaps, redirects, nested runs and bids make the result ambiguous.

Both Skirmish bots also [recognize repeated optional decisions](ai/optionalVisits.ts). On the third visit to the same visible position and preferred action within the last 16 optional decisions of a turn, the bot takes a legal pass or explicit decline. If the paid abilities share the action menu and have no pass, the bot takes a basic credit or finishes the turn when out of clicks. Spending counters, breaking subroutines and other visible progress distinguish productive repeats. Both histories rewind with the seat. Hints and scripted replies do not use them.

These are bounded heuristics. A changing board can hide a cycle, and identical visible positions can conceal different possibilities. Mandatory effects need a rules-level resolution. An unconditional retry limit would also stop useful runs that draw out a finite defense or have another chance to win a contest.

For future repeatable abilities, identify what bounds the repetitions (clicks, counters, cards or a once-per-window limit) and expose the legal way to stop if the effect is optional. A stronger safeguard for cycles that cross several decisions would track progress over the whole sequence. If it finds no legal exit, preserve the replay and flag the sequence for a rules fix. Don't silently skip a mandatory effect or award a win.

Run `./with-bun bun bench/runRetries.ts` from `game/` to review 900 reproducible Skirmishes. The first 450 use Hard on both sides. The rest add Worlds lists and vary both difficulties. The [audit](bench/runRetries.ts) flags three stops by the same source on the same server in four rounds without an intervening success there. Unnamed stops are grouped by kind. Inspect a deal with `TRACE=98 ./with-bun bun bench/runRetries.ts`. Pass a different seed prefix as the first argument for new shuffles. Review the reasons and resources spent before calling a flag a loop.

The same audit separately flags three consecutive basic purges, nine consecutive credit actions starting with at least 14 credits, or three installs of the same copy at the same destination no more than one turn apart. For example, run `TRACE=236 ./with-bun bun bench/runRetries.ts corp-cycles`. A Runner forcing cards back into HQ can cause repeated installs. Skirmish keeps Descent in play because the Corp has no plan to expend it from HQ.

### When the Corp has enough credits

Medium and Hard [lower the priority of a basic credit](ai/corp/actions.ts) once the bank covers unrezzed ice and upgrades plus the larger of five credits, the advancements needed for one known agenda, or the cost of Government Subsidy in HQ. The ordinary target tops out at nine on Medium and fourteen on Hard. An actual scoring line, a tag or damage sequence, or a transaction one credit away can justify saving. Speculative draws keep the higher target because they can force discards and shorten the game. The retry audit counts all basic credit clicks, those taken with at least fourteen credits, Corp turns and losses to an empty R&D.

Fixed Hard looks for ways to use the money. It can [install two layers](ai/corp/icePlacement.ts) when a single bypass defeats either alone, or [retire a duplicate income asset](ai/corp/install.ts) to open a defended scoring server. If every card in a full HQ is an agenda, it can threaten the smallest steal behind comparable ice. With time to use a draw, it can also look for ice or scoring tools. When drawing risks an agenda discard, it checks that HQ is already exposed, the tools outnumber the agendas left in R&D and two steals alone wouldn't win.

Medium and Hard also [count guaranteed draws](ai/corp/research.ts). With few unknown cards below a draw, any copies that can't all fit there must reach HQ. The Corp subtracts known positions first, requires its own deck counts to reconcile and checks the finish with the remaining clicks and credits. A free draw on rez can preserve the last click. This uses no hidden card order.

### Psi games and close decisions

Every Skirmish difficulty prices both outcomes of a psi game for each affordable pair of bids. The pilots check the credits left for the steal, a repeat encounter, an exposed tag or a follow-up damage operation. A forced win or a certain block takes priority. Otherwise each pilot uses the [worst opposing reply](ai/psi.ts) to choose a mixture of bids. A cheap predictable bid can still be right when both outcomes are equivalent. Both pilots use the public spending limits before either side pays. Only fixed Hard gets the opposing starting list.

Both outcomes of See How They Run deal one damage. The extra value of core damage comes from reducing the hand limit. It matters more with a small limit or when the Runner would lose the last spare card above a tag punishment. The Corp checks its own operations and allows two credit clicks before the next hit. The Runner uses its estimate of the threat. A live first-core trigger can reverse the trade, since Esa can draw and sabotage after surviving the hit. The Corp reserves the credits for an immediate damage finish before mixing bids.

Each difficulty uses its own scores for ordinary actions. The Runner can vary a run between centrals or between unadvanced, unknown remotes. The Corp can vary ice placements or where to put the same asset. The [selector](ai/variation.ts) takes only comparable plays within 0.35 points of the best, with a top score from 2 through 12. It counts duplicate copies once and keeps the existing checks for urgent defense and run preparation. It never mixes a scoring play with a setup action.

Skirmish and offline practice share [one private sample](policyRoll.ts) for each click action or sealed psi bid. The deal seed, turn, active player and deciding seat identify the turn and perspective. Ordinary play uses the number of click actions already completed that turn. Bids use the source print and the number of psi games in which both players have committed their bids that turn. Each player gets a separate draw. Neither draw depends on the other player’s bid. The pilot receives only the sample.

An extra priority pass, a stop or hold, a funding prompt and a reissued menu all preserve the draw. Captions and event counts have no influence on it. An actual response can change the board, legal plays or information available to the pilot, which can change its evaluation. Rewinding or restoring the same position preserves the turn counts. Older positions without a psi count start at zero for the rest of that turn. Switching to this sampler can change future choices. Recorded moves and the engine’s random draws for cards, accesses and damage stay untouched.

Hints and games outside Skirmish get no random sample. For [paired practice games](bench/worlds2026/psi-losses.md), use the same `AI_SALT` across pilots or leave it unset. Change it between experiments to vary decisions on the same deal.

## Hard play under pressure

### Filling and emptying defended remotes

The [2026 Worlds video review](bench/worlds2026/top-cut.md) follows both sides of a fast scoring plan. Hard Skirmish can refill an iced remote with a spare asset, use a refunded click to collect income and recover an advancement operation for a second score. The Runner weighs the benefit of emptying that remote against the risk of letting Drafter recover a key card. It can also use Pinhole Threading to reach a protected asset or upgrade through another server. It budgets for the removal and checks the actual choices again after the run succeeds.

### Pricing a steal on both turns

Before putting a winning steal in a remote, the [Hard Corp](ai/corp/contest.ts) checks if one more card could let the Runner get through and pay for the agenda. A breaker can work across several layers. Boomerang and hosted programs apply to a particular ice. The Runner may also accept damage or a lost program on the last layer to win. A known answer counts directly. For unknown cards, the Corp estimates the chance of holding at least one affordable answer from the remaining copies and grip size. It tolerates more risk when the score would win. It can also use Next Big Thing from either score area to return surplus agendas while keeping a scoring target and useful plays.

The [Runner](ai/runner/runs.ts) distinguishes money lost from the bank on encounter, credits available only for this run and the money needed at access. It can bank a credit before a breach or decline extra accesses to afford a steal. The encounter budget includes credits still on the installed card that started the run.

The [Corp](ai/corp/defense.ts) uses the same break and credit-loss rules. It separates the minimum needed to pass the ice from how much a funded Runner could lose before access. For Whitespace it counts visible income the Runner could collect before running. Forecasts involving repeated runs or several ways to pay are still estimates.

A nonwinning steal can enable Measured Response. The [Runner](ai/runner/targets.ts) checks whether it can end the turn with enough cards or credits to cover each hit. The [Corp](ai/corp/tactics.ts) checks for a lethal sequence using cards in HQ, credit clicks and recovery from Archives with The Basalt Spire. Both sides reassess after each payment. These estimates can miss unobserved duplicates and combinations of several cards.

See the [December 9 replay review](bench/worlds2026/steal-risks.md) for restored decisions, matched games and remaining weaknesses.

### Choosing where to keep agendas

The [Hard Corp](ai/corp/centralAccess.ts) estimates how many different cards the Runner could reach on the next turn and whether those cards could supply the missing points. Repeated HQ breaches can sample the same card again. R&D breaches overlap until the Runner can reach deeper or change the top. The forecast budgets credits and clicks across runs, including clicks spent on bioroids, and distinguishes one-use bonuses, Conduit, Cataloguer and alternate routes. It weights possible events and tools in the grip by the copies still unaccounted for. R&D uses remembered positions and the Corp’s starting list minus cards in known zones.

The Corp compares both piles before spending its last click on ice, drawing a known agenda or shuffling away a winning steal. An install costs credits and takes cover out of HQ. A funded scoring line can remove the most dangerous agenda from HQ or make the Runner contest a remote. Let Them Dream can search for the next score or put an exposed agenda at the bottom of R&D. A forced shuffle can keep the last scoring target in protected HQ.

The Corp can reinforce HQ earlier if the new layer reduces the chance of a winning steal across the turn. On the last click it can [keep a non-agenda in HQ](ai/corp/hqCover.ts), comparing the expected contents of a draw with the defense an extra credit would buy. With an agenda already installed, the Corp budgets for the remote before adding ice to HQ or R&D. It can release that reserve to stop a central steal on the Runner’s last click, or earlier if the breach would certainly win.

The [two-server forecast](ai/corp/splitRuns.ts) considers attacks on HQ, R&D, Archives and the scoring remote in either order. It estimates the chance of enough points across both piles, paying for the runs and steals from one turn’s resources. It can allocate The Twinning’s counters across breaches or use Baker once to approach a central through Archives. It compares the best of these plans with the best attack on either central alone. It uses the public rig for split attacks. The single-server forecast can also try one card from the opposing list.

Before moving an agenda from HQ, the Corp checks how much risk the remaining hand and the newly accessible prize create together. A winning score this turn takes priority. The Corp can build a defended scoring remote in two clicks, search for an agenda it can install there, and use spare draws to find ways out of a crowded hand. LEO checks which bioroid to sacrifice so the Runner still has to pay for a second trip, including clicks to break subroutines and steal the agenda.

See the [HQ and R&D review](bench/worlds2026/central-losses.md) and its [follow-up on split runs](bench/worlds2026/split-runs.md) for restored positions, comparisons and limits.

### Scoring before R&D runs out

The [Hard Corp](ai/corp/icePlacement.ts) can use a gap in the current rig to defend a remote and install an agenda this turn. It reserves credits for the rez and the score, and checks how easily the Runner’s deck could answer the ice. An asset deck with little ice can set up a scoring remote a turn early once both centrals have ice. A dormant asset can give up its server for a funded score.

The Corp [compares the remaining draws with the number of scores it needs](ai/corp/scoring.ts). When the agendas in HQ could win but time is short, it can attempt a contested score. It can decline a rez on another server to retain the credits for advancement. It [budgets compulsory draws](ai/corp/drawCount.ts) from operations and score effects, including the exception when the agenda itself wins before its draw resolves.

Skirmish can install a second agenda for a win with basic advances. Hard also checks whether scoring it first makes a ready Midnight-3 Arcology safe to score for the win. If an Archives recycler occupies a scoring remote, Hard can use it before installing an agenda or replace it facedown when the draw is unsafe.

The [Hard Runner](ai/runner/closing.ts) estimates how many unidentified cards could yield the winning points. It leaves space for agendas in other hidden zones, uses remembered cards separately and budgets for steal costs. A crowded HQ can justify gaining credits or moving ice before the run. The Runner can also reserve a [limited bypass](ai/runner/ice.ts) for a deeper layer it cannot break.

See the [endgame comparison](bench/worlds2026/endgames.md) for the effects of changing each seat separately and examples where the pilots still stall.

### Planning two scores

The [Hard Corp](ai/corp/scoreAgain.ts) looks for the fewest advances now that let it score and install another agenda next turn. It can score a payout first to fund the second agenda. Unless the pair would win, that opportunity weighs less than an extra point on the first score. It reserves rez credits, spends each Seamless Launch once and checks for likely answers in the Runner's deck before revealing a safe-looking agenda with a counter. It can also [keep an agenda in HQ](ai/corp/tempo.ts), collect income and use a known accelerator to install and score in one turn.

An ordinary three-advance agenda can stay facedown with zero counters and use all three clicks on the scoring turn. Before buying a spare click with an extra advance, the Corp checks whether that click actually brings the next score forward. It [budgets a Runner turn](ai/corp/revealRisk.ts) for draws, an install, the run and the steal. A theft wastes the extra investment even when the Runner already saw a counter. The first optional counter carries an additional penalty when the list could disguise the agenda as an asset or upgrade. Conversely, the Hard Runner can deduce that a lone unknown root card must be an agenda when all assets and upgrades are accounted for. It still cannot see the title. See the [advance timing study](bench/worlds2026/concealment.md) for the tradeoffs, decision rules and paired results.

The Corp checks whether the Runner can draw through damage or use shared income to reach the remote. With Hermes installed, a central steal can undo advances even behind impassable ice. The Runner can return a likely agenda to HQ or clear the last ice for a second run. The Corp can also [combine paid clicks](ai/corp/mirrormorph.ts) from Nanomanagement and installed copies of Bass to score directly from HQ. It checks which actions can earn Mirrormorph’s distinct fourth action. See [scoring under pressure](bench/worlds2026/pressure.md) for human replay decisions and paired games.

The [other possibility](ai/corp/followUp.ts) is that the Runner steals the first agenda. The Corp checks which ice will still stop a run, how much the Runner can earn between attacks and which tools return. Botulus gets its next counter once before the Runner turn, even after a purge. A marked Boomerang may be spent. Audrey v2 can gain strength from basic draws if the stack and spare clicks allow it. The Corp checks for a winning split across servers on both installs. If either agenda wins for the Corp, offering fewer points first can keep the Runner out of winning range on the next access.

The [Runner](ai/runner/encounter.ts) can spend an answer tied to one ice to save Revolver for a different server. It favors a repeatable break at equal credit cost and can let Syailendra advance ice when preventing it is expensive and there is no plausible target in a root.

When the Corp has Oppo Research and multiple copies of End of the Line in its list, the [search and discard policy](ai/corp/choices.ts) values the second copy. Gaslight can assemble the pair. Keeping both gives the Corp a way to win when the Runner ends a turn with two tags, even if a breaker has opened the scoring remote.

These are short forecasts using visible cards and registered lists. The pilots reconsider the plan at each actual decision. See the [consecutive scores study](bench/worlds2026/contests.md) for human examples, paired games and limits.

### Preparing a scoring server over several turns

Even with just one agenda, fixed Hard [compares a score from HQ](ai/corp/tempo.ts) with exposing the agenda for a turn. When the proposed remote is contestable, the same ice may reduce the chance of a steal if placed over HQ. That leaves the Corp a choice on approach. Paying for the ice can delay the accelerated score. The central and remote forecasts share [breaker search costs](ai/corp/accessBudget.ts). Arissana can install Self-modifying Code during the run, then fetch a breaker that stays for subsequent runs. The search needs an available target and costs credits only once.

Once the Corp has installed, [the scoring reserve](ai/corp/scoring.ts) checks if it can pay for the defense and still finish next turn. It counts known income, accelerators and spare clicks, without assigning a card to the compulsory draw. If the last credit makes that plan possible, it takes priority over routine setup. Missing a scoring window does not by itself justify revealing a three-advance agenda. The decision trace includes the rez budget, income, projected balance and whether one click can be spared.

On a run, the Corp [checks what a rez or derez would protect](ai/corp/rezIce.ts). After scoring, it can [buy the missing clicks to purge](ai/corp/preparePurge.ts) if there is no known agenda to score, a deep R&D breach threatens to win and affordable ice offers little relief. It checks the paid ability window, Mirrormorph's action history and how quickly virus counters can return.

After at least one agenda score, [a separate comparison](ai/corp/nextWindow.ts) can change a discretionary remote install. It prices the next ordinary agenda in the same room and up to six legal alternatives, including banking credits and installing affordable ice over HQ or R&D. If defense comes out ahead, it also tries to score first and install the same ice at the earliest funded opportunity. A spare click from Seamless Launch or Méliès can change the order. The forecast pays each new defense once and keeps it rezzed, allows a forced rez to cost a scoring turn, and compares one or two nights of remote exposure. Immediate scores, potential winning scores, short R&D clocks and cases needing special card timing stay with the tactical planner.

The [next three Runner replies](ai/corp/replyWindow.ts) span the same calendar turns in every plan. Each reply offers solo attacks and [combinations of HQ and R&D runs](ai/corp/splitRuns.ts) within one click and credit budget. The sequence with the largest discounted point exposure can switch targets each turn. Repeated HQ samples can miss or hit the same card. R&D breaches overlap, and a compulsory draw moves a known card or an unknown position into HQ. The forecast counts each position only once. Losing the only agenda in hand also costs the potential Corp score. The private `reviewDecision().nextScore` trace records the score and rebuild turns, credits, attack routes, exposure and costs.

The three replies are a stress test. Later turns assume more Runner setup and income. They do not carry every payment, new install, shuffle, purge or change in virus counters between turns. Unseen draws retain the remaining deck's average agenda value. The assessment of winning steals checks costs separately. The Corp reconsiders the decision on the next real menu.

After two Corp turns holding multiple agendas without gaining points, fixed Hard [compares preparing the remote, taking income and installing now](ai/corp/horizon.ts). The [schedule](ai/corp/scoreSchedule.ts) tries both orders of two ordinary agendas over the current turn and five more. It reserves the room’s rez cost once, budgets compulsory draws and uses the minimum counters needed before a three-click scoring turn. Offworld Office can fund the next install, Méliès can bring it forward and Midnight-3 can run the Corp out of draws. An optional HQ shuffle can keep the only funded winning pair when HQ is closed. With Flood the Market the Corp can also complete another protected remote while keeping a scoring room free.

The schedule estimates when a score can happen. The decision weighs the points, a possible finish, attacks on the remaining HQ cards and R&D, and the risk on each install. It also checks the Runner’s reply after the first score. Each intervening setup turn can add two credits and up to two unknown cards to the Runner’s grip. The comparison considers up to eight legal starts, assumes the room survives and checks again at the next actual menu. It does not simulate every possible draw, installation or intervening attack. Immediate scoring and dedicated card combinations have separate searches.

A public theft counts against using the same remote again if the current rig or a likely install still makes the steal nearly certain. An immediate score, a spent answer, a threatened HQ loss or a short R&D clock can change that decision. [Deep Dive](ai/corp/splitRuns.ts) adds another way to lose. Hard checks whether three central runs and one or two selections from eight cards fit a shared click and credit budget. Stopping Archives may be cheaper than adding more ice to R&D.

The [Hard Runner](ai/remoteBelief.ts) checks for advanceable decoys and winning Flood scores from zero counters. It [reconsiders a run](ai/runner/escape.ts) after losing cards or credits, before paying a damage toll and before facing lethal ice again. A possible winning steal can justify risking a later response. Start-of-turn income, a transaction and a scored Basalt Spire can fund or recover additional copies of that response. After success, the Runner can draw, keep money or decline an optional install to survive.

### Inspecting a decision

Use [`reviewDecision`](ai.ts) with the deciding seat’s view, pre-decision memory, opposing list and the same private roll as `decide`. It copies memory, collects [estimates](ai/judgment.ts) and runs the same [selection rules](ai/policy.ts). The result keeps each menu grade and reason, the rules that changed the choice and the final pick. When the Corp compares schedules, the trace gives the best sequence for each evaluated start and room, with its score turns, bank, risk, reward and costs of losing or delaying. Turn zero means the current turn. Grades express preferences and are not calibrated win probabilities.

To print the decisions for one public deal to standard error, run from `game/`.

```sh
WORLDS_2026=1 CORP=nrdb99046 RUNNER=nrdb98898 \
  JUDGMENT=horizon-pair/nrdb99046/nrdb98898/0 \
  ./with-bun bun league.ts evaluate horizon-pair 1 new,new
```

Only the selected deal and current Hard seats with a choice produce these records. Ordinary play keeps no trace. The estimates and menus can reveal the acting seat’s hand. Keep them out of public game logs and opponent views. See the [paired evaluation](bench/worlds2026/preparation.md) for outcomes and limitations.

### Revealed cards and planning the turn

Each Hard Skirmish pilot [remembers](ai/revealed.ts) up to eight positions at the top of R&D and distinct cards seen in the opposing hand. It reads its own private looks, numbered access choices and public movements. A filtered look can leave gaps. Drawing a known top card moves that information to HQ. Shuffles, ambiguous movements and missing history invalidate the affected knowledge. A rewind restores the [event cursor](REPLAY.md#reading-event-history) and the cards together. Older bot memories with only a caption number rebuild from the seat’s retained events. An opponent’s starting list supplies possible cards and copy counts, never their locations.

The Runner [works backward from a steal](ai/runner/plans.ts) through up to three setup clicks. It can bank credits, find and install a missing breaker, budget a click, credits or a program for the steal, and choose a direct breach or a sequence of runs on [known agendas](ai/runner/prizes.ts). It checks damage after a nonwinning steal and leaves enough grip or time to remove tags before a credible kill. The Corp checks known draws for winning scores and damage, pays any sacrifice, and compares a remote contest with a winning central breach. It can use a free draw before an install, keep an answer to a mill, or purge a virus that makes the next breach decisive.

When there is no immediate win or emergency, [draw order](ai/sequencing.ts) depends on how many useful plays the remaining clicks buy. Hard moves a likely refill forward, then evaluates the new hand. It reserves first-action windows, free draws, extra cards from a draw, time to clear tags, and credits to rez ice. The Corp can reassess two plain installs or credit gains to see whether it would end up drawing. These are short searches over supported actions. They stop at unknown outcomes and reassess after the next actual choice.

The [replay and Worlds study](bench/worlds2026/planning.md) describes the comparisons, including how to measure draw timing and audit remembered cards without exposing the hidden board to either pilot.

### Worlds 2026 practice

The [top-cut registrations and self-play report](bench/worlds2026/README.md) cover all 210 distinct pairings, with 111 separate published lists for testing. Pilot names, standings and deck IDs never enter a decision. The following changes use fixed Hard Skirmish's open lists.

- A Corp that scores or earns credits from occupied, iced remotes can spend scarce ice building them after checking urgent central threats. While building the first three, it can recover missing ice from Archives. With two productive remotes and a low bank it can recover an income operation. At hand cleanup it protects the advancement payoff.
- When the Runner is tagged, the Corp can trash a resource that repeatedly redirects a breach. It checks for remaining agendas and whether the approach is open before spending the click and credits.
- The Runner plays draw events whose yield depends on remaining clicks early. It uses click-free credit counters and can install another copy after spending them if memory allows. A discard-install identity can draw beyond hand size to install a useful program or hardware during cleanup. The policy nominates one affordable card and protects the rest of the grip. It keeps a payoff like Deep Dive without committing to an unaffordable sweep.
- A successful run can enable a tag and damage on the next Corp turn. The Runner budgets for a mandatory draw and one credit click. Both operations must still be possible. If the threat is live, the Runner can protect its grip or reserve the avoidance cost. At the actual tag choice it checks the remaining Corp clicks and credits again.

### Magdalene and hosted programs

The [Magdalene comparison](bench/worlds2026/magdalene.md) separates creating a discard opportunity, accepting it and seeing the card enter play. Fixed Hard can draw through a full grip, reserve useful hardware and use the install even with a spare copy in hand. It checks the cost, including unused program discounts, and protects enough memory and grip to finish the install. Another copy of a discount is valuable only if programs still available to this deck can use the extra savings. Before accepting permanent hand-size loss for extra clicks, it checks the opponent's remaining damage options.

Both seats use the public installation state at every difficulty. For example, a breaker installed on Muse already works. A card stored on Madani does nothing yet. In open-list play the Runner can store several programs for one click, install income between runs and save a breaker for its installation bonus. Each proposed route spends the host's unused install at most once and budgets for installation and breaking. When freeing memory, prefer spent income over an active host, a charged virus or a needed breaker.

The Runner keeps the payoff that fits its own deck. Deep Dive needs a funded run at all three centrals. For Khusyuk the Runner counts faceup installed cards by printed cost, chooses the deepest legal search and values the chance to select one card. A previous ordinary run on R&D need not rule out a deeper search.

### Deep Dive windows and damage after a run

In open-list Hard Skirmish, the Runner prices all the unfinished centrals together. It reserves the event's click and credits, shares limited breaker discounts across servers and can count a safe pass or one mid-run install. It values the sweep more when either player has reached threat 4 or a spare click could buy another access. Even a known top card can make R&D worth visiting to complete the three runs.

A successful run can finish between two decisions. The Runner uses the turn's success flag even if there was no access menu. It checks the opposing list and public copies for retaliation and estimates whether it can end the turn with enough cards or credits. The estimate splits the remaining clicks between basic draws and credits, respects the stack and hand limit, and counts the net payout of a proposed event. A tag from passing ice also matters if there is no time to clear it or survive the resulting damage.

Some tags matter before access. If a rezzed card on another server can spend a predicted tag to end the run, the Runner avoids feeding it the same tag on every attempt. It can still go after the source itself or use a breaker that avoids the tag.

The [window study](bench/worlds2026/deep-dive.md) explains the limits of the estimates. In league evaluation, `RUNNER_REVIEW=1` separates seeing the payoff in grip, having enough clicks, being offered the event and playing it. The offline `bench/sweepWindows.ts` check tries other run orders in actual matches. Its results are unavailable to both pilots.

### When to purge

In fixed Hard Skirmish the [Corp](ai/corp/purge.ts) prices the next run with and without the public virus counters. It checks the agendas at risk, how much ice it can afford to rez, the strongest visible R&D access and the cost of breaking through. A Leech counter can help on several possible runs but can only be spent once. Botulus gets a counter back at turn start, which can still cover a one-subroutine ice.

Fermenter costs a click to cash out. Hard compares its payout with a basic credit, including the counter that grows after a purge. It discounts lost income when the Runner is already rich or could plausibly play a replacement from the registered deck. Even a smaller payout matters if it would put a winning steal within reach. The estimate uses public grip and stack sizes and unaccounted copies. It never reads the grip.

Before spending a turn on a purge, Hard checks whether an affordable layer on HQ or R&D removes the estimated risk of a winning central steal even if the counters stay. This leaves clicks for other plays. Without the opposing list, Medium and higher can use an otherwise idle turn to restore a scoring remote. They check regrowth and wait at least a turn before trying that fallback again.

The Corp keeps a live score ahead of a three-click purge. It can use Mavirus before a cash-out or a turn-start effect, and checks which defenses it could still afford. A full purge can pay out Cyberdex Sandbox, trash Physarum Entangler or lose cards from HQ to Heliamphora. Business As Usual clears just one card and triggers none of those effects. See the [decision tests](tests/ai/purge.test.ts) for examples.

### Scoring pressure in Hard Skirmish

[Remote contests and matched games](CHECKS.md#contesting-the-scoring-remote--december-7-2026) · [Decision tests](tests/ai/contest.test.ts)

Once agendas take up at least half of HQ’s capacity and the hand is full, another basic draw usually forces a discard. The [Corp](ai/corp/actions.ts) can still dig against visible multiaccess if it has spare cards and enough clicks to use the answer. Specific plans such as a damage sequence keep their priority. Decks with fewer assets save ice for scoring once the advancement payoff is gone, unless they have an income operation ready or need money and have no agenda in hand.

With three or more agendas and at least ten credits, the Corp can [start a score](ai/corp/scoring.ts) behind a tax of four or more even if the Runner has a way through. It first checks that the steal would leave the Runner short of victory and that it can still finish after paying for defense. If it has to advertise the score by advancing now, it wants a tax of at least six or a run that leaves the Runner at most one credit.

Hard can also [force a contest](ai/corp/contest.ts) before HQ fills up. It compares two lines with the same remote. If the Runner passes, the Corp must be able to finish next turn. If the Runner steals, a second agenda in HQ can justify the trade when the Corp can pay for both attempts and two runs would cost at least four clicks of basic income beyond the Runner’s bank. Without that follow-up, an unadvanced agenda can still take a setup turn away from a list with economy, access or break tools left. The run must cost the Runner a click and the equivalent of at least two more clicks of funding. Revealing the attempt by advancing requires a follow-up or a threat to win. These plays rank below a ready score, strong income and urgent defense. The Corp never uses this exception to give away the winning point.

The estimate counts the repeating credit cost of breaking end-the-run ice separately from search costs, damage, tags and ice that can be clicked through. It subtracts visible run funds and estimates the chance of a single run event from unaccounted copies and the sizes of the grip and stack. The [income hints](ai/runEconomy.ts) distinguish Overclock’s up-front funding, Clean Getaway’s payout before the steal and Bravado’s payout after the run. This is a forecast. The Runner can still find new income or another way through.

An already iced R&D can deserve a spare layer if the Runner has multiaccess or a winning steal. Hard checks how much the whole route would cost after paying for installation and reserving HQ’s rez credits. It asks for at least two more credits of pressure and skips this extra priority if removing the ice from HQ could give up a winning steal.

The [Runner](ai/runner/closing.ts) estimates what fraction of the remaining agenda copies would win immediately on a steal, conditional on finding one. It subtracts publicly accounted copies and budgets for printed steal costs after paying for the run. It also counts agendas the Corp could score to win, with less weight because the Corp still needs a scoring window. An unchecked advanced card takes precedence over this second consideration. The bonus applies to fresh HQ or R&D access. A mandatory replacement that only trashes or reveals cards gets no such bonus.

With Beatriz or Eru, the Runner prices the ice on the approached server and the accesses in R&D separately. It checks the activation clicks, extra access threshold and exposure to tag punishment. A retained top card limits the value of a second R&D breach while the successful run still counts for the original central.

When only the Runner can win on one of the agendas it could afford to steal, Hard checks how many cards the proposed run can actually access. If a single blind access would cost money or leave a thin grip, a list with a deeper breach available can save up for that run or contest a remote. A basic run cannot use Conduit’s counters. Hard checks the actual event, whether a once-per-turn bonus is still available and whether the Runner would accept Rotary’s tag. The ordinary run valuation and checks for lethal damage still apply.

### Defending a score

Before committing to an agenda, fixed Hard Skirmish [compares scoring with defending a central](ai/corp/tempo.ts). Ordinary installs, same-turn acceleration, operations that install with counters and operations that score themselves use the same comparison. Reclaiming a stolen agenda also raises the number of points the Runner needs to win. It projects the agenda, operation, accelerator and planned covering ice leaving their current zones, then reserves mandatory advances and tool costs. R&D uses the original count of known cards outside the deck. Recovering a card subtracts just that copy from Archives.

The Corp keeps an immediate winning score. Otherwise it checks whether a winning steal is possible on a reachable central. A credit can keep a stop affordable. If the conditional win chance is at least 75%, or an install short of victory concentrates HQ to at least a 50% chance of hitting an agenda, it can spend the click on a legal, affordable layer that actually stops the projected run. An ordinary nonwinning steal alone does not justify delaying the score. The policy leaves paid choices and follow-up advances alone. It does not guarantee the Runner will choose that central or model the next turn's draws.

[Remote and central defense](ai/corp/defense.ts) price one visible bypass or removal against the remaining layers and root upgrades. The Corp pays the rez fee even if the Runner trashes that ice. A fresh Flyswatter purge clears virus discounts before the encounter. A visible search or heap swap can bring in a matching breaker or a hosted answer to a single layer. When a draw during a delayed install makes the planned ice breakable, the Corp can still install it to tax the run.

Hard uses the same forecast when choosing ice for a scoring remote. It counts visible rez modifiers and can pass on a payable outer break to keep an inner stop funded over an agenda. When choosing a first layer with alternatives in HQ, it discounts an apparent stop by the chance of an affordable matching program in the grip. The estimate samples unseen copies without replacement from grip and stack. It allows two basic credits after installing and running. It ignores tutors in hand, memory constraints and the Runner's preferences. This estimate alone cannot veto an ordinary scoring attempt.

In ordinary play, a funded Corp can draw for cover when a cheap HQ breach threatens several agendas or the winning points. It checks the hand limit, remaining R&D, visible extra accesses and how much the Runner can pay. A useful ice install can still come first. When recovering cards from Archives, the Corp weighs a refill or a playable defense against more income. It avoids funding an extra layer on an empty remote when it cannot afford to rez that ice even after taking credits for the rest of the turn.

For a normal breach the Corp [calculates two probabilities](ai/corp/agendaRisk.ts). The first is the chance of accessing at least one agenda. The second is the chance of reaching the Runner’s goal if all accessed agendas are stolen. With two agendas and two operations in HQ, two accesses hit at least one agenda in five of six possible pairs. If both are needed for the win, only one pair wins. A server with a lower hit rate can still be the more urgent defense.

HQ uses the actual hand after removing a proposed ice install. R&D uses the starting list minus cards in known zones, including both score areas. Hard fixes remembered cards at their known positions, including any below the access window, then samples the unknown slots without replacement. If the list is missing or inconsistent the Corp falls back to ordinary priorities. Archives and remote roots expose their known agendas. Potential access counts include visible bonuses and a declared run source. The Corp cannot predict an unseen event in the grip, a future bypass or a decision to spend optional counters. These odds assume a successful normal breach and do not model every steal cost, replacement effect or mid-breach shuffle.

The Runner tracks which installed cards it actually accessed. If a successful run left a single unknown card unchecked, it can try that server once more this turn. The usual estimates for damage, ice and credits still apply. Malandragem exposes its bypass choices to the pilot so it can spend a counter before paying to break ice.

Both Hard pilots [budget break discounts](ai/breakDiscounts.ts) over the known ice. [Card definitions](engine/cards/README.md#public-estimates-for-bots-and-hints) supply the amount, payment, timing and target. The policy compares each breaker’s pump and break costs after applying combinations of tools. It can save Leech or Devil Charm for a more expensive pump, or reserve an Endurance activation for the next layer. Botulus only helps on its host and Boomerang on its marked ice. A paid break or a free Botulus break can unlock Poison Vial.

The Runner checks affordability again on reaching the ice and can change plans if credits ran short. Audrey v2 needs both virus counters and cards from the grip to cover a strength gap. A reduction like Leech can save a card. At equal credit cost the planner prefers to keep more cards, then use fewer activations. Unknown ice gets no assumed discount. This estimates the cost of fully breaking known threats. Taking a subroutine and accepting a tag to remove ice remain separate tactical choices.

The Corp checks whether two layers that appear free individually would exhaust a shared tool, allowing for installation and rez costs. Before leaving an agenda out through the Runner’s turn it can also price one visible Simulchip trade. It looks for a spare program, enough memory and a breaker in the heap, then prices the new route including installation. It cannot see a breaker waiting in the grip.

### Adapting to a deck

The [opponent estimate](ai/opponent.ts) subtracts publicly accounted copies from the registered list. A faceup discard can exhaust a one-copy splash. A facedown discard proves nothing, and a card returned to a hidden zone becomes possible again. A possible card may be in any eligible hidden zone. The count alone cannot locate it.

The Corp estimates whether the Runner could have a multiaccess event from the remaining copies and public grip and stack sizes, sampling without replacement. It checks price and restrictions, including flexible targets such as Jailbreak. Only the strongest applicable event nudges protection of a central with vulnerable agendas. Actual breach odds still use the visible rig and declared run source. Before leaving an agenda out, the Corp prices a possible breaker fetched by an installed Self-modifying Code, including search, memory, installation and breaking through the whole route. A single search cannot fetch two different breakers.

Hard Skirmish compares the whole route before and after stacking ice. The budget accounts for the install fee and the basic credits left this turn. Even a payable outer layer can leave the Corp unable to rez the inner stop. Decks that earn money or advancement from multiple protected remotes can still cover a remote for that payoff. When a central is cheap to enter, credible extra accesses or a possible winning steal increase the value of a second layer that raises the cost of passage.

When a long agenda needs two advances on the install turn, Hard can take a narrower scoring window. It looks for multiple agendas in an accessible HQ, weighs likely extra accesses, and requires a remote that costs more than both the HQ route and the Runner’s current credits. It must still be able to pay for defense and finish next turn. This exception excludes a winning steal. A burst of income or a new breaker can still beat the estimate.

At approach, if only one of two consecutive ice can be rezzed, Hard can pass a layer the Runner can afford to break for less than its rez price. The next layer must have an end-the-run subroutine and remain a stop against the intact rig, including available searches and heap trades. This uses the current rez quote and estimates surcharges on the next ice.

The Runner prioritizes a breaker for an exposed stop. When preparing for unknown ice it favors breakers that cover more of the remaining ice and estimates how much the Corp can afford to rez. This treats installations as a sample, even though a player can deliberately choose the worst matchup. The Runner also checks whether tag punishment, ambushes and damage on theft are possible, including imported cards, advancement counters, activation costs and whether stealing would win immediately.

[Draw decisions](ai/runner/draw.ts) use the same access and theft estimates as running. The Runner allows for the card spent to play a run event, core damage as a cost and cards drawn on success. A playable Jailbreak can replace itself before access. A possible Blood in the Water can make a small grip a scoring opportunity. Count the Corp’s credits and the two clicks left after installing from HQ. For unknown remotes the estimate considers affordable traps and damage from a nonwinning steal. An absent Urtica Cipher no longer imposes a second, fixed risk penalty at this step.

[Tag decisions](ai/runner/tags.ts) consider exposed resources, cards in hand that need a clean turn, tag-based Runner strategies and the Corp’s remaining payoffs. Removing one of several tags leaves resources vulnerable. When a full clear would take too many clicks including basic credits, leave room to play income first. A tagged Runner with fewer than two credits and at most three cards also values drawing when at least a quarter of the remaining stack is run or economy events. This is a measure of deck composition. It does not assume a particular draw will be playable. The [same counting routine](ai/remaining.ts) supplies the Corp’s R&D estimate. It checks the visible zones against the starting list and the size of the draw pile.

At every difficulty the Runner trashes Trickster Taka when asked to take an upkeep tag. This choice comes after the last chance to clear the tag with a basic action. The Corp can play damage operations or even trash the companion before the Runner spends those credits. Clearing the tag next turn also costs a click and two credits. The choice follows the card’s `optional` upkeep hint with a tag cost and leaves the normal spending of hosted credits during runs unchanged.

With no registered list, Hard scouting remembers the most copies seen together, so repeated accesses to one card do not inflate the count. Minimum observed imports bound remaining influence from above. The estimate also applies faction and copy limits and requires a relevant reveal or faction evidence before taking precautions. Missions and Heists skip ordinary scouting.

During a multi-card breach the Runner reserves public steal fees before spending credits on optional trashing. Deep Dive and visible Archives steals use the value of the agenda when stolen, including Project Vacheron’s immediate points from Archives. The Runner can take a winning agenda before spending a limited payment on another card.

The Corp checks its own asset supply before spreading out. The current heuristic requires at least two remote payoffs and at least one asset per two ice. A leaner deck can still play those payoffs. With Deep Dive or Chain Reaction in hand, the Runner checks the cost of the remaining centrals together and saves a click for the event. The Runner’s view includes successful centrals this turn, even if an empty Archives resolved without a decision. The planner can leave that run until last.

### Defending a scoring turn

In Hard open-list games, the Corp compares a scoring line with the Runner's next breach. Count the cards that leave HQ, credits spent, the agendas that return to R&D and the points each player would have. Preserve a win this turn. Otherwise consider a credit or affordable ice when it changes whether the Runner can get through. Use installed tools for concrete routes, including a run on Archives or HQ that breaches R&D. Remaining multiaccess events in the Runner list add pressure without assuming a particular grip.

For a recycling accelerator, use the same payment calculation before committing and at the selection prompts. Spend only enough agendas for the remaining counters. Prefer eligible facedown agendas in Archives, preserve a follow-up score from HQ when possible and compare the chances of exposing a winning agenda in HQ and R&D. Emergency recycling during a run has its own policy. At a filter, value the first source of damage on a score or steal in a damage deck, discounted for the Runner's remaining automatic draws. An immediate win still takes precedence.

### Choosing what to draw

In fixed Hard Skirmish the [Corp](ai/corp/research.ts) compares the cards actually shown by a filter. AU Co. tests each pair with the same scoring and tag-damage searches used for play. An extra agenda can go to Archives if the Corp can stop the run or has enough active recycling capacity after covering prior commitments. Otherwise the Corp prefers to protect it. The comparison uses the current bank and known cards, with no assumed help from a blind draw.

On a run the Corp puts agendas behind non-agendas. When arranging R&D before the mandatory draw, it can reserve a card for a funded install from R&D. It compares the Runner’s visible multiaccess and remaining run events on HQ and R&D, then considers the optional draw. Leaving a non-agenda on top can protect one access. Drawing the agenda can protect against a deeper breach. The adjacent offer from the same source can reuse the order, including the implicit last card. Fixed Hard also retains justified positions across later offers and checks which card an optional draw would expose after the mandatory one.

[Draw counts](ai/corp/drawCount.ts) use the Corp’s registered copies minus known zones. Kingmaking can dig through a full HQ for a winning point, but stops if it already has that point. A pending HQ breach can justify drawing past hand size if R&D has a lower agenda concentration. A draw bundled with another effect keeps its own decision. See the [matched examples](OPTIONAL_CHOICES.md#rd-filtering-ordering-and-draws).

### Damage, recycling and protected remotes

Hard Skirmish budgets optional turn-start filtering against HQ space and the mandatory draw. When R&D has at most three activations left, both the kept cards and the mandatory draw must fit. Cohort Guidance Program can use a spare card in Archives to advance, preferring to leave agendas facedown. Before trading a card from HQ it checks the remaining draws and keeps the pieces of a damage finish.

With Spin Doctor active, Hard can discard surplus agendas and draw through a flood if R&D is deep enough. [Hand recovery](ai/corp/recycling.ts) compares the best known score before and after each selection, using three clicks, the current bank and no assumed draw. That can keep a more valuable agenda, its accelerator or a spare one-pointer for Kingmaking. A discarded agenda can still pay for Moon Pool. A card shuffled into R&D cannot. Existing Archives agendas and pending selections count against the same recovery capacity. For direct shuffles from HQ, such as Sprint, a winning score takes priority over clearing HQ.

Spin Doctor can leave an agenda for a protected Regenesis, an immediate Kakurenbo score or a Moon Pool line that needs it. An attack on Archives or the Doctor, or an empty R&D, can force the rescue. Moon Pool counts only the counters still needed before trashing more agendas from HQ. Before a winning HQ breach it can instead hide the smallest group of agendas that minimizes defeat risk, including on multiaccess. These forecasts cover a single scoring turn and cannot predict a change in the board during the Runner’s turn.

The [scoring search](ai/corp/scoring.ts) can spend a click to install a recycling asset from HQ, pay its rez cost and convert spare agendas into counters on the same turn. The target itself and faceup Archives cards contribute nothing. Pending selections and facedown agendas count against the same capacity. A fast score that would flatline the Runner ranks above an ordinary score. The Corp counts printed score damage, the Runner’s copies of Sting, tags for Orbital Superiority and affordable first-agenda triggers. It reserves advancement and accelerator costs before counting an unrezzed asset. Either psi result on See How They Run deals one damage.

The [damage search](ai/corp/tactics.ts) checks up to three operations on Hard. It tracks remaining clicks, credits, tags, grip and individual card copies after each hit. Mindscaping can use a tag before End of the Line spends it. Before spending the last tag for a hit the Runner can survive, Hard checks what the damage buys. A smaller grip can make Blood in the Water immediately scorable or put a score trigger in flatline range. The forecast pays the operation’s cost, removes its tag and excludes it from the remaining hand. The pilot checks again after the damage resolves. A spare click can fund the extra tags on a legal terminal operation at threat 3. It can earn missing credits or draw for a single lethal operation if a copy remains in its own R&D and there is time to play it. Prevention can still save the Runner.

In open play, Hard counts tags it can force. A Runner can trash a charged Trickster Taka, and a self-tag run can leave time to clear. Neither justifies spending the last tag. Hard counts a terminal tag operation only if the menu offers it and the remaining credits and clicks cover it. It prices a second hit using the remaining bank plus up to two basic credits next turn. It looks for at least two forced tags and more draws than fit after a fast clear, including visible tag removal tools.

The recovery estimate includes extra cards from installed basic draw effects. For a draw on trash such as Steelskin Scarring, expected extra cards equal the draw amount times the damage times remaining possible copies divided by the size of the grip and stack together. This assumes a random unseen pool. The Corp receives no private grip contents or stack order. The Runner can still spend hosted credits, sacrifice a companion, draw with another effect or accept tags.

A Corp with enough assets and operations that reward protected remotes can fill an iced server or put the first ice over a root before taking income. It reserves the operation's click and credits. Empty protected servers do not count. The benchmark records scoring actions, scores installed that turn, the most occupied protected remotes at a Corp turn end, and basic credit clicks with an agenda in HQ and at least ten credits. These counts depend on game length.

In Hard Skirmish, the decision to keep building [changes with the board](ai/corp/strategy.ts). Three occupied, iced remotes already give Fully Operational four payouts. Beyond that point, prioritize scoring and central defense unless a protected-remote advancement operation is still available in HQ or R&D. Reconsider after losing a remote, spending the last copy or recovering one. A replaceable income asset can still make way for an agenda.

For an ordinary install, Hard budgets both the rez and the remaining advances. Spare clicks can earn basic credits. Built to Last needs an initial credit and pays only on the first advance, so an agenda that already has counters gets no second refund. When the score would take an extra Runner turn, Hard Skirmish will usually wait for income. It can still move an agenda out of a flooded or exposed HQ, or race when R&D runs low.

A mandatory discard or Hansei Review can keep a tool that makes a score possible even without Spin Doctor. When returning a card to R&D, the Corp can set aside a delayed install operation if it lacks ice or a worthwhile target. A short agenda alongside an advanceable ambush can still make that operation useful.

The [advanced install planner](ai/corp/advancedInstall.ts) reads the source, counters and timing from each operation. It prices the whole play using the action menu's click and credit costs.

- Kakurenbo can rescue an agenda in Archives, including a score with no clicks left. For a longer agenda it looks for a funded scoring remote. Moving a card from HQ through Archives normally costs the same clicks as installing and advancing twice. The planner does this for an outside-HQ reward such as Stoke the Embers. It chooses again after Archives turns facedown because card handles change. Moon Pool cannot recycle the target to advance itself.
- Before playing Mitosis, the Corp checks whether an existing remote can already protect a normal install on the same scoring schedule. A new remote needs a spare click for ice and enough money to rez and finish. It prices the Runner's visible tools and checks affordable breakers still possible in the registered list. A short agenda needs an additional reason to spend the double, such as an ambush that uses the counters. A second install can also set up income. On Hard, the Corp projects HQ after the asset and the planned ice leave it. It skips the asset if that increases the chance of a winning steal on an affordable breach to at least half. A nested install must leave the planned protection available. Each card's scoring restriction expires with the turn.

Reproduce the [Kikai and Crunchums comparison](CHECKS.md#kikai-and-crunchums--december-7-2026) from `game/`. The Runner stays on the original policy. The four extra lists pass normal validation and exist only in the paired benchmark.

```sh
previous=$(mktemp -d)
git -C .. archive da38428f game ':!game/public' | tar -x -C "$previous"
export BASELINE="$previous/game/ai.ts" SEATS=corp CORP_REVIEW=1
duo=nrdb92328,nrdb99046
CORP="$duo" ./with-bun bun bench/paired.ts 16 asset-holdout
CORP="$duo" ./with-bun bun bench/paired.ts 32 tandem-fresh
CORP="$duo" ./with-bun bun league.ts evaluate tandem-league 16 baseline,baseline new,baseline
EXTRA_ENGINES=1 CORP=bench-sting,bench-reaper_function,bench-nico_campaign,bench-regolith_mining_license \
  ./with-bun bun bench/paired.ts 12 tandem-transfer
CORP="$duo" PERTURB=1 ./with-bun bun league.ts evaluate tandem-mix 16 baseline,baseline new,baseline
./with-bun bun league.ts evaluate tandem-stock 4 baseline,baseline new,baseline
```

### Asset income and tag pressure

Hard Skirmish considers the ways a Runner can avoid a tag. For a Corp with tag payoffs, passing Virtual Service Agent costs at most the two credits and one click for a basic clear. Price a cheaper decoder break when one is available. Breaking with another tool still leaves the pass trigger, so the planner preserves that tool for the next layer. The Corp adds pressure for a tag that could pay to stop the run once on a different server, provided the asset is already active or the rez budget covers it. This is an estimate. It does not promise a hard stop or assume a Runner will clear every tag.

The resource trash action quotes its additional HQ payment from the engine. Hard declines if the price would force an agenda into Archives. For a scoring attempt, it can reserve the cost of rezzing a click-refund asset and all remaining basic advances when the repeat trigger can be reached in time. It rechecks optional single-card draws individually so there is room for the mandatory draw. An effect that offers a separate reorder can still put a useful card on top. The [card hints](engine/cards/README.md) describe those effects independently of deck name or identity.

To reproduce [the asset tests](CHECKS.md#zomzraft-and-asset-heavy-corps--december-7-2026) from `game/`, freeze the earlier Hard pilot and keep it on the Runner side. The extra asset lists change one playset each and pass the normal deck validator. They are available only in the benchmark.

```sh
previous=$(mktemp -d)
git -C .. archive c0ce536f game ':!game/public' | tar -x -C "$previous"
export BASELINE="$previous/game/ai.ts" SEATS=corp CORP_REVIEW=1
assets=nrdb92415,nrdb92328,nrdb99046,blackout,adv-nbn
CORP=nrdb92415 ./with-bun bun league.ts evaluate corp-review 8 baseline,baseline new,baseline
CORP=nrdb92415 ./with-bun bun bench/paired.ts 6 corp-transfer
CORP=nrdb92415 ./with-bun bun bench/paired.ts 24 corp-asset-recheck
CORP="$assets" ./with-bun bun bench/paired.ts 16 asset-holdout
CORP="$assets" PERTURB=1 ./with-bun bun league.ts evaluate asset-mix 8 baseline,baseline new,baseline
EXTRA_ASSETS=1 CORP=bench-palisade,bench-b_1001,bench-virtual_service_agent,bench-federal_fundraising \
  ./with-bun bun bench/paired.ts 12 asset-transfer
./with-bun bun league.ts evaluate asset-stock 4 baseline,baseline new,baseline
```

With `CORP_REVIEW=1`, `review.flatline` records the projected final cause, including the source, damage, grip and tags when available. League reviews count tags given, tags attributed to ice, basic tag clears, credits entering the Corp pool from assets, basic credit actions and accepted optional draw prompts. A positive asset payout is gross income. Basic clears exclude tags removed by other effects. Treat these counters as diagnostics because game lengths and opportunities vary.

### Reviewing remote defense

Run from `game/`. The [remote evaluator](bench/remoteReview.ts) follows each physical agenda from its first handoff to the Runner. It records a theft that turn or a score on the next Corp turn. A stop means the forecast sees no way through one layer with the visible tools it models. A high tax can also deter a run. The evidence includes turns when the Runner went elsewhere. Both pilots are evaluated with the same current forecast, including the baseline.

For each window, `toll` estimates repeatable break costs. `contested` records a run on that server and `runnerAfter` gives the bank at the next Corp turn, including any money the Runner earned back. A game that ends immediately has no next bank. After a steal, `followUp` identifies the first different agenda the Corp scored over its next two turns. The window measures outcomes. A later score alone cannot establish whether a jam caused it.

```sh
previous=$(mktemp -d)
git -C .. archive e0156a0c game ':!game/public' | tar -x -C "$previous"
export BASELINE="$previous/game/ai.ts" CORP_REVIEW=1 REMOTE_REVIEW=1 EXTRA_SCORING=1
./with-bun bun league.ts evaluate lane-fresh 6 baseline,baseline new,baseline > /tmp/remote.jsonl
PERTURB=both ./with-bun bun league.ts evaluate lane-remix 6 baseline,baseline new,baseline > /tmp/remote-remix.jsonl
```

`remotes.choices` counts ordinary remote ice placements with an agenda in HQ and multiple legal options. `missedStops` counts those where another option on that server would stop the projected run with the credits available immediately. It cannot say whether a different server, later income or a more expensive ice would win the game. See the [paired results](CHECKS.md#remote-defense-and-hq-recovery--december-7-2026).

### Comparing purge timing

From `game/`, freeze the old Runner and compare the two Corp policies on the same deals. [Nine additional lists](bench/virusLists.ts) put the purge tools and their targets in the league when `EXTRA_VIRUS=1`. The first two runs cover 42 Corp and 34 Runner lists. The last repeats 80 matchups with a higher concentration of viruses and purge effects. Pair the winners by seed and verify the substitutions match. Use `SHARDS` and zero-based `SHARD` to split the same runs across workers.

```sh
previous=$(mktemp -d)
git -C .. archive 325490a7 game ':!game/public' | tar -x -C "$previous"
export BASELINE="$previous/game/ai.ts" EXTRA_SCORING=1 EXTRA_DAMAGE=1 EXTRA_VIRUS=1 CORP_REVIEW=1
./with-bun bun league.ts evaluate reload-virus 2 baseline,baseline new,baseline > /tmp/purge.jsonl
PERTURB=both ./with-bun bun league.ts evaluate reload-virus-mix 4 baseline,baseline new,baseline > /tmp/purge-mix.jsonl
CORP=mavirus-jinteki,mavirus-hb,sandbox-hb,knowledge-jinteki,adv-weyland \
RUNNER=conduit,spar-anarch,spar-shaper,adv-anarch,adv-criminal,adv-shaper,snowmelt,depthsounder,nrdb99237,nrdb98898,nrdb92519,heliamphora-shaper,nihilist-anarch,hantu-anarch,chisel-anarch,tranquilizer-criminal \
./with-bun bun league.ts evaluate restart-virus 30 baseline,baseline new,baseline > /tmp/purge-tools.jsonl
```

### Replaying the contest comparison

For the [contest and Nightshift results](CHECKS.md#contesting-the-scoring-remote--december-7-2026), freeze the old pilots and use the same engine for both seats. The first two runs cover 38 Corp and 29 Runner lists. The next two concentrate on three versions of Nightshift. The last checks the base Nightshift list with both decks changed on fresh seeds. Compare winners by seed, checking that both sides received the same substitutions in each pair.

```sh
previous=$(mktemp -d)
git -C .. archive 82c799d4 game ':!game/public' | tar -x -C "$previous"
export BASELINE="$previous/game/ai.ts" EXTRA_DAMAGE=1 EXTRA_SCORING=1 CORP_REVIEW=1 REMOTE_REVIEW=1
./with-bun bun league.ts evaluate contest-sequel 2 baseline,baseline new,baseline baseline,new new,new > /tmp/contest.jsonl
PERTURB=both ./with-bun bun league.ts evaluate contest-sequel-mix 4 baseline,baseline new,baseline baseline,new new,new > /tmp/contest-mix.jsonl
export RUNNER=nightshift,nightshift-friend_of_a_friend,nightshift-rotary
./with-bun bun league.ts evaluate night-future 12 baseline,baseline baseline,new > /tmp/night.jsonl
PERTURB=both ./with-bun bun league.ts evaluate night-future-mix 24 baseline,baseline baseline,new > /tmp/night-mix.jsonl
RUNNER=nightshift PERTURB=both ./with-bun bun league.ts evaluate night-recheck-mix 60 baseline,baseline baseline,new > /tmp/night-recheck.jsonl
```

For the narrower experiment we temporarily logged the first chosen “Force a costly contest” decision per seed. Match it to `remotes.windows` by turn, server and agenda. Compare those same deals against a copy with `forceContest` returning false, leaving every other decision rule in place. Count basic draws and play or install actions on that Runner turn only. Compare ending credits only when both games reached the next Corp turn.

### Reviewing optional choices

Cards describe the offer in `ai.optional` or `ai.optionalRun`. Only a marked question uses that hint. A different card may be asking about the same target. The Runner compares optional runs with the usual server forecasts and bypass costs with the cost of breaking normally. Companion upkeep checks the grip after payment and whether the remaining deck can spend the credits. Before accepting a tag, the Runner budgets clicks and pool credits for a clear, reserves steal costs and compares its own tag plan with known Corp payoffs. Hard uses both registered lists and public information about spent cards. Other difficulties use the information available to their seat.

[Paid pressure](ai/corp/pressure.ts) compares the clear with and without the offer. Access traps use the Runner’s remaining clicks. Terminal tags use a fresh four-click turn and can bring charged start-of-turn tools into play. The Corp checks which tag payoffs it can afford, which have targets and which still have copies in R&D. Cards that reward playing tagged weaken the case for spending on cleanup pressure alone. An ordinary resource can be worth defending even without a damage threat. The forecast uses public cards and registered counts. It does not try to reconstruct the grip or assume a specific draw.

Hard uses the same decision before funding a terminal operation, when planning a follow-up to damage and at the payment prompt. The last check starts with the tags that actually landed. It keeps money for a reachable score or a defense that stops a winning steal. An immediate flatline takes priority. Nonlethal damage still taxes the grip, and some core damage can force a choice between losing hand size and losing clicks. A shared payout can be declined separately from the initial gain if it funds a full clear or a winning breach.

The Corp checks the Runner’s actual pool before paying to drain it. For temporary ice rezzes it checks the value of the threatened server, the ice already online, the cost of a normal rez and whether a breaker search can defeat the existing defense. The card implementation still controls which options are legal.

Run `EXTRA_DAMAGE=1 EXTRA_SCORING=1 OPTIONAL_REVIEW=1 ./with-bun bun league.ts evaluate optional-audit 3 new,new` in `game/`. Each game’s `optional` array records the current Hard pilot’s boolean answers, seat, turn, focus, message key and whether the selected plan used the generic yes score. External baselines need their own instrumentation. A specific veto may already have screened some of these prompts. The [prompt inventory](OPTIONAL_CHOICES.md) separates the two seats and records the limits of this audit.

### Reviewing surviving hits

With `CORP_REVIEW=1`, compare `review.upkeepOffers` and `review.upkeepAccepted` to distinguish optional tag prompts from tags the Runner actually agreed to take. A companion can also spend down its credits before the prompt.

`review.lastTagHit` records the first operation in a game that spends the final tag against a grip at least as large as its printed hit. It records the starting grip, whether a late upkeep tag was plausible, and basic draws and clears on the following Runner turn. The optional `next` field gives the tag count, grip and presence of another copy in HQ at the next Corp action. A missing next action can mean the game ended first. An operation in HQ may still be unaffordable.

Set `EXTRA_DAMAGE=1` to add [14 validated Runner variants](bench/damageLists.ts) to the ordinary league. The substitutions move tag costs, self-tag runs and recovery effects between decks. Use the same prefixes, opponents and perturbations on both policies. Compare the whole sample before conditioning on which games fired a hit.

### Testing alternate access

Set `EXTRA_ACCESS=1` to exercise alternate R&D routes. This includes the same two Eru variants as `EXTRA_DAMAGE` plus two Shaper decks with Beatriz. Enabling both flags still counts each list once. To compare just these four variants against a fixed Corp, set `BASELINE` to the previous pilot’s absolute `game/ai.ts` path and run from `game/`.

```sh
RUNNER=spar-shaper-beatriz_friere_gonzalez,adv-shaper-beatriz_friere_gonzalez,docklands-eru_ayase_pessoa,adv-anarch-eru_ayase_pessoa \
  EXTRA_ACCESS=1 EXTRA_SCORING=1 CORP_REVIEW=1 ./with-bun bun league.ts evaluate central-shortcuts 15 baseline,baseline baseline,new
```

### Reviewing Corp losses

Run these comparisons from `game/`. The Corp receives the Runner list used for that deal, including substitutions. The opposing Hard Runner stays fixed. Both seats use their own projections throughout.

```sh
previous=$(mktemp -d)
git -C .. archive 01ee7485 game ':!game/public' | tar -x -C "$previous"
export BASELINE="$previous/game/ai.ts" CORP_REVIEW=1
./with-bun bun league.ts evaluate corp-review 8 baseline,baseline new,baseline > /tmp/corp-review.jsonl
PERTURB=1 ./with-bun bun league.ts evaluate corp-adapt 4 baseline,baseline new,baseline > /tmp/corp-adapt.jsonl
SEATS=corp ./with-bun bun bench/paired.ts 6 corp-transfer > /tmp/corp-transfer.jsonl
SEAT=corp ./with-bun bun bench/archetypes.ts 12 corp-probes > /tmp/corp-probes.jsonl
```

In league evaluation, [the review](bench/corpReview.ts) counts direct installs, ice rezzes, passed ice rez opportunities and Corp turn ends. A flooded HQ has at least two agendas occupying at least half the hand. A waiting turn ends with an agenda in HQ and none installed. The final server and its ice come from the winning agenda and the final board. Examine the action trace before attributing a loss to either signal. For example, set `TRACE=corp-review/adv-weyland/snowmelt/4 CORP=adv-weyland RUNNER=snowmelt` on the first league command.

In paired play, the same flag adds a third replay when the Corp result changes. At the first disagreement it takes the original move, records that move in memory and resumes the new policy. If `revertedWin` differs from `afterWin`, that single intervention changed the winner in the revised line. Later decisions can also matter. The paired seeds use hyphens and the league seeds use slashes.

### Replaying Nightshift and checking other decks

Compare each Runner with the previous open-list Hard pilot. The first two samples keep the original closed-list Corp to reproduce the losses. The other samples keep the previous open-list Corp. The league’s `baseline` seat accepts a frozen policy via `BASELINE` and gets the opposing list actually used for each deal.

```sh
# Run from game/
previous=$(mktemp -d)
fixed=$(mktemp -d)
git -C .. archive 0b7a4edd game ':!game/public' | tar -x -C "$previous"
git -C .. archive 621d8a17 game ':!game/public' | tar -x -C "$fixed"
export BASELINE="$previous/game/ai.ts" SEATS=runner
RUNNER=nightshift OPPONENT_POLICY="$fixed/game/ai.ts" ./with-bun bun bench/paired.ts 6 open-transfer
for sample in a b c; do
  RUNNER=nightshift OPPONENT_POLICY="$fixed/game/ai.ts" ./with-bun bun bench/paired.ts 12 nightshift-recheck-$sample
done
RUNNER=nightshift ./with-bun bun bench/paired.ts 36 flow-night
./with-bun bun bench/paired.ts 6 flow-transfer
PERTURB=1 ./with-bun bun league.ts evaluate flow-custom 3 baseline,baseline baseline,new
unset BASELINE SEATS
```

See [Nightshift results](CHECKS.md#hard-runner-draw-and-tag-decisions--december-7-2026) for how often the first choice mattered and which games changed winners.

### Testing open decklists

Run from `game/`. [Paired play](bench/paired.ts) compares each seat against the same archived opponent. In [scouting](bench/scouting.ts), `CONTROL=closed` removes only the selected seat’s registered list while keeping its public observations. In [league play](league.ts), `closed,new` withholds the list from the Corp and `new,closed` withholds it from the Runner. Compare each with `new,new` on the same seed. With `PERTURB=1` each deck swaps three playsets for legal alternatives of the same type, agenda value and icebreaker status.

```sh
prior=$(mktemp -d)
git -C .. archive 621d8a17 game ':!game/public' | tar -x -C "$prior"
BASELINE="$prior/game/ai.ts" ./with-bun bun bench/paired.ts 6 open-transfer
CONTROL=closed OPPONENT_POLICY="$prior/game/ai.ts" ./with-bun bun bench/scouting.ts 10 open-holdout
STOCK=1 CONTROL=closed OPPONENT_POLICY="$prior/game/ai.ts" ./with-bun bun bench/scouting.ts 3 open-stock
PERTURB=1 ./with-bun bun league.ts evaluate open-custom 3 closed,new new,closed new,new
```

See [open decklist checks](CHECKS.md#hard-skirmish-with-open-decklists--december-6-2026) for results and limitations.

### Comparing Hard policies across decks

Run from `game/`. The selected seat always plays Hard against the baseline at the requested difficulty. Both sides receive ordinary seat projections from the same current engine. For example, Malandragem’s public choice labels apply to both policies. The first command compares all changes against the pre-review policy. The other two isolate the expansion beyond the initial Leech planner.

```sh
old=$(mktemp -d)
control=$(mktemp -d)
git -C .. archive 49176e6 game ':!game/public' | tar -x -C "$old"
git -C .. archive 18e9056 game ':!game/public' | tar -x -C "$control"
BASELINE="$old/game/ai.ts" ./with-bun bun bench/paired.ts 6 architect-wide > /tmp/wide.jsonl
BASELINE="$control/game/ai.ts" ./with-bun bun bench/paired.ts 6 expanded-discounts > /tmp/discounts.jsonl
BASELINE="$control/game/ai.ts" EXTRA_DISCOUNTS=1 RUNNER='bench-endurance bench-poison_vial' ./with-bun bun bench/paired.ts 20 extra-discounts > /tmp/extra.jsonl
```

[The paired evaluator](bench/paired.ts) covers all 270 constructed combinations and the two compatible introductory pairs. Set `EXTRA_DISCOUNTS=1` to add two validated variants for cards missing from those lists. Arissana swaps Pantograph for Endurance in Open. MuslihaT swaps Pinhole Threading for Poison Vial in Standard. These variants only exist in the benchmark. Use `CORP`, `RUNNER` and `SEATS` to restrict a run, `CARD` to filter by card or identity and `OPPONENTS='medium hard'` to vary the baseline. Keep the same prefix to reproduce a deal. Change it for a fresh sample.

Each JSON line includes wins gained and lost, the seed and first differing move for each changed deal, and opportunity counts on the baseline path. The candidate sees each menu with its own memory updated from the actual move. On any disagreement a separate game determines the candidate outcome. Identical play needs no second run. Counts overlap. `discountAvailable` counts action menus with a charged or one-shot tool and `discountPlanned` requires a known layer where the planner would use one. `offers` breaks down live encounter menus by card. A changed decision on a menu containing a card can have another cause. Compare each seat separately because they can use the same deal.

For the [original Leech comparison](CHECKS.md#hard-ai-replay-review--december-6-2026), use the evaluator and candidate from `18e9056` against `872447e`, with `CARD=leech`, 20 samples and prefix `architect-leech`. The original full-library comparison used that same candidate against `49176e6`.

### Separating Corp and Runner changes

[The transfer comparison](CHECKS.md#changing-one-deck-at-a-time--december-7-2026) keeps the opponent pilot fixed and varies which list changes. Use one seed prefix for all four runs. Changing the prefix between runs changes the deals and substitutions. To repeat the original small sample, substitute `tandem-mix 16` for `cross-check 48`.

```sh
previous=$(mktemp -d)
git -C .. archive da38428f game ':!game/public' | tar -x -C "$previous"
export BASELINE="$previous/game/ai.ts" CORP_REVIEW=1
results=$(mktemp -d)
for side in '' runner corp both; do
  CORP=nrdb92328,nrdb99046 PERTURB="$side" ./with-bun bun league.ts evaluate cross-check 48 \
    baseline,baseline new,baseline > "$results/${side:-stock}.jsonl"
done
python3 bench/transfer.py "$results"/*.jsonl
```

`PERTURB=1` remains an alias for `both`. A side's three replacements depend on the seed and side alone. Each replacement keeps the copy count, card type, agenda points and icebreaker flag and must pass Open validation. It can change advancement requirements, breaker subtype, economy and the deck's path to victory. The engine sorts card IDs before shuffling, so even unchanged cards can move when a list changes. The old and new policies see identical starting conditions within each comparison.

Evaluation rows include the exact `swaps` for altered lists. With `CORP_REVIEW=1`, `offeredOperations` and `playedOperations` count each title once per game in ordinary Corp action menus. An offer says the play was legal. It may have had no useful target. The [report](bench/transfer.py) rejects incomplete pairs, duplicates and mismatched swaps. Its last line for each Corp compares the two policy gains on the same seeds. The approximate 95% intervals describe variation over those deals against a fixed Runner pilot.

### Measuring what a scoring operation buys

Run `./with-bun bun bench/routeReview.ts select-lists 15` from this directory. [The evaluator](bench/routeReview.ts) plays fixed Hard against fixed Hard on each constructed Runner and each test list with an advanced install operation. It emits one JSON line per deal, including the winner even when no operation was played. Set `CORP` to comma-separated list IDs to follow specific pilots. For the [paired Kikai and Weyland check](CHECKS.md#kikai-and-mitosis-weyland--december-7-2026), run `CORP=bench-mitosis-nrdb92328,bench-mitosis-spar-weyland ./with-bun bun bench/routeReview.ts twin-audit 150` at the baseline with the updated evaluator. Use zero-based `SHARD` and `SHARDS` to partition repetitions.

For each operation used, replay the seed up to its first play and remove that title's play options from then on. The card stays available for other purposes, including discards. Both seats make fresh decisions. The evaluator matches the targeted copy by its original hand or Archives slot and follows it through subsequent moves. Only the evaluator sees that physical identity. Compare `used` and `skipped` for the next action, turns to score or steal, resources at the end of the next Corp turn (or game end if earlier), final resources and winner. Each comparison includes any later uses of that operation. A deal with both titles can contribute to both comparisons.

`offers` records the furthest stage reached per title in each deal. An operation can appear in the menu (`offered`), have no conflicting agenda in play (`free`), have a relevant agenda (`target`), have time and a potential site or ice (`setup`), pass a rough printed-cost screen (`funded`), receive a positive policy score but lose to another action (`outbid`), or be used (`played`). The budget screen ignores actual ice strength, breakers and equally fast normal installs. A funded line can still be a bad play.

### Archives recovery and central defense

The default [route review](bench/routeReview.ts) still uses the original lists. `RECOVERY=natural` selects the ten lists containing Kakurenbo against all 15 constructed Runners. `RECOVERY=enriched` selects six [legal Corp variants and six Runners](bench/scoringLists.ts) with opportunities for sabotage or Stargate. It never inserts agendas directly into Archives. Run these sets separately. In each first-use pair filter for `id === "kakurenbo"` and `from === "discard"` to exclude HQ installs. Compare `before.archives` and `remainingArchives` with `before.toWin` to identify a rescue that removes a winning steal. These are point totals conditional on taking the agendas, before any later changes to Archives.

The first two commands measure an operation's contribution with the current pilot. The league commands measure a policy change with a frozen opposing seat. [Results and controls](CHECKS.md#archives-recovery-and-central-defense--december-7-2026) record which pilot played each sample.

```sh
results=$(mktemp -d)
RECOVERY=natural ./with-bun bun bench/routeReview.ts recover-natural 80 > "$results/natural.jsonl"
RECOVERY=enriched ./with-bun bun bench/routeReview.ts recover-mill 150 > "$results/mill.jsonl"
git -C .. archive 173fe11d game ':!game/public' | tar -x -C "$results"
export BASELINE="$results/game/ai.ts" CORP_REVIEW=1
EXTRA_SCORING=1 ./with-bun bun league.ts evaluate tempo-original 8 \
  baseline,baseline new,baseline > "$results/original.jsonl"
EXTRA_SCORING=1 PERTURB=both ./with-bun bun league.ts evaluate tempo-changed 8 \
  baseline,baseline new,baseline > "$results/changed.jsonl"
RECOVERY=enriched ./with-bun bun league.ts evaluate tempo-mill 80 \
  baseline,baseline new,baseline > "$results/pressure.jsonl"
```

### Comparing lower difficulties

These [matched trials](CHECKS.md#scoring-opportunity-costs-and-skirmish-difficulty--december-7-2026) keep the opposite seat at the previous fixed Hard. Only the fixed Hard seat receives a registered opponent list.

```sh
previous=$(mktemp -d)
git -C .. archive ca2040b3 game ':!game/public' | tar -x -C "$previous"
export BASELINE="$previous/game/ai.ts" CORP_REVIEW=1
EXTRA_SCORING=1 ./with-bun bun league.ts evaluate levels 2 \
  baseline-easy,baseline easy,baseline baseline-medium,baseline medium,baseline \
  baseline,baseline > "$previous/levels.jsonl"
EXTRA_SCORING=1 PERTURB=both ./with-bun bun league.ts evaluate levels-mix 2 \
  baseline-easy,baseline easy,baseline baseline-medium,baseline medium,baseline > "$previous/levels-mix.jsonl"
./with-bun bun league.ts evaluate access-check 2 baseline,baseline-medium baseline,medium > "$previous/access-check.jsonl"
PERTURB=both ./with-bun bun league.ts evaluate access-mix 2 \
  baseline,baseline-medium baseline,medium > "$previous/access-mix.jsonl"
```

### Checking scoring routes and the income pivot

From `game/`, freeze both previous pilots at the version before this change. [Twenty validated test lists](bench/scoringLists.ts) exercise Mitosis, Kakurenbo, both operations together, and income without an advancement payoff. `EXTRA_SCORING=1` adds them to either the league or the paired benchmark. The commands below isolate the extra lists, then run the unchanged stock league and the earlier altered Crunchums sample. Each old/new pair shares both decklists, shuffle seed and Runner pilot.

```sh
previous=$(mktemp -d)
git -C .. archive 91373eb8 game ':!game/public' | tar -x -C "$previous"
export BASELINE="$previous/game/ai.ts" CORP_REVIEW=1
results=$(mktemp -d)
extra=$(./with-bun bun -e 'import {scoringLists} from "./bench/scoringLists.ts"; console.log(Object.keys(scoringLists()).join(","))')
EXTRA_SCORING=1 CORP="$extra" ./with-bun bun league.ts evaluate select-lists 15 \
  baseline,baseline new,baseline > "$results/lists.jsonl"
EXTRA_SCORING=1 CORP="$extra" PERTURB=both ./with-bun bun league.ts evaluate select-remix 8 \
  baseline,baseline new,baseline > "$results/remix.jsonl"
./with-bun bun league.ts evaluate select-stock 6 baseline,baseline new,baseline > "$results/stock.jsonl"
CORP=nrdb99046 PERTURB=both ./with-bun bun league.ts evaluate outside-income 144 \
  baseline,baseline new,baseline > "$results/pivot.jsonl"
split=$(printf '%s' "$extra" | tr ',' '\n' | grep -E 'bench-(mitosis|both)-' | paste -sd , -)
EXTRA_SCORING=1 CORP="$split" ./with-bun bun league.ts evaluate split-holdout 28 \
  baseline,baseline new,baseline > "$results/holdout.jsonl"
for sample in "$results"/*.jsonl; do python3 bench/summarize.py "$sample" baseline,baseline; done
```

See [the comparisons](CHECKS.md#dynamic-corp-plans--december-7-2026) for per-route results. The original league-only `income-pivot` control is available at `91373eb8`.

### Testing deck and opponent adaptation

Run from `game/`. [The archetype benchmark](bench/archetypes.ts) pairs eight decks per side, including four validated variations that keep the base identity. By default it disables one side’s deck-style flags at a time. `CONTROL=scouting` instead disables the new opponent estimates on one side. Both controls retain ordinary tactical play. The report tracks whether signature cards reached hand, were playable and were played, plus basic Archives attempts and steals from set-aside cards. Each of those counts except run attempts is per game.

```sh
previous=$(mktemp -d)
git -C .. archive 55567e9 game ':!game/public' | tar -x -C "$previous"
./with-bun bun bench/archetypes.ts 10 style-holdout
CONTROL=scouting ./with-bun bun bench/archetypes.ts 10 read-holdout
BASELINE="$previous/game/ai.ts" SEAT=runner RUNNER='dive chain' ./with-bun bun bench/archetypes.ts 30 central-fresh
BASELINE="$previous/game/ai.ts" SEAT=corp CORP='horizontal hypoxia nrdb99046' ./with-bun bun bench/archetypes.ts 30 alternate-fresh
```

For [loss review](CHECKS.md#hard-ai-loss-review-and-deck-adaptation--december-6-2026), use `BASELINE="$previous/game/ai.ts"` in the paired commands above. Set `OPPONENT_POLICY="$control/game/ai.ts"` to keep the original targeted opponent, or `OPPONENT_POLICY="$old/game/ai.ts"` for the original stock games. Without that override the opponent uses the baseline. The evaluator checks observed copy counts against the actual list after ranking. The `reads` totals count games where the candidate saw each signal along the baseline path.

### Reviewing scouting decisions

[The scouting benchmark](bench/scouting.ts) switches off the use of opponent estimates for one seat while leaving observations and the opposing policy intact. It compares the first disagreement from the same history. When the winner changes, it replays the deal twice more. `skipFirst` uses the control action on that decision alone. `onlyFirst` uses the scouting action on that decision alone. Both fields report whether the evaluated seat won. Comparing the two helps distinguish a decisive choice from a change that sends later turns down different paths.

The evaluator audits registered counts and actual hand and draw pile contents **after** both choices are fixed. Only the evaluator sees hidden locations. The reported threats are possible explanations of a decision. Their presence does not prove causation. Use the per-pair `wonDeals` indices to match outcomes across revisions, including games where scouting no longer affects a choice.

```sh
# From game/. Keep the opposing pilot fixed in each sample.
prior=$(mktemp -d)
earlier=$(mktemp -d)
git -C .. archive a7387b1 game ':!game/public' | tar -x -C "$prior"
git -C .. archive 55567e9 game ':!game/public' | tar -x -C "$earlier"
review=$(mktemp -d)
git -C .. archive 8f01dda0 game ':!game/public' | tar -x -C "$review"
cp "$review/game/bench/"{probes,scouting}.ts "$prior/game/bench/"
for script in "$prior/game/bench/scouting.ts" "$review/game/bench/scouting.ts"; do
  OPPONENT_POLICY="$prior/game/ai.ts" ./with-bun bun "$script" 10 read-holdout
  STOCK=1 OPPONENT_POLICY="$earlier/game/ai.ts" ./with-bun bun "$script" 3 hidden-reads
  STOCK=1 OPPONENT_POLICY="$prior/game/ai.ts" ./with-bun bun "$script" 5 scout-transfer
done
```

Each command writes JSON lines. Set `SEAT=corp` or `SEAT=runner` to study one pilot. See the [matched scouting results](CHECKS.md#hard-ai-scouting-decisions--december-6-2026).

## Offline engine search

Use the [expert benchmark](bench/heist-expert.md) to compare the regular Architect pilots with a searching Runner, Corp, or both. Each searching seat compares up to five legal first actions across six plausible hidden deals. The ordinary pilots play through the opponent’s reply and a small model scores the next turn. If no alternative can still reach the support threshold, search stops early. All arms share the ordinary Heist route, loadout and prep jobs. The same pilot can play faction and advanced sparring. It runs offline only. Hints, live matches and difficulty settings are unchanged.

For individual losses, [the action probe](bench/heist-search.md) replays a known deal and varies one move and later randomness. Its hindsight wins are diagnostic. The [experiment log](bench/heist-proposals.md) records which larger searches and learned variants were retired and why.

The remote preparation planner prices a prospective rig with all existing programs still installed. It skips hypothetical programs that would exceed available memory. The normal installation policy can still decide to replace a program. This applies to Skirmish, hints and heists.

## Heist opening decisions

The Runner evaluates the three replaceable cards against the signature, the pin, and the job. In the Warehouse the Corp identity announces HQ’s initial ice class. A run that earns credits can buy the next breaker. On Relay, a previous R&D report identifies both central guards. Before that report the pilot values a spare decoder and immediate funding. Only the Runner’s projection enters these decisions.

A successful run lets Mutual Favor install its target immediately. The Warehouse pilot saves the tutor for HQ when probing Archives is reasonably safe. Against Jinteki it can still seek a killer for net damage. A required breaker outranks an answer to ice on an optional server. After turn one the pilot continues to look for missing tools and fund their install. Relay steers away from a late detour when a required central is still blocked.

Use `heist/gripBench.ts --paired` to compare the same opening under both decisions. Use `heist/campaignBench.ts --ladder` to compare routes and pilots across difficulty. The [playtest notes](CHECKS.md) document the seed sets, controls and limits.

## Lessons from the lost finales

The Runner remembers a root card’s identity only when a breach actually reveals it. Its current installed handle supplies the connection to a later visit. Leaving a hidden zone for a new install changes that handle. A retained R&D card blocks a plain repeat breach, while removing the accessed cards can expose a fresh top. Boomerang can be retargeted by installing a new copy when the old mark no longer opens a necessary route. When evaluating three subroutines, the pilot prices the effects left over after the two breaks. Bankhar estimates replacement damage on the first encounter at the marked server.

The Runner reserves credits for Bellona on a Paywall finale, accounts for a tagged last click in prep, and can use Switchboard plus WAKE on empty HQ. In a longer regular match it accepts paying to disrupt a live campaign when the Corp is short of money, while still checking that it can pay the trash cost. The [loss replays](bench/heist-loss-replays.md) explain where these decisions mattered.

The Corp reserves its scoring remote when Spin Doctor can go elsewhere and an agenda is waiting. With a spare click it can take the last basic credit needed for Hedge Fund or Government Subsidy. A charged Drone or WAKE increases the urgency of defending R&D. An empty HQ can itself provide the next WAKE counter or Switchboard payout. In a near-empty R&D, Epiphany prefers a score from HQ over another speculative search. Apprentice can pair an upgrade with one final basic advance here, avoiding a loop of discarding and recycling Oracle Thinktank.

## What changes with the deck

The Corp looks for a way to score this turn, a remote it can defend next turn, or a damage win. It checks the costs of the plan, including clicks, once-per-turn discounts and credits reserved to rez ice. Asset-heavy lists can place a short agenda among fresh, unadvanced assets in several remotes. The Corp varies the agenda’s position using its private hand order. It avoids making that bluff for a game-winning steal or after getting caught. It can also change its plan when the Runner checks several remotes, or when a better acceleration or damage line is available.

The Runner estimates break costs and tries preparatory plays before attacking. It can use manual breaker abilities, pursue repeated accesses, exploit sabotage, and budget for stealth credits, tags and damage. It remembers the individual root cards it accessed. A limited or redirected breach does not give it knowledge of the whole server.

**Apprentice** relies mainly on immediate plays. **Operator** considers a short preparation. **Architect** plans further, uses the asset bluff and incorporates the remote model. All levels follow the same rules. Only fixed Hard Skirmish gets the opponent’s registered card counts.

## When the Corp rezzes

Keeping a card facedown protects its identity and leaves the rez credits available for ice. If the Runner trashes it before it pays out, the Corp has spent nothing on the rez. All difficulties use this principle.

- [Turn effects](ai/corp/turnAssets.ts) use the registry's turn triggers. Nico Campaign can wait through the Runner's entire turn. The Corp's **Before turn begins** window (5.6.1b) is still in time to take the first 3 credits. The legal menu checks whether the Corp can pay the 2 credits now. The ice budget accounts for the imminent payout. Loading credits onto a card alone does not fund a defense.
- [Other assets](ai/corp/rezAssets.ts) wait for a usable click, an impending breach, or a selected play they can improve. Access ambushes can work facedown. A click-based scoring tool can wait until after payouts and the mandatory draw.
- [Upgrades](ai/corp/rezUpgrades.ts) distinguish effects that must be active before an ice encounter from defenses like Manegarm Skunkworks that can wait until the Runner commits to approaching the server. Smart can offer several upgrades together just before approaching rezzed ice. The bot checks the next layer for ZATO, Isaac and Shackleton at that earlier opportunity. A score or install can prompt a support rez immediately beforehand. The bot checks the resulting menu again.
- Some deadlines come earlier. Daily Quest is action-phase only. Dr. Vientiane Keeling can force a discard after the Runner spends their last click. A temporary discount or an effect that installs and rezzes for free can justify an earlier reveal. [Smart timing](engine/cards/README.md#legal-plays-and-smart-timing) offers those choices independently of the bot's policy.

The audit covered the 60 assets and 35 upgrades in the pool and ordinary ice rezzes. The tactics are estimates. They can miss interactions, particularly when paid abilities and click actions appear in separate menus or a breach changes servers. Some extra Smart stops can themselves give a timing clue. [Turn](tests/ai/turnAssets.test.ts), [asset](tests/ai/rezAssets.test.ts) and [upgrade](tests/ai/rezUpgrades.test.ts) scenarios check actual reveals, payments, triggers and runs.

### Paired games against Architect Runner

Compared with `4edf791`, using identical opening shuffles and default Smart timing. The table counts ordinary rez decisions outside the Corp's turn-start window as early for nine assets. Each fraction is early rezzes divided by all ordinary rezzes of those cards. Nico is included in the nine.

| Corp | Games | Nine assets before → after | Nico before → after | Corp wins before → after |
| --- | ---: | ---: | ---: | ---: |
| Hard | 380 | 374/587 → 0/486 | 0/194 → 0/197 | 191 → 224 |
| Medium | 114 | 204/208 → 0/153 | 82/85 → 0/63 | 44 → 48 |
| Easy | 114 | 217/223 → 0/148 | 81/82 → 0/58 | 43 → 38 |

The other eight were Wall to Wall, Otto Campaign, Anthill Excavation Contract, Federal Fundraising, Warm Reception, Cohort Guidance Program, Balanced Coverage and Bladderwort. Before the change, the Runner trashed 283 early reveals during access that same round, with 403 credits spent on those rezzes. Afterward there were none. Passes with a legal Nico rez before the Corp turn fell from four to zero. Early Manegarm or Anoetic Void rezzes fell from 22/187 to 0/175. All 2,283 ordinary ice rezzes in the revised sample occurred on approach. Card effects are excluded, including one free Nico from Architect Deployment Test on Hard in each version.

For each of the 12 faction pairs, 12 advanced pairs, 9 Worlds pairs, 3 Undertow versus Worlds Runner pairs and the starter and boosted pairs, use seed `root-rez-${n}-${corpDeckId}-${runnerDeckId}`. Start at zero and run ten seeds for Hard and three for each other Corp tier. Give each bot fresh memory and only its own projection. Record the phase before each selected rez and the piece's actual change afterward. All matches finished within 4,000 decisions. Different lines change which cards get installed and survive. Win counts reflect the whole policy change and can vary by deck and opponent.

## Advanced Runner play

When a run depends on a mid-run install, [encounter estimates](ai/encounters.ts) include the cost of both installing the program and using it. Arissana can supply a program from the grip, Self-modifying Code can fetch one still in the stack and Simulchip can recover one from the heap. The Runner reevaluates the legal choices when the ice is revealed. It considers newly installed breakers, hosted programs and the option to trade a search program for the answer in the heap. It never reads the order of the stack.

Mercury values a central breach more when it can actually earn an extra access. The Runner budgets for bypasses and for the cost of stealing a known agenda. Against Bangun it can save its last click to remove a tag, or risk retaliation to win now or deny a winning score. These are estimates. Hidden ice, a second encounter and restrictions on where credits can be spent can still spoil a plan.

For [cards that deal core damage on play or install](ai/runner/core.ts), the Runner counts cards left in the grip when the damage resolves. Taking Begemot into hand after Mutual Favor can be safer than immediately installing it. Architect prefers to increase Esa’s hand limit early and spread her core damage over several turns so she can draw and sabotage each time. In an 800-deal development comparison, flatlines fell from 135 to 65 and wins rose from 347 to 383. This was before the added Mutual Favor safeguard.

In a development comparison with fixed Corp opponents and 400 identical deals across four prototype lists, the revised Shaper used Simulchip during a run 197 times, up from zero. Uses outside runs fell from 350 to 48. Runner wins rose from 206 to 222, with flatlines rising from 46 to 50. Several Runner decisions changed together, so the win difference cannot be attributed to Simulchip alone. See [advanced sparring](SPARRING.md) for the separate evaluation of the final lists and [decision tests](tests/ai/advancedSparring.test.ts) for specific lines.

### Surviving the Worlds damage decks

All three policies price Semak Samun as a fracter check. A charged Audrey v2 or a Botulus on that ice cannot break its printed subroutine. If a breaker is unavailable, the Runner can consider paying the three-card damage toll. Architect asks what happens **after** the toll. Four cards in the grip can survive Semak Samun but leave too few to survive stealing Fujii Asset Retrieval. Five cards can cover both hits. The [Runner tests](tests/ai/aiRunner.test.ts) play out both cases and a line that trashes a charged Phật Gioan Baotixita before using Conduit.

Architect [estimates the danger](ai/runner/targets.ts) from the Corp identity, visible cards, credits and distance to a winning steal. It can draw before approaching unrezzed ice, avoid an optional install or jack out if damage has changed the odds. It prioritizes clearing tags when AU Co. or a revealed operation suggests punishment. The Corp’s list and facedown cards remain hidden. The estimate may overstate danger from a trigger already used this turn or underestimate damage across several accesses.

## Where decisions are made

The game calls [choose and recommend](ai.ts) with a single seat's view. The bot updates its [observations](ai/memory.ts), [ranks legal actions](ai/policy.ts), then remembers the selected action. Hints use fresh memory. The owner’s view records which cards were installed this turn, so the Corp can identify fresh decoys and check individual agenda timing for Seamless Launch and Vulnerability Audit. Equal scores keep the original action order.

The hard Runner evaluates a live Heist prize separately from the job’s finishing breach. Contracts need a trash budget, and Dockworker’s Archives guard tells the Runner what protects HQ. The pilot can spend Lab’s gap between R&D breaches installing the breaker for the other lane. At Headquarters, it values removing a rezzed system based on the public board and keeps credits for a scoring run when a low-impact upgrade can wait. All modes use the same threat-aware N-Pot passage estimate. See [system playtests](bench/heist-systems.md) for the matched deals.

Skirmish and Heist both use this entry point. [Corp strategy](ai/corp/strategy.ts) translates the visible scenario into a small set of decisions about pressure and risk. Common tactics live in the Corp policy, use only that seat's information, and work in both modes. A stolen Switchboard counts as an HQ threat just like Docklands Pass. Index and Conduit create similar R&D pressure. The finale’s starting rig and funded remote justify more risk on a scoring attempt. That setting stays local to finales. Story objectives, introductory levels and Relay have separate settings. Every heist edition uses the current Corp policy.

Asset decks with remote payoffs can turn a guarded income server into a scoring attempt when they have at least 10 credits. An empty server with equally good ice wins the tie. The Corp keeps Magistrate Revontulet and its other control assets. With three occupied, protected remotes, spare HQ space and no agenda, the Corp can prefer a draw to another economy install. Fully Operational needs occupied remotes to power its draws, so its pilot can fill a remote even with an agenda in hand. See the [Clinic playtests](bench/heist-clinic.md) for the Skirmish comparison that exposed this difference.

[Context](ai/context.ts) builds a card index, including hosted cards, on the first lookup. It also infers Runner strategy and estimates the chance of an agenda in a remote on demand. These results belong to one decision. Hypothetical plays share the original seat’s observations even when they change the projected rig or budget. Only the selected action updates memory. Corp scoring lines are computed once per menu when needed.

[Choice handling](ai/choices.ts) orders side-specific and shared responses. The bot and browser hints read server IDs, choice purposes, modes, costs and public subroutine effects. Display labels can appear in explanations. Changing a menu label, prompt or log entry leaves the move and the bot’s observations unchanged.

[Corp](ai/traits.ts) and [Runner](ai/runner/traits.ts) estimates use public card hints, subtypes, modifiers and trigger metadata. Bots and browser hints share the same facts. The [browser build](ui/hintData.ts) includes only the resulting card IDs and payout amounts in the optional strategy download. Hints can work before historical text arrives and after a language switch.

For Runner draw and income, reuse an existing reward, modifier or hint when it describes the effect. If a conditional callback is the only place that describes the reward, put `runnerPayoff` beside it on the [definition](engine/api.ts). Mark the benefit to the Runner, including spendable hosted credits. A trigger on a Corp draw, a basic draw that earns a credit and an extra Runner draw are different effects. These flags affect ranking only. They never add credits to a budget or establish that an action is legal.

Reviewing the 149 classifications dropped with the English text checks restored 60 of 64 draw bonuses and all 85 income bonuses. Laramy Fisk, SYN Attack, Gorman Drip v1 and Symmetrical Visage remain outside the draw group. Checking the same abilities and both identity faces also identified three more draw roles and three more income roles. This change alone added 931 bytes gzip to the optional AI module and left the entry script and data packs unchanged.

A conditional effect inside a callback may need a card-specific tactic. Unmodeled effects get no extra bonus for words in the printed rules. For example, the Corp evaluates an advance by comparing rez prices, and recognizes copied subroutines by the effect flag on the live row, including granted or doubled rows. The game engine supplies legal actions and prices.

[Encounter data](engine/encounterData.ts) supplies fixed breaker rates and possible consequences of subroutines. A rezzed piece of ice can have a different list from another copy. The bot checks the remaining effects in the current order. Hidden ice stays unknown. The bot estimates conditional outcomes and variable costs from what its seat can see. Browser hints receive the same static data without the rules code.

| Decision | Implementation |
| --- | --- |
| Interpreting an unfamiliar deck | [Deck strategies](ai/decks.ts) |
| Installing ice, scoring or pursuing a damage win | [Corp actions](ai/corp/actions.ts), [scoring](ai/corp/scoring.ts), [defense](ai/corp/defense.ts), [ice placement](ai/corp/icePlacement.ts), [installs](ai/corp/install.ts), [tactics](ai/corp/tactics.ts) and [choices](ai/corp/choices.ts) |
| Developing a rig or choosing a server | [Runner actions](ai/runner/actions.ts), [rig development](ai/runner/cards.ts), [preparation](ai/runner/plans.ts), [run planning](ai/runner/runs.ts), [targets](ai/runner/targets.ts), [choices](ai/runner/choices.ts) and [remote agenda estimates](ai/remoteBelief.ts) |
| Estimating the cost of passing ice from either seat | [Shared pricing](ai/encounters.ts) and [Runner encounter tactics](ai/runner/encounter.ts) |
| Pursuing a campaign objective | [Corp](ai/corp/mission.ts) and [Runner](ai/runner/mission.ts) mission decisions |

## Haas-Bioroid identity decisions

[Mirrormorph](ai/corp/mirrormorph.ts) favors useful actions that keep its bonus available. Two different operations still repeat the same basic action. Architect can gain a credit, install Project Ingatan, play Nanomanagement, take Advance as the distinct fourth action and advance twice more to score. It checks what the fourth action can accomplish before passing up the guaranteed credit. It tracks basic actions and Bass’s click ability. Other click abilities can still throw off the forecast. The engine determines which actions are legal.

[LEO Construction](ai/corp/leo.ts) waits until the Runner approaches the server so the ice can stop the run or collect its tax first. It considers agendas at risk, repeat runs, multiaccess and a possible stop from Manegarm Skunkworks. When sacrificing a bioroid it estimates both the cost to replace it and how much it would cost the Runner to pass it again.

We compared each change separately on identical deals against fixed Architect opponents, using Fourth Shift and all three advanced Runner lists. Only the LEO trial swapped the Corp identity. Each trial used a separate copy of the policies from that stage of development. The table gives Corp wins before and after each change.

| Identity | Deals per opponent | Shaper | Anarch | Criminal | Total |
| --- | ---: | ---: | ---: | ---: | ---: |
| Mirrormorph | 128 | 51 → 60 | 67 → 70 | 57 → 60 | 175 → 190 of 384 |
| LEO Construction | 72 | 27 → 37 | 28 → 38 | 13 → 29 | 68 → 104 of 216 |

Mirrormorph triggered 1,598 times, up from 906. It chose the extra action 712 times, up from 396. Its gain of 3.9 percentage points remains uncertain (approximate paired 95% interval −1.9 to +9.7). LEO sacrificed 84 pieces of ice, down from 379, while stopping 63 runs on installed agendas, up from 56. Its gain was 16.7 points (+9.5 to +23.8). These comparisons measure bot play with specific lists. They do not establish balance for human players.

The development runs used zero-based seeds `holdout-{i}-{runner}` for Mirrormorph and `hb-probe-{i}-{runner}` for LEO, where `runner` is the list ID. To compare policies on fresh paired deals, point `BASELINE` at a saved policy and run the following from `game/`. For LEO, use a scratch checkout and change only the `adv-hb` identity to `leo_construction_labor_solutions` in `data/advancedSparring.json`. Keep the production preset on Mirrormorph.

```sh
BASELINE=/path/to/earlier/game/ai.ts LEVEL=hard MODES='bb nb' OUTCOMES=1 \
  SPARRING=1 SPARRING_SET=advanced CORP=adv-hb ./with-bun bun policyEval.ts 128 hb-check
```

## Checking a refactor

Point `REFERENCE_AI` at a separate trusted checkout’s `game` directory. The sampler imports that code, compares each move and the updated memory against the previous policy, and compares the hint, score and explanation. Both versions see the same legal menu. The sampler also verifies a replay with reordered menus every twentieth game.

```sh
for level in easy medium hard; do
  REFERENCE_AI=/path/to/reference/game BOT=$level node --experimental-strip-types fuzz.ts 400 5251
done
```

These random decks exercise interactions. Use the constructed matchups below to assess playing strength.

## Performance against fixed opponents

Ten Corp lists and nine Runner lists make 90 constructed pairings. The test used 40 matched deals per pair at Architect across six combinations of policies, for 21,600 games. The baseline here is the [earlier defensive policy](bench/guarded.ts), which already substantially improved on the original opponent. Each comparison below holds the opposing policy constant.

| Seat being improved | Fixed opponent | Earlier wins | Current wins | Change |
| --- | --- | ---: | ---: | ---: |
| Corp | Previous Runner | 2,176 | 2,283 | +3.0 percentage points |
| Runner | Previous Corp | 1,424 | 2,234 | +22.5 percentage points |
| Corp | Current Runner | 1,366 | 1,895 | +14.7 percentage points |
| Runner | Current Corp | 1,317 | 1,705 | +10.8 percentage points |

These averages hide large differences between lists. With both seats at Architect, AU Co. won 287 of 360, Epiphany 144 and Precision Design 121. Every Runner list improved against the previous Corp in this sample. Some Corps lost ground against the previous Runner. [Per-list breakdown](bench/summit.json) and [paired outcomes](bench/summit.jsonl.gz) include a model ablation. The reference in the breakdown is the current Corp facing the new Runner without the model.

## Unfamiliar decks

For each of 1,620 new deals the evaluator replaced three entire playsets in each seat with Open NSG alternatives. It preserved type, agenda point value and icebreaker status, and validated both decks. Four combinations of policies saw identical lists and opening shuffles. The substitutions can make a list stronger or weaker.

Against the current opponents, changing the Corp raised its wins from 592 to **888**. Changing the Runner raised its wins from 578 to **732**. Against the previous opponents, Corp wins rose from 1,005 to 1,042 and Runner wins from 615 to 1,028. [Per-list breakdown](bench/custom.json) and [paired outcomes](bench/custom.jsonl.gz) are available.

A separate 1,600-game stress test drew both decks from the entire legal Open NSG pool. It completed 449,827 decisions and 77 deterministic restores without errors or stalls. It observed all 611 constructed IDs. Completing these games demonstrates robustness. It does not establish strategic competence with every card.

## Can asset decks score without ice?

We compared Architect with its deliberate bluff enabled and disabled. Two 2025 Worlds lists, AU Co. and Epiphany, played all nine constructed Runners with 55 deals per pairing. Each row represents 990 deals per policy. Scores and steals count cards observed in an uniced remote at the end of a Corp turn and later found under the same handle in a score area. That measure includes other causes of exposure and can miss cards whose handle changed.

| Fixed Runner | Corp wins with bluff disabled | Corp wins with bluff enabled | Exposed agendas scored / stolen with bluff enabled |
| --- | ---: | ---: | ---: |
| Apprentice | 652 | 663 | 161 / 9 |
| Architect without the remote model | 624 | 616 | 2 / 185 |
| Architect | 608 | 609 | 108 / 67 |

**Exposed agendas can score, but more such scores do not reliably translate into more wins.** Runners that check every fresh remote severely punish the bluff. All three approximate paired 95% intervals for the change in wins include zero. The game retains the guarded, varied bluff as one line of play. [All outcomes](bench/tells.jsonl.gz) include the comparison for each deck.

## Learned model

The Runner estimates whether a facedown remote contains an agenda. Fixed Hard Skirmish uses [open-list weights](data/openBelief.json) when the opposing list is available. Six extra inputs describe the unaccounted shares of agendas, assets, upgrades and ambushes among possible root cards, the unaccounted agenda count and the Runner's cash. The [Worlds comparison](bench/worlds2026/README.md) separates the effect of those inputs from refitting on newer deals.

The original [board-only model](data/belief.json) still serves other modes. Both versions use 16 ReLU units and a sigmoid output. The original 18 inputs are public. Observations include ice, advancement, age since first seen, other remotes and publicly revealed assets. An opaque handle matches earlier observations. Its value never enters the model. Shuffling or renaming secret cards cannot change the prediction.

Only the offline simulator uses the true type of a hidden card to create the training label. Neither model gets hidden labels during play. Only the open-list version receives aggregate counts from the registered list. A learned score adjusts the Runner's preference for a server. It does not override legality or the separate estimate of lethal damage. The rest of the policy is hand-designed. Training used supervised learning on local self-play, with no human recordings, external model, GPU or online adaptation of weights.

The original [board-only training corpus](bench/fit.jsonl.gz) mixes two previous opponents and a development version of the new opponent. The six training Corps and six Runners played 3,888 games. Fit and early stopping used 20,979 and 5,000 observations respectively, split by whole deal. The [held-out corpus](bench/holdout.jsonl.gz) covers four different Corps and three different Runners across 1,296 games. The held-out lists were used in tactical development but were excluded from fitting and early stopping the network.

On the 9,514 held-out observations, mean squared probability error fell from 0.14266 to **0.08878** against a comparator that groups remotes by protection and advancement. All four Corp groups improved. [Scores](bench/scores.json) include a constant-frequency baseline. Observations from the same game are related.

Against the current Corp, turning on the model increased Runner wins from 1,648 to **1,705** of 3,600. That is +1.58 percentage points, with an approximate paired 95% interval from +0.32 to +2.85. Against the previous Corp the gain was 88 wins. It hurt some matchups, including Undertow. Humans can bluff differently. The model and the hand-designed policy both need evaluation against human play.

## Reproduce

Run from the game directory. Fitting requires a local Python environment with PyTorch. We used 2.11.0 with one CPU thread. Refitting the saved data reproduced the [3,131-byte weight file](data/belief.json) exactly. Gameplay and evaluation need only Node and the ordinary offline game dependencies.

```sh
gzip -dc bench/fit.jsonl.gz > /tmp/fit.jsonl
python3 bench/train.py /tmp/fit.jsonl /tmp/refit.json
cmp data/belief.json /tmp/refit.json
gzip -dc bench/holdout.jsonl.gz | node --experimental-strip-types bench/measure.ts
node --experimental-strip-types league.ts evaluate summit 40 guard,guard guard,new guard,0 new,guard new,0 new,new > /tmp/summit.jsonl
python3 bench/summarize.py /tmp/summit.jsonl new,0
PERTURB=1 node --experimental-strip-types league.ts evaluate custom 18
CORP=nrdb92415,nrdb92328 node --experimental-strip-types league.ts evaluate tells 55 new,new safe,new new,easy safe,easy new,0 safe,0
BOT=1 node --experimental-strip-types fuzz.ts 1600 23310
```

The variants give the Corp first. Use `guard` for the previous defensive opponent, `safe` to disable deliberate bluffs, and `0` to disable the learned remote adjustment. The same deal repeats for every policy pair, though later draws can diverge. Optional `SHARD` and `SHARDS` divide repetitions between processes. The summarizer rejects incomplete pairs. Its intervals use variation in paired win differences across deals. They describe these lists and opponents only.

To collect new examples, run `node --experimental-strip-types league.ts collect local-fit 108 mix,mix` and use `SPLIT=test` with a different seed prefix for evaluation. A new collection reflects the current policies and will differ from the archived training records.

## Optional Bun runtime for offline games

Bun can run the simulation commands directly from this directory. The game server runs on Bun. The offline simulation commands also run on Node. These commands require a local Bun binary and do not run a package install, start a server or access the match database. The fitting step still uses Python.

```sh
SPARRING=hard bun --no-env-file selfplay.ts 40 local
SPARRING=1 OUTCOMES=1 BASELINE=bench/previous.ts bun --no-env-file policyEval.ts 40 local
bun --no-env-file league.ts evaluate local 40 new,new > /tmp/evaluation.jsonl
bun --no-env-file league.ts collect local-fit 108 mix,mix > /tmp/examples.jsonl
```

For larger runs, split a league job across cores. Each worker gets a distinct zero-based `SHARD` and the same `SHARDS`, prefix, repetition count and policy variants. Merge the JSON lines only after all workers succeed. The merge order can change the training data order. For reproducible fits keep the same order as the single-worker run.

### Comparing runtimes

Run the [comparison](bench/runtimes.py) on macOS or Linux with Python 3.9+ and both binaries on the path. Use `--node` and `--bun` for explicit binary paths. The scripts use fixed decks and seeds. The comparison fails if the runtimes produce different results.

```sh
python3 bench/runtimes.py
python3 bench/runtimes.py --only selfplay --scale 5 --rounds 2
python3 bench/runtimes.py --only league --scale 4 --jobs 4 --rounds 2
python3 bench/runtimes.py --only collect --scale 3 --jobs 3 --rounds 2
```

The first run checks every difficulty pairing across all 12 sparring matchups and Architect across all 168 constructed pairings. In these untimed games, `AI_DIGEST=1` hashes each seat's recorded choices, automatic timing decisions and the final board. Different moves can produce the same winner, so a win-rate comparison alone is insufficient. Timed runs use ordinary play and compare outcomes and other deterministic output. League collection also compares the actual training rows. Use `--only verify` to run just the move comparison, or change `--prefix` to try new deals.

### Local results

On an Apple M3 Max running macOS arm64, Bun 1.4.4 processed more games per second than Node 22.23.0. Use Bun for large offline batches on this machine. The runtime choice leaves the browser, npm dependencies and Python fit unchanged.

Median whole-job throughput includes runtime startup, imports and output. Processes ran in alternating order and wrote to temporary files. The default comparisons used four rounds per runtime. The longer and parallel comparisons used two. See [individual trials](bench/runtimes.txt) for memory, elapsed time and variation.

| Job | Games per round | Workers | Node games/s | Bun games/s | Throughput gain |
| --- | ---: | ---: | ---: | ---: | ---: |
| Architect sparring | 288 | 1 | 48.1 | 60.3 | 25% |
| Architect sparring, longer run | 1,440 | 1 | 53.1 | 66.3 | 25% |
| Constructed league | 336 | 1 | 42.7 | 53.9 | 26% |
| Constructed league | 1,344 | 4 | 139.8 | 182.3 | 30% |
| Training examples, three policy pairs | 270 | 1 | 49.8 | 65.8 | 32% |
| Training examples, all nine policy pairs | 810 | 3 | 110.0 | 146.2 | 33% |
| Paired policy evaluation, all difficulties | 288 | 1 | 64.8 | 82.8 | 28% |

For the 1,440-game batch, elapsed time fell from 27.13 to 21.73 seconds with similar peak resident memory (224 and 226 MiB). Time inside `choose` fell from 12.27 to 11.23 microseconds per decision. Most of the time saved was in the rest of the simulation. The [live server](server.ts) deliberately waits 230–590 milliseconds between public steps, so these throughput measurements apply to offline batches.

On the same 336-game league, a two-round comparison with Node 25.6.1 reduced Bun's advantage to 15% (47.3 versus 54.2 games/s). One trial on each runtime ran about five seconds longer than usual in the Node 22 league comparison. All trials are included. Results can vary with hardware, load, deck and runtime version. Linux performance is unmeasured.

All 62,616 recorded decisions and final boards matched across 276 games. Timed trials also matched their deterministic results, including paired outcomes and training examples. The held-out model report from `bench/measure.ts` was identical. For targeted rules and AI checks use `bun test --no-env-file --isolate tests/ai tests/engine tests/rulings`. All 852 tests passed with file isolation. Three failed when temporary card definitions carried over between files. Keep using `npm test` for the application.

To use the [launcher’s local Bun runtime](README.md#start) for a single command, run it from `game/` with `./with-bun`, for example `./with-bun bun --version`.

## Tactics from the Worlds lists

Architect's [scoring search](ai/corp/scoring.ts) considers spending a click on Nanomanagement before Flood the Market. It counts remotes with both ice and a card in the root, including the server where the agenda would go. The forecast reserves credits for both operations and any remaining basic advances. In a deck built around several defended remotes, the Corp waits to rez Synchrocyclotron until it has Flood and can pay for both. It also values spending all three clicks on Humanoid Resources early, while R&D is plentiful and no agenda needs advancing.

For IP Enforcement, Architect checks the credits and tags it would spend to recover a particular stolen agenda. It counts the bonus advancement if a tag remains, adjusts Freedom of Information's requirement and checks whether it can score that turn. B-1001 waits until the Runner has passed the ice and conserves tags on runs against HQ or Archives when those servers hold no agendas. This can miss a valuable run effect or a breach redirected to another server. Event Horizon can also stop a breach after the ice has taxed the Runner. [Decision tests](tests/ai/worldsCorp.test.ts) follow these lines through actual runs and scores. Apprentice can finish a score with a single advancement operation or a rezzed upgrade. Multi-operation scoring plans remain a strength of Architect. All levels account for visible lethal damage on Bangun agendas. Operator also takes more care to preserve its grip against Jinteki.

During development we replayed 70 shuffles per pairing against the same Architect Runner from `5966ae1` and the original decklists. Each row covers 210 games against the three Runners in its set. These trials informed the changes.

| Corp | Earlier wins | Revised wins | What changed in play |
| --- | ---: | ---: | --- |
| Worlds Precision Design | 86 | 96 | Nanomanagement plays rose from 0 to 26. |
| Worlds Epiphany | 81 | 100 | IP Enforcement plays rose from 3 to 27. R&D exhaustion losses fell from 47 to 33. |
| Advanced Epiphany | 101 | 97 | IP Enforcement plays rose from 1 to 14. More recoveries did not translate into more wins here. |
| Advanced Bangun | 97 | 101 | Trust Operation plays rose from 0 to 16. |

We also tried giving an early ice layer on both centrals high priority against Mercury. Over 175 deals per advanced Corp it changed wins by +2, 0, 0 and −9 for HB, Jinteki, NBN and Weyland respectively. We dropped that preference. The combined changes in the table cannot isolate the contribution of any one card.
