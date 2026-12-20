# Could the Runner have stolen it?

We replayed 1,046 agendas the Corp scored without a run on the scoring remote. In **126** cases we found a steal on the Runner's last turn to contest. In **84** more we found one by changing an earlier turn. Only 34 of those 84 were steals at the original server on the original contest turn. In 38, the earlier play led to intercepting the card in a central instead.

## Fresh matches against a fixed Corp

A [follow-up with both pilots changed](credible-scores.md) examines whether the gains persist when the Corp changes how it places agendas and traps. Its deals are separate from the two panels below.

The Runner won more often on unfamiliar NetrunnerDB decks. In Reboot, it stole more remote agendas but the win-rate change remains uncertain. Both Runners played Hard against the same Hard Corp and engine at `825164f3e`. The candidate adds the Runner and card metadata changes from `2e1cf0019`. We froze the candidate before inspecting either panel. A pair shares decks and a shuffle seed. Each pilot sees its own seat and the opponent's registered counts. All 6,552 games finished.

| Panel | Pairs | Runner wins before → after | Win rate | Gained / lost | Change in percentage points (95% interval) |
|---|---:|---:|---:|---:|---:|
| NetrunnerDB | 1,536 | 653 → 690 | 42.51% → 44.92% | 127 / 90 | +2.41 (+0.53 to +4.31) |
| Reboot | 1,740 | 799 → 825 | 45.92% → 47.41% | 200 / 174 | +1.49 (−0.69 to +3.68) |

The NetrunnerDB sample excludes Kit and Adam. The gain was largest against rush (201 → 229 of 512), smaller against glacier (215 → 227) and absent against the remaining Corp decks (237 → 234). Criminal gained 24 wins in 562 games, Shaper gained 13 in 483 and Anarch lost four in 422. In Reboot, Adam rose from 78 to 86 wins in 138 games across two decks. Kit fell from 43 to 40 of 90. Published decks playing each other gained only three wins in 936 games. Most of the Reboot gain came from matchups involving retired decks. Subgroup estimates are exploratory.

### What happened on the remotes

An opportunity is one installed agenda on one Runner turn when the menu offered a basic run or run event targeting its server. An attack can fail or leave the Runner unable to pay for the steal. We track whether the Runner stole that copy that turn or the Corp scored it there the next turn. An uncontested score means no attack during the opportunity.

| Count before → after | NetrunnerDB | Reboot |
|---|---:|---:|
| Opportunities | 4,205 → 4,231 | 5,007 → 5,002 |
| Attacked | 2,003 → 2,034 | 2,629 → 2,797 |
| Stolen | 811 → 901 | 1,097 → 1,274 |
| Scored next turn | 2,795 → 2,735 | 3,334 → 3,173 |
| Scored next turn uncontested | 1,798 → 1,789 | 2,040 → 1,867 |
| Blind remote runs with no agenda | 1,960 → 1,688 | 2,222 → 1,800 |

Next-turn scores per opportunity fell by 1.83 percentage points on NetrunnerDB (95% interval −3.20 to −0.48) and 3.15 points in Reboot (−4.54 to −1.75). On NetrunnerDB, most of the reduction came on **attacked** servers. The change in uncontested scores per opportunity was only −0.48 points (−1.72 to +0.79). With two or more ice, steals per opportunity rose from 403/2,384 to 447/2,399 on NetrunnerDB and from 535/2,720 to 597/2,786 in Reboot. The opportunities themselves change as the games diverge. These counts cannot identify which scores the Runner prevented.

A blind run started with an unseen root card and no known agenda. Count repeat attempts and exclude fully known or empty roots. No agenda was present on 49.82% → 45.89% of these runs on NetrunnerDB and 46.08% → 40.15% in Reboot. A miss can still trash an asset or force a rez. Runs on known non-agenda roots with a rezzed card rose in both panels. There were costs elsewhere. R&D steals fell by 22 and 77 respectively. Reboot flatlines rose from 91 to 101.

Count just the first blind attack on each server per game to avoid giving extra weight to repeat failures. On NetrunnerDB, 1,051 of 2,627 targeted servers held an agenda before the update (40.0%). Afterward it was 1,069 of 2,368 (45.1%). Reboot improved from 42.5% to 49.9%.

On the candidate's NetrunnerDB games, both forecasts separately observed the same Runner history. At an action decision, record a potential scoring remote if it contains a newly observed blind card and no visible or remembered agenda or asset. Include servers the Runner ignores. The benchmark alone labels actual contents. Of 8,755 observations, 3,544 held an agenda. Mean squared error of the scoring planner's agenda probability fell from 0.11471 to 0.09533 (difference −0.01938, −0.02105 to −0.01764). The raw prior was unchanged. Most of the improvement came on unprotected servers, where only 78 of 4,019 held an agenda. Error on advanced roots **rose** from 0.07909 to 0.08181. The matched games measure the combined policy change and cannot attribute wins to one forecast.

## The last chance to run

A window begins with an agenda present in a remote at a Runner action menu. An uncontested score means the Corp scored it the next turn without the Runner initiating an attack on that server in the window. A failed attack still counts as a contest.

Return to the same legal menu. Try the following interventions separately, leaving the Corp free to respond. Count each window in the first row where a steal succeeds.

| Intervention | Additional windows with a steal |
|---|---:|
| Basic run, either at the first legal offer or with at most two clicks left. Steal on that run. | 105 |
| Start with one of those runs. Steal later that turn. | 10 |
| Choose a target and plan the whole turn, allowing setup and run events. | 11 |
| Change a turn of play one or two turns earlier. Steal by the end of the Corp's original scoring turn. | 84 |
| No steal found in these tests | 836 |

The basic-run test gives the Runner the destination of a future score. Of its 105 immediate steals, only five had shown or remembered the agenda title. Only one also had every ice title visible. Even with the destination supplied, unchecked ice made a big difference. The first legal run stole **32 of 34** in servers with no ice and **54 of 1,012** in iced servers.

For the other interventions, the Runner chose among the servers it could actually see, using its seat history, its own deck and the opponent's registered card counts. It could see how many ice were unrezzed. It could learn their titles only through play. It could try to draw a useful card. The draw still had to happen.

### Where the 44 extra uncontested scores came from

In the [previous comparison](funding-the-steal.md), the number went from 1,002 to 1,046. Match the windows by deal, turn, server, public handle and agenda print. Skipping previously failed attacks accounts for **31** of the net increase. Foregone steals account for **two**, after counting changes in both directions. The rest comes from other outcomes and windows that appear in only one game. Divergent games need not have the same board or physical card.

## How early would preparation have helped?

Compare two rooms before the agenda arrives.

* In `strategy-next-bonus-archer-bonus-bagbiter-2`, banking one turn earlier would have left the Runner with nine credits instead of three, facing the same defenses and the same Corp bank. We played it out. The Runner stole the agenda.
* In another game, installing Corroder raised the estimated chance of reaching an iced vacancy from 35% to 65%. The Corp adapted and scored there three turns later. The ordinary Runner kept enough money to play Inside Job. It stole the agenda and won.

One or two turns earlier, the Runner could fund or build a rig for a visible protected site, or contest an already occupied remote. We let it choose the site again at that earlier date. Sometimes the eventual scoring server didn't exist yet. The Runner could prepare for something else or make no change.

Of the 84 additional steals, **45** happened at the eventual scoring site, including 11 ahead of schedule. Another one was stolen in a different remote, and 38 were central interceptions. Of the 34 at the original server on schedule, 29 faced the exact original ice in the same order and rez states. In 18 even the roots and Corp bank were unchanged. Seventeen of those 18 started the contest turn with more Runner credits. Nine also had a different rig.

We also tried turning on the updated Runner at three different times. We sampled one skip from each of 128 matchups by hash. The table keeps the 122 games with a Runner turn available at all three start times. Neither bot knew which card we were tracking.

| Updated Runner takes over | Target didn't score by original deadline | Corp scored it later | Total Corp points by deadline, change | Runner match wins |
|---|---:|---:|---:|---:|
| Never | 0 | — | — | 28 |
| Contest turn | 11 | 3 | −22 | 32 |
| One turn earlier | 16 | 5 | −28 | 34 |
| Two turns earlier | 22 | 7 | −49 | 35 |

That gives the Corp credit for scoring a different agenda. This sample was selected for a bad event in the original game. Use the fresh comparisons below to estimate how often the Runner wins.

## What happened when the Runner had to choose

Take the first late remote check the Runner would add in each game, including bluffs. Of 419 unprotected targets, its old forecast expected about 100 agendas. There were **three**. Across all 559 proposed checks, forcing the run changed wins from 240 to 235.

We also tried preparing at the first iced vacancy the Runner saw, before knowing what would go there. In 271 eligible games, ordinary play won 126. Setting aside that turn to bank won 109. Installing and banking won 110. Drawing for tools as well won 105. The install-and-bank policy funded more attacks on paper, but took **41 fewer agendas** across all servers.

Even a paid rez can be a poor trade. In 21 failed attacks that pushed the Corp below the cost of an ordinary score and kept it there until its next turn, 20 bought a scoreless turn. Those same branches won seven matches, versus eight when allowed to make the original play.

## What changed in Hard Skirmish

The Runner used to discount an old facedown card if the Corp kept passing. Now it distinguishes **couldn't score** from **chose to wait**. It remembers the public balance from earlier Runner turns, so a previously unaffordable score can become a threat as the Corp recovers.

For the attack itself, costs and effects need to refer to the same physical cards all the way through. For example, with two guards of different strengths, the Runner can decide to weaken one, pay to set an exact-strength breaker and reserve the last four credits for the agenda. In the [play-through test](../tests/ai/installIntent.test.ts), it earns the missing credit, chooses the ice and the setting at the actual engine prompts, and breaks only the subroutines that matter. Paying to prevent click loss on the last click would lose the match.

There are still costs the Runner fails to predict. For example, it can correctly bid against a trace restricting access but omit it when forecasting a steal. In one test, repeated psi losses kept the Corp too poor to score and the Runner won on deck exhaustion. Counting those attacks as correct agenda reads inflates the apparent hit rate. Counting them as wasted runs misses what they accomplished.

[Per-window results](skipped-scores.csv.gz) identify each original deal and the successful intervention, if any. The timing studies use 870 earlier Reboot deals, Runner 825164f3e and fixed engine and Corp e62020ca5. The earlier-only context records the strongest match found, from the same server and date up through matching ice, root and bank. Multiple skipped scores can come from the same game. No steal found leaves open whether another legal line existed.

## Reproduce the fresh comparisons


The [previous seven panels](funding-the-steal.md) and archive supply the exclusions. The original tour smoke-tested the archive. Holdouts here concern planner tuning, opponents and shuffles. Omit 45,842 reserved registrations, 174 fixtures and any list sharing at least 80% of the mean deck size in copies with these or any selected list on the same side. Keep the 55-card limit, eight-ice or three-breaker minimum, and publication years at most one apart.

The 3,072 distinct NetrunnerDB lists span 72 Corp and 58 Runner identities. Classify as glacier with at least 16 ice, four costing at least five. Otherwise classify as rush with at least four agendas requiring three or fewer advancements. Split each group and the remainder evenly by the presence of a listed steal or server tax. These are deck composition proxies. The strict exclusions favor unusual builds, and 1,015 Runners lack an archive strategy label. Reboot uses new shuffles of familiar decks, six each for 210 preset and 80 trial matchups. Neither panel estimates play against humans or other Corp pilots.

From the checkout containing this report, run the selector in `game/`.

```sh
python3 -B bench/nrdbIce.py /tmp/tour/pool /tmp/effects /tmp/pressure /tmp/repeat \
  /tmp/ice.jsonl /tmp/confirmation.jsonl /tmp/window-main.jsonl /tmp/window-adam.jsonl \
  /tmp/layers.jsonl /tmp/strategy.jsonl /tmp/next.jsonl > /tmp/remotes.jsonl
```

The manifest SHA-256 is `0c3a0bee0d0ba0617d48942b6074475077565ab120a09ee61ca91d53bde91325`. Set `BASE` and `CAND` to the absolute roots of two separate clean checkouts at `825164f3e`. Apply only the candidate commit's runtime changes to the second copy. This reproduces all 32 changed runtime files used in the benchmark while keeping unrelated changes out of the comparison.

```sh
git -C "$BASE" diff 2e1cf0019^ 2e1cf0019 -- game/ai game/engine game/registry.ts |
  git -C "$CAND" apply
cd "$BASE/game"
export CORP_PILOT="$BASE/game/ai.ts"
play() {
  export RUNNER_PILOT="$1"
  ./with-bun bun --smol bench/nrdbTour.ts play /tmp/remotes.jsonl > "/tmp/nrdb-$2.jsonl"
  REBOOT=1 ./with-bun bun --smol bench/historicalSkirmish.ts 6 remote-proof-v1 > "/tmp/reboot-$2.txt"
  REBOOT=1 DECKS=bench/rebootExpansion.json ./with-bun bun --smol bench/historicalSkirmish.ts 6 remote-proof-v1 >> "/tmp/reboot-$2.txt"
}
play "$CORP_PILOT" before
play "$CAND/game/ai.ts" after
```

These commands reproduce wins. The companion `remote-confirmation.csv.gz` has one row per matched seed with both Runner win indicators and observer counts. Use [paired_interval](nrdbHoldout.py) for wins. Rate and error intervals use 10,000 resamples of whole matched games. These are pointwise intervals for the sampled decks, with no adjustment for multiple comparisons.
