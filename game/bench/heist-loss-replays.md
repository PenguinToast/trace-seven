# Losing deals played from the Runner seat · Security I, edition 15

The starting point is the 360 planning heists in `night-stairs` at `4d23aac`. The original Runner lost 66. Three ended in prep. Headquarters accounted for the other 63, with 48 agenda losses and 15 flatlines. I kept the original pilot’s route, equipment, pinned card, signature, opening deal and any completed prep results. I played from the start of the losing job, including its mulligan. When that job was a prep, I played every remaining job with the loadout planner using the loot I actually earned. The original Corp played every game.

I picked every Runner decision with a choice using the Runner’s projected menus. Forced prompts advanced automatically. I knew which loss category each case came from. I did not inspect the original actions, the Corp’s hidden hand, the top of a deck or future results before choosing the lines. These are hand-directed games against a bot. They do not measure how often a new or experienced human will clear.

## First attempts

I included all three prep deaths, two agenda losses and one finale flatline per Runner. The nine finales were sampled within each group (Python random seed 1215, Runner order Shaper, Criminal, Anarch, ascending case IDs). The sample overrepresents prep deaths and flatlines. Scores below are Runner–Corp at the end of Headquarters. Turns count from the start of Headquarters.

| Seed suffix | Runner vs Corp | Result | Decision that mattered |
| --- | --- | --- | --- |
| 261 | Padma vs NBN | 7–0, turn 5 | Redrew a disposable breaker hand. A run on empty HQ paid Switchboard credits and charged WAKE. The deeper R&D access found Artificial Cryptocrash. |
| 310 | Padma vs Weyland | 8–4, turn 15 | Cashed Coalescence, used Boomerang on Tocsin’s two stops and Devadatta Drone to see more of R&D. Rebuilt to Sure Gamble, then stole Off the Books in HQ. |
| 106 | Padma vs Weyland | 8–6, turn 13 | Freed memory by losing Mayfly. Gourmand took out a lethal Clearinghouse and replaced the card. Overclock and the Drone finished on R&D. |
| 38 | Zahya vs Weyland | 8–4, turn 15 | Bankhar, Boomerang and Carmen covered three layers of ice. Later kept a Measured Response buffer and recycled Boomerang from an empty stack for the last breach. |
| 99 | Zahya vs HB | 4–7, turn 20 | A late remote run made it through two layers, then Ansel prevented the steal. I had committed Boomerang to the wrong lane. |
| 12 | Zahya vs Jinteki | 6–1, turn 15, R&D exhausted | Removed two Bladderworts, marked N-Pot, kept pressure on HQ and used Cacophony to sabotage. No need to gamble on a final steal. |
| 269 | Esâ vs NBN | 7–0, turn 4 | Took out Magistrate Revontulet and floated tags to preserve five credits for Bellona. The original pilot had twice reached Bellona without enough money. |
| 245 | Esâ vs NBN | 9–0, turn 5 | Marrow and Basilar enabled a five-click turn. Denied Magistrate, stole in Archives, marked Gold Farmer and paid for Bellona in HQ. |
| 211 | Esâ vs HB | 8–2, turn 12 | Bankhar replaced Scatter Field’s subs with survivable damage. Steelskin and Finality supplied cards and accesses. The original blind Bankhar assignment on M.I.C. with two cards caused a flatline. |
| 49 | Zahya vs NBN, from Relay | 8–2, turn 9 | Skipped the optional system, took HQ with Makler and finished Relay. WAKE yielded extra accesses in the finale. |
| 109 | Zahya vs NBN, from Relay | 8–0, turn 4 | Skipped the detour, finished Relay on turn two. Repeated HQ at match point while keeping five cards for damage. |
| 333 | Padma vs NBN, from Warehouse | 8–0, turn 5 | Prioritized the Warehouse route through Archives and HQ, then two free Relay breaches. Overclock and Mayfly funded the two-layer finale run. |

**First tries** gave 8/9 wins from Headquarters and 3/3 complete clears from prep. The 11/12 is a result on selected losses. It cannot be extrapolated to the other 54 losses or to a population clear rate.

**Hindsight on 99.** I replayed from turn 17, marking the inner Ansel. Installing another Boomerang for the outer ice destroyed the first one because it is unique. From turn 19 I kept the Ansel mark, clicked past the bioroids, took one Bankhar damage and used Boomerang on Ansel. Salvo Testing made it 7–4. This proves a winning line on the deal. It was a retry.

**Two additional cases chosen after the experiment.** Both #188 and #236 had zero wins across 24 alternate futures under the revised pair of pilots. Both had all three hostile systems. I went back to the same starts against the original Corp, with the same Runner-only menus, outside the first sample. On #188 Padma redrew two Mayflies and a Boomerang into economy. Orca covered Ballista and later Karunā. Denying La Costa Grid and stealing Project Yagi-Uda before the last R&D steal made it 7–2 on turn five. On #236 the same Runner mostly ignored a growing R&D stack, repeatedly getting into the La Costa remote instead. Unity answered both N-Pot and Mestnichestvo. Boomerang made the second steal cheap enough. On turn ten a draw into Sure Gamble gave exactly nine credits to clear both pieces of ice and steal Send a Message, 7–2. The text driver also took some unintended credit clicks in #188 and trashed my first Conduit while freeing memory in #236. Neither case was rewound. A zero in 24 trials does not establish an impossible deal.

## One decision at a time

I also changed a single choice in the original losing trace and immediately handed play back to the original policies, including the planning pilot for later jobs. On #333 the Runner had one tag, four cards and a click. Removing the tag instead of installing Unity saved the Warehouse. On #49 and #109 the Runner had one tag, three cards and a click. Drawing instead of starting an R&D run left enough cards to survive. All three then won the entire heist. These branches even recovered the optional prizes that my more cautious lines had skipped. On #211 declining the blind Bankhar assignment kept Esâ alive but the old policy still lost by agenda points. Surviving the next turn and winning a heist are separate outcomes.

## Replaying chance separately from play

Generate the lost finale configurations **once**, using the original policies including the old prep results, then reuse them for every arm. The collector canonicalizes gear order exactly as the campaign bench does. The original run replays the unperturbed stream. Perturbed trials keep the initial order, mulligan and first Corp turn for that policy. Starting at the first Runner action, each random choice (for example HQ access, damage discard or reshuffle) gets a deterministic per-seed offset. Drawing the next card from an existing ordered stack does not request randomness. Different play can consume different calls. Identical calls at the same position get matched offsets. No policy receives the random stream, the case selection or future cards.

| Pilot on frozen finales | Wins on original stream | Wins over 24 alternate futures per finale | Finales with zero alternate wins |
| --- | ---: | ---: | ---: |
| Original Runner, original Corp | 0/63 | 669/1,512 (44.2%) | 9 |
| Revised Runner, original Corp | 42/63 | 1,060/1,512 (70.1%) | 2 |
| Revised Runner, revised Corp | 43/63 | 990/1,512 (65.5%) | 2 |

At least one alternate stream rescued 54/63 original-pilot losses, and at least half of the streams rescued 31/63. The Runner-only change gained 25.9 percentage points on alternate futures (approximate 95% paired interval ±8.9 points, averaging within each of 63 deals first). Changing play and changing randomness can rescue the same loss. These numbers cannot partition the 18% loss rate into exclusive causes. Conditioning on a prior loss favors improvement on a replay. The [fresh full-heist test](../CHECKS.md) addresses generalization.

From `game/`, use a disposable copy of the old game files for each historical arm. No save or database is involved. The temporary JSONL contains synthetic equipment and route configurations. The old revision does not include the replay driver, so copy just the two benchmark files into its game directory.

```sh
work=$(mktemp -d)
git -C .. archive 4d23aac:game ai engine heist data story puzzles '*.ts' package.json | tar -xf - -C "$work"
cp heist/{campaignBench,replayBench}.ts "$work/heist/"
(cd "$work" && node --experimental-strip-types heist/replayBench.ts --collect night-stairs 360) > "$work/cases.jsonl"
(cd "$work" && node --experimental-strip-types heist/replayBench.ts --replay 24 < cases.jsonl) > "$work/old.jsonl"
node --experimental-strip-types heist/replayBench.ts --replay 24 < "$work/cases.jsonl" > "$work/both.jsonl"
# The Runner-only arm uses the revised shared modules and original Corp folder.
cp -R ai/. "$work/ai/"
git -C .. archive 4d23aac:game ai/corp | tar -xf - -C "$work"
(cd "$work" && node --experimental-strip-types heist/replayBench.ts --replay 24 < cases.jsonl) > "$work/runner.jsonl"
```
