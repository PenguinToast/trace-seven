# Can better candidate plans make the expert pilot stronger?

The [previous expert pilot](heist-expert.md) compares up to five plans across six plausible worlds before its first action each turn. This experiment asks two questions. Can a learned ranker find stronger candidates within those five slots? Once the search has a winning option, how often does it choose it?

The reference remains `plans`. All arms are offline, use the same regular Corp, and leave live Heist and sparring behavior alone. None of the experimental challengers showed a repeatable win-rate gain over the prior planner. This measures bot performance. It cannot put an upper bound on a human player's win rate.

## What changed

The candidate pool contains the original plans plus targeted Clean Getaway, Jailbreak and Overclock runs, extra server choices, and funding or drawing towards specific cards. A setup plan rechecks its target and available actions at each decision. It can earn the credit needed for Sure Gamble, draw before spending a last card on Marrow, or yield when the target has left the grip. Playing the target ends the plan even when another copy remains in hand. Resolving a run event carries its intended lane through the engine's target prompt. Ordinary encounters, damage and access use the shared pilot.

The learned ranker sees the Runner's observation, visible lane and card costs, unknown ice counts, holdings, chosen objective, public urgency and regular policy score. It never sees an opponent's private cards, a deck order, an actual future draw or a seed. The first slot always belongs to the regular pilot. An advanced remote or visible agenda in the old shortlist keeps a route when available. Just the selected candidates enter the simulator.

| Arm | Difference from the prior planner |
| --- | --- |
| `stock` | Regular pilot, no search |
| `plans` | Original five-slot menu, one turn and Corp reply |
| `expanded` | Broader pool sorted by regular action scores plus setup and Clean Getaway bonuses |
| `ranked` | Broader pool sorted by a learned pairwise ranker |
| `hybrid` | Same menu as ranked. The model can shift the estimated edge by at most 7 percentage points. The majority check against stock remains mandatory |
| `diverse` | Ranker offers different destinations, setup and economy before repeating a category |
| `long` / `longranked` | For Runner turns one and two, also resolve the following Runner turn and Corp reply, with the old or learned menu |
| `ready` | Same menu and horizon as plans. The value estimate sees more of the actual grip, printed costs, core damage on key cards and installed tools |
| `confirm` | Before overriding stock, compare the chosen contender against stock through game end in six fresh worlds. Veto on a net loss or insufficient common samples. Ties retain the original search choice |
| `informed` | Bind the starting remote and guard to their original handles when earned intel and the public response determine their identities. Do not transfer deductions to a replacement |

At most 30 first-pass simulations run in a normal window. The deeper arms spend more real engine steps per branch. Confirmation spends up to 12 additional full-game branches only on overrides. Each seat sees its own projection in every world. The observed replay branches used for training and diagnosis never enter the live search.

## Supervision

For `shortlist-yard`, 2,880 seed indices alternated between Security I and IV by blocks of twelve, covering every faction pairing. Every fourth index also generated a sparring game. Collection snapshots the first action turn and one later turn (two through seven) when reached. It replays the identical real prefix including memory and finishes up to 12 alternative lines, using the regular pilots after resolving the intention. The original five options are always included. Additional candidates rotate under the cap.

A SHA-256 deal split keeps related positions together. The training loss ranks winning alternatives over losing alternatives within one state. A position with more options carries the same total weight as any other position. Uniform outcomes have no within-state preference. A 32-unit ReLU network fit on CPU selected epoch one on validation loss.

| Split | Groups observed | Positions | Positions with both outcomes | Full game branches |
| --- | ---: | ---: | ---: | ---: |
| Training | 2,294 | 5,422 | 3,400 | 59,499 |
| Validation | 299 | 713 | 441 | 7,823 |
| Test | 275 | 650 | 417 | 7,137 |

The pairwise test loss was .69168 and strict winning-over-losing ordering was 51.8%. On 650 held-out positions the top model choice won 405, versus 407 with the regular action. An unconstrained top-four-plus-stock menu covered 139 recoveries versus 145 with the old menu. The capped pool contained 177. These labels reflect the particular hidden deal, random future and continuation policies. Their best possible hindsight outcome can greatly exceed what any player can infer.

The card-aware leaf model was fit separately on the same 10,750 `signal-yard` games and identical deal split as the original value model. It sees the grip and printed affordability for 16 cards, whether Marrow, Basilar and Running Hot can be paid for without lethal core damage, a few installed tools and funding gaps. Printed affordability is an estimate. Some cards also require a legal target, memory, or an appropriate timing window. On 12,009 held-out Runner turns, its Brier error was .18378 versus .1833 for the previous model. The original and new networks each have 24 hidden units. Regenerating both sets of experimental weights from the training records produced byte-identical outputs.

## Opening decision audit

A separate sample (`short-wire`, 288 seed indices) exhaustively completed all 4,971 proposed continuations across 357 openings, averaging 13.9 lines per opening. For the two actual picks, search first decides using ordinary projections and its sampled worlds. The audit checks the selected branch's real outcome, then resumes regular pilots after the initial plan. Every option's real result is available only to the audit. Menu coverage uses hindsight. It includes fortunate branches a player could have had no reason to select.

| Openings | Regular losses | Old menu could rescue | Old pick rescued | Ranked menu could rescue | Ranked pick rescued | Full pool could rescue |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| I | 22 | 17 | 1 | 18 | 0 | 21 |
| IV | 74 | 39 | 10 | 38 | 8 | 59 |
| Faction sparring | 21 | 17 | 1 | 17 | 0 | 19 |
| Advanced sparring | 18 | 12 | 0 | 14 | 1 | 16 |
| Total | 135 | 85 | 12 | 87 | 9 | 115 |

The ranked menu opened up 14 previously inaccessible recoveries and dropped 12 others. Actual decisions gained 12 and lost 7 with the old search, and gained 9 and lost 11 with learned proposals. This explains why expanding the pool alone is a weak lever. Most missed wins were already in a five-slot menu, with no reliable way yet to distinguish robust lines from lucky ones.

## Whole heists

The `copper-bridge` comparison includes 240 deals per tier, 20 per Runner and Corp pairing. Prep losses count in every arm. The Corp, adaptive kit, route, and starting randomness are identical across arms. All figures are complete heist wins. Gains and losses compare with `plans` on the same deals. Intervals are descriptive paired 95% intervals for the change in percentage points. Multiple variants were explored. Tiny differences are not a reason to promote a new default.

| Arm | I wins | Gained / lost | Change, pp [95%] | IV wins | Gained / lost | Change, pp [95%] |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `stock` | 206 (85.8%) | 8 / 16 | -3.3 [-7.3, +0.7] | 106 (44.2%) | 22 / 44 | -9.2 [-15.7, -2.6] |
| `plans` | 214 (89.2%) | — | — | 128 (53.3%) | — | — |
| `expanded` | 209 (87.1%) | 9 / 14 | -2.1 [-6.0, +1.8] | 127 (52.9%) | 19 / 20 | -0.4 [-5.5, +4.7] |
| `ranked` | 213 (88.8%) | 11 / 12 | -0.4 [-4.3, +3.5] | 122 (50.8%) | 19 / 25 | -2.5 [-7.9, +2.9] |
| `hybrid` | 209 (87.1%) | 11 / 16 | -2.1 [-6.3, +2.2] | 118 (49.2%) | 18 / 28 | -4.2 [-9.7, +1.4] |
| `diverse` | 217 (90.4%) | 12 / 9 | +1.2 [-2.5, +5.0] | 129 (53.8%) | 23 / 22 | +0.4 [-5.1, +5.9] |
| `long` | 209 (87.1%) | 5 / 10 | -2.1 [-5.2, +1.1] | 128 (53.3%) | 17 / 17 | +0.0 [-4.8, +4.8] |
| `longranked` | 214 (89.2%) | 12 / 12 | +0.0 [-4.0, +4.0] | 117 (48.8%) | 20 / 31 | -4.6 [-10.4, +1.2] |
| `ready` | 211 (87.9%) | 7 / 10 | -1.2 [-4.6, +2.1] | 133 (55.4%) | 19 / 14 | +2.1 [-2.6, +6.8] |
| `confirm` | 215 (89.6%) | 4 / 3 | +0.4 [-1.7, +2.6] | 128 (53.3%) | 16 / 16 | +0.0 [-4.6, +4.6] |

Each identity has 80 deals per tier. These are descriptive splits of the same games.

| Tier | Runner | Regular | Previous plans | Learned | Diverse | Card-aware |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| I | Zahya | 74 | 75 | 72 | 73 | 73 |
| I | Esâ | 62 | 67 | 67 | 69 | 65 |
| I | Padma | 70 | 72 | 74 | 75 | 73 |
| IV | Zahya | 33 | 39 | 39 | 42 | 44 |
| IV | Esâ | 40 | 48 | 46 | 48 | 48 |
| IV | Padma | 33 | 41 | 37 | 39 | 41 |

The learned menu offered 4,222 lines outside the old menu on I and 4,912 on IV. Search played 113 and 274 of those lines. More choice did reach the board. Its losses also changed. With a broader pool, multiple indistinguishable remote runs could take all four nonbaseline slots. Grouping them by purpose reduced the opportunity cost of these duplicates. It still took comparison on a second set to judge whether that helped.

The two-turn opening did not beat the prior planner at either tier. The card-aware value model gained five IV wins, all from Zahya at the identity level. Esâ finished at 48/80 with either value model. On I, the card-aware model lost three wins overall. There is no evidence for promoting that model as an Esâ fix.

On I, the terminal check challenged 246 proposed overrides, vetoed 50, and ran 56,677 total branches. On IV it checked 463, vetoed 106, and ran 66,150 branches. The reference used 54,795 and 60,128 respectively. The veto check plays its extra branches to the end, so its added cost is larger than the branch count alone suggests.

## Independent checks

For `relay-proof`, hold the old menu fixed and add the opening inferences. The public Corp plan determines the first installed root, and the public ice specialty determines its starting guard. Bind each only when its particular report was earned. If the announced response moved the guard, follow the outer guard on the target central. A known starting card does not transfer to a later replacement. The `diverse` comparison on this prefix checks its small positive result on `copper-bridge`. The positive first top-tier result for `informed` prompted a separate 480-deal IV replication on `skylight-recheck`.

| Seed group / tier | Arm | Reference wins / pairs | New wins | Gained / lost | Change, pp [95%] |
| --- | --- | ---: | ---: | ---: | ---: |
| relay-proof I | informed | 119 / 144 | 118 | 9 / 10 | -0.7 [-6.6, +5.3] |
| relay-proof IV | informed | 68 / 144 | 79 | 20 / 9 | +7.6 [+0.4, +14.9] |
| skylight-recheck IV | informed | 248 / 480 | 257 | 47 / 38 | +1.9 [-1.9, +5.6] |
| relay-proof I | diverse | 119 / 144 | 113 | 5 / 11 | -4.2 [-9.6, +1.3] |
| relay-proof IV | diverse | 68 / 144 | 73 | 20 / 15 | +3.5 [-4.6, +11.5] |

The two sparring families use all 12 pairings, with eight games per pairing on `cable-spar`. The larger faction-only sample uses 20 per pairing on new seeds after seeing the initial gain. The frozen Security I set consists entirely of previously lost Headquarters deals and cannot estimate an overall clear rate.

| Comparison | Arm | Reference wins / pairs | New wins | Gained / lost | Change, pp [95%] |
| --- | --- | ---: | ---: | ---: | ---: |
| Faction sparring | ranked | 55 / 96 | 63 | 18 / 10 | +8.3 [-2.4, +19.1] |
| Faction sparring | hybrid | 55 / 96 | 56 | 14 / 13 | +1.0 [-9.6, +11.7] |
| Faction replication | ranked | 145 / 240 | 131 | 32 / 46 | -5.8 [-13.0, +1.4] |
| Advanced sparring | ranked | 51 / 96 | 50 | 16 / 17 | -1.0 [-12.8, +10.7] |
| Advanced sparring | hybrid | 51 / 96 | 45 | 15 / 21 | -6.2 [-18.5, +6.0] |
| Historical losses | ranked | 52 / 63 | 46 | 2 / 8 | -9.5 [-19.2, +0.1] |
| Historical losses | diverse | 52 / 63 | 41 | 1 / 12 | -17.5 [-27.9, -7.0] |

**Decision.** Keep the previous planner for balance estimates. The original planner gained eight base wins and 22 top-tier wins over the regular pilot on the main sample. The new variants did not show a reliable improvement over it. The +7.6-point initial top-tier effect of using public opening deductions shrank to +1.9 points on 480 independent deals, and its new interval includes zero. Faction sparring's +8.3-point gain reversed to −5.8 on the larger check. Neither pilot is evidence of an expert human ceiling.

The most useful next experiment is to rank decisions by how often their advantage survives *multiple* future streams on the same prefix and multiple plausible deals. One deterministic win or loss can give the wrong training preference for an opening. Use those additional samples for supervision, keep the search's five-slot control, and measure agreement on independent positions before running another whole-heist comparison.

### Two historical openings

The ranked menu recovered two deals the old planner lost, `night-stairs/130` and `night-stairs/180`, and lost eight others it had won. On deal 130 the previous planner opens Clean Getaway. The ranker offers a direct run on Server 2 and the search takes it. To check the first move in isolation, force just that action, return every later decision to the regular pilots, and replay future offsets 1–48 using the [replay harness](../heist/replayBench.ts). All opening hands, deck orders, mulligans and the first Corp turn remain fixed. Clean Getaway wins 13 of 48. Server 2 wins 26 of 48, gaining 20 and losing seven. That finding is specific to this hand and board.

Deal 236 illustrates the reverse. Plans spends a Coalescence counter for two credits. Ranked draws a card and diverse runs Archives. On the original deal both the income and draw openings win, while Archives loses. Forcing just the first move under the same 48 future offsets gives 26 wins for income, seven for draw and eight for Archives. Counting only the original result would conceal the value of the income click. These results isolate the three first actions under ordinary continuation.

## Esâ and the original loss

On `interchange-eval/40` at IV, the old planner runs R&D and loses. The ranked pilot wins after opening Clean Getaway. Its four alternatives are all direct runs on different remotes. It simply dropped R&D from consideration. The diverse menu restores the R&D option, chooses it, and loses. Resolving one extra turn also favors R&D. This single win does not establish better reasoning about Esâ's economy.

To isolate the two openings, play out the regular pilots after forcing each choice. The earlier audit held the actual hidden deal fixed and varied only later randomness. It found 9/48 wins for Clean Getaway and 3/48 for R&D. Here, sample 192 plausible worlds from the same first action window using the known HQ and R&D guards, learned remote and HQ probabilities, and the public dossier. Start both branches from each sample and play them to terminal outcomes. Clean Getaway wins 15/192 and R&D 46/192 (40 gains, 9 losses relative to Clean Getaway). Their mean next-turn estimates are .240 and .323. This is a disagreement between this particular deal and the hypothesized distribution. More sampling from that distribution will not make it prefer Clean Getaway. It remains possible that those world probabilities or the continuation policies are wrong.

## Reproduction

Run these commands in the game directory. Training needs Python and CPU PyTorch. Runtime inference is TypeScript only. Use a scratch directory for generated positions and logs. The model weights are small inference inputs.

```sh
work=$(mktemp -d)
node --experimental-strip-types heist/proposalData.ts shortlist-yard 2880 > "$work/positions"
python3 bench/train_proposals.py "$work/positions" "$work/proposals.json"
node --experimental-strip-types heist/expertData.ts signal-yard 3600 0 --ready-only > "$work/values"
python3 bench/train_expert.py --ready-only "$work/values" "$work/ready.json"
node --experimental-strip-types heist/proposalData.ts short-wire 288 0 data/proposals.json > "$work/openings"
python3 bench/expert_report.py --openings "$work/openings"
node --experimental-strip-types heist/expertBench.ts --prefix copper-bridge --count 240 \
  --arms stock,plans,expanded,ranked,hybrid,diverse,long,longranked,ready,confirm \
  --ranker data/proposals.json --ready-model data/expertReady.json > "$work/paired"
python3 bench/expert_report.py --reference plans "$work/paired"
node --experimental-strip-types heist/expertBench.ts --prefix cable-spar --count 96 \
  --modes faction,advanced --arms plans,ranked,hybrid --ranker data/proposals.json > "$work/spar"
python3 bench/expert_report.py --reference plans "$work/spar"
node --experimental-strip-types heist/expertBench.ts --prefix relay-proof --count 144 \
  --arms plans,informed,diverse --ranker data/proposals.json > "$work/placement"
python3 bench/expert_report.py --reference plans "$work/placement"
node --experimental-strip-types heist/expertBench.ts --prefix skylight-recheck --count 480 \
  --modes IV --arms plans,informed > "$work/replication"
python3 bench/expert_report.py --reference plans "$work/replication"
node --experimental-strip-types heist/expertBench.ts --prefix pocket-transfer --count 240 \
  --modes faction --arms plans,ranked --ranker data/proposals.json > "$work/followup"
python3 bench/expert_report.py --reference plans "$work/followup"
node --experimental-strip-types heist/expertBench.ts --prefix interchange-eval --start 40 --count 1 \
  --modes IV --arms plans,ranked,diverse,long,confirm --ranker data/proposals.json --explain
```

For parallel evaluation, use disjoint `--start` and `--count` ranges. For both training generators the optional third positional argument sets the offset. Concatenate in numeric offset order before fitting. A historical loss comparison requires the original 63 frozen finales from [the loss replay collection](heist-loss-replays.md). Use `--cases --arms plans,ranked,diverse --ranker data/proposals.json` and feed the cases on stdin. Recollecting under the current pilot changes that cohort.

### Replaying the 192-world opening check

Both alternatives here are single actions. Clean Getaway's target is left to the regular pilot. Rebuild a world once, start independent engine branches, and update the acting seat's own memory exactly once per decision. No live match or seed enters the sampler.

```sh
node --experimental-strip-types --input-type=module - <<'JS'
import { choose } from './ai.ts'
import { observeDecision, rememberAction } from './ai/memory.ts'
import { information, sample, branch } from './ai/simulation/position.ts'
import { remoteProbability, hqProbability } from './ai/simulation/models.ts'
import { plan } from './heist/raidBench.ts'
import { prepared, finale } from './heist/expertData.ts'

const { h, seed } = plan('interchange-eval', 40, 4)
const ready = prepared(h, seed), g = finale(ready, seed)
const guards = new Map(), mem = { runner: {}, corp: {} }
const setup = g.project('runner')
for (const lane of ['hq', 'rd']) {
  const f = setup.servers.find(s => s.id === lane).ice[0]
  if (f && !f.id && ready.scouts?.[lane]) guards.set(f.uid, ready.scouts[lane])
}
while (g.actingSeat !== 'runner' || g.project('runner').phase !== 'action') {
  const side = g.actingSeat
  g.apply(side, choose(g.project(side), 2, mem[side]))
}
const v = g.project('runner'), x = observeDecision(v, 2, mem.runner)
const info = information(x, {
  guards, security: ready.security, ice: ready.dossier?.ice,
  remote: s => remoteProbability(v, s), hq: hqProbability(v),
})
const moves = [
  v.actions.find(a => a.kind === 'play' && a.id === 'clean_getaway'),
  v.actions.find(a => a.kind === 'run' && a.server === 'rd'),
]
const wins = [0, 0], only = [0, 0]
for (let i = 0; i < 192; i++) {
  const w = sample(x, info, i)
  const results = moves.map(move => {
    const b = branch(x, w), a = b.resolve(move)
    const m = { runner: b.mem, corp: {} }
    rememberAction(observeDecision(b.synthetic, 2, m.runner), a, m.runner)
    b.g.apply('runner', a.key)
    for (let n = 0; !b.g.winner; n++) {
      if (n >= 4000) throw Error('Stalled game')
      const side = b.g.actingSeat
      b.g.apply(side, choose(b.g.project(side), 2, m[side]))
    }
    return Number(b.g.winner === 'runner')
  })
  for (let j = 0; j < 2; j++) {
    wins[j] += results[j]
    only[j] += Number(results[j] > results[1 - j])
  }
}
console.log({ wins, only })
JS
```
