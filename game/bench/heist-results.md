# Heist playtests

[Heist guide](../HEIST.md) · [Campaign and career benchmark](../heist/campaignBench.ts) · [Raid and equipment benchmark](../heist/raidBench.ts)

## New Angeles sites and systems (edition 16)

The city offers four of six jobs. Heist two introduces Exchange, heist three introduces Vault, and the first Warehouse remains fixed. The [system trials](heist-systems.md) compare changing the sideboard for Slipstream against taking cash.

### Two hand-played starts

Both games used Zahya at Security I with Docklands Pass and Tread Lightly. The Runner made decisions from the public board and grip against the regular Corp pilot.

- **Exchange**, `urban-manual-02`, heist 2 against NBN. Two HQ breaches supplied four accesses. The Runner also stole an advanced Workbench on turn two while NBN had four credits. Accessing the same R&D card on two visits completed the six accesses on turn four.
- **Vault**, `urban-manual-03`, heist 3 against Weyland. Tread Lightly let the Runner get past Flywheel and an unrezzed inner guard to take Switchboard on turn one. After scouting both centrals, the Runner bounced off Maskirovka on Server 2, bought Sang Kancil and broke Afshar on Server 3 on turn four.

Each of these starts yielded both reports and the bonus. Two hands illustrate the choices and cannot estimate human win rates.

### How the new jobs were tuned

- Four accesses gave little reason to switch a lead to Conduit or Docklands Pass. Across 480 matched starts with one of those pickups, switching won 444 games against 452 with the existing lead. At six accesses the switch won 420 against 398 and recovered fewer bonuses (210 against 254). The new target rewards multiaccess while keeping the detour to Server 1 a decision.
- When Server 1 had one guard, taking the Vault prize also completed half of the job and cost little extra. Adding a second guard cut thefts from 88 to 45 in 120 matched first raids. Job wins changed from 118 to 119. The other two remotes still have one ice each.

### Full heists

Run `./with-bun node --experimental-strip-types heist/campaignBench.ts --jobs neon-freight 720` from `game/`. This uses later routes in deal order with unrestricted loadouts and all twelve Runner/Corp matchups at Security I and IV. On the six-access build the pilot played 2,144 raids and reached 705 finales without stalls. Fifteen heists ended in a prep flatline. All eight kits appeared and all ten systems reached Headquarters as both Runner hardware and Corp upgrades.

| Site | Starts | Wins | Bonuses | Mean Runner turns |
|---|---:|---:|---:|---:|
| Exchange | 363 | 319 | 210 | 4.37 |
| Vault | 353 | 340 | 128 | 1.75 |

On these same routes, four accesses averaged 3.40 turns at Exchange. Moving to six changed full clears from 301 to 297 of 360 at Security I and 142 to 139 of 360 at IV. These are pilot results with fixed route ordering. They do not measure how often a player can win by choosing a different route.

## Three raids and opening leads (edition 16)

[Hand-played heists and matched simulations](heist-three-raids.md) compare two and three raids across all three Runners, replay late route forks and test starting a job with a recovered signature. Three raids added about two turns on average. Switching leads was useful in specific hands and showed little overall advantage with the tested policy. The install discount stayed out of the game.

## Smaller first heists (edition 15)

The first Warehouse offered 18 distinct sideboard cards to Zahya and 19 to Esâ or Padma. Now each Runner chooses one opener from three. Winning both raids gives up to eight candidates at raid two and ten at Headquarters, with only one slot to decide. Headquarters has six legal pairs of free installs on the first attempt. In the previous pool Zahya had 23 and the others had 17. The [sideboard milestones](../HEIST.md#growing-your-sideboard) introduce presets, tools, alternate breakers and personal tactics one step at a time.

Ran 108 two-heist careers per version at Security I, with 36 careers on each Runner. Both versions started empty. Both kept the first available new signature at debrief. In the smaller pool, 107 careers started the second heist with eight choices and two presets. The other career opened the editor with six choices and just the Kit preset. After two heists, 106 careers had three signatures and two had two.

| Runner | First heist, full → staged | Second heist, full → staged |
|---|---|---|
| Zahya | 32 → 34 / 36 | 32 → 34 / 36 |
| Esâ | 26 → 28 / 36 | 23 → 21 / 36 |
| Padma | 33 → 32 / 36 | 29 → 30 / 36 |
| All | 91 → 94 / 108 | 84 → 85 / 108 |

All 14 first-heist losses with the smaller pool still earned a permanent signature. On heist two, 22 of 23 losses earned one. Fewer early choices did not produce a large drop in pilot clears here. The samples are small, and the same pilot played both versions. These results say little about how difficult a first heist feels to a human.

For replication, use seeds `small-start/{i}/{attempt}` for i from 0 to 107, rotate `runnerIds[i % 3]`, draw the Corp with `drawCorp(seed, previousCorp)`, and start each arm from `emptyCollection`. Plan with `featuredSignature` and `supplyFor`, removing only `kitCount` in the unrestricted arm. Use the first two sites on the starter map and `route(h, true)` on heist two. Play `prepare(h)` on each raid, then `equip(h, true, false)` at Headquarters. Flatline ends the heist. Bank `souvenirs(c, end.heist)[0]` in each arm before planning the next attempt. The shared seeds pair careers. Changed decks and decisions can change draws and the next signature.

## Breaker choices and permanent contacts (edition 15)

Two matched trials change a single card in the same slot. The second-raid trial starts after one real raid. The finale trial plays both raids before comparing a free install or a pinned paid spare. Each test uses the ordinary deck builder and the shared pilots. A benchmark-only shuffle gives the substitute the starter’s sort key and aligns the pinned copy. Both hands, both stacks and the rig have to agree after normalizing that card. No match code uses this shuffle. Different decisions can change subsequent draws.

| Starter → alternative | Paid in raid two | Free at Headquarters | Paid at Headquarters |
|---|---|---|---|
| Makler → Curupira | 74 → 76 / 79 | 42 → 40 / 69 | 38 → 40 / 69 |
| Sang Kancil → Cat’s Cradle | 72 → 77 / 79 | 42 → 45 / 69 | 38 → 37 / 69 |
| Boi-tatá → Num | 66 → 66 / 79 | 32 → 33 / 71 | 34 → 37 / 71 |
| Orca → Echelon | 65 → 68 / 80 | 43 → 38 / 72 | 41 → 38 / 72 |

Each cell counts starter wins, alternate wins and paired deals that reached that job. Compare within a cell. The free and paid arms use different second tools. An earlier flatline drops that deal. Zahya’s two comparisons reuse her same deals. All three Runners and all four Corps rotate evenly before those exclusions, alternating Security I and IV every 12 deals. Each choice is tried regardless of the ice revealed. This measures the available tradeoffs. It does not establish that a particular scouting policy wins more.

The difference is clearest in cost and timing. In paid finales the pilot installed Echelon 31 times and Orca 15 times. Free Orca can keep Coalescence charged and pays once even against multiple subroutines. Against a lone strength-4 Ballista, Num can break for 2 and an undiscounted Boi-tatá needs 5. When the Runner trashes a card to activate Boi-tatá, its two-at-a-time breaks are more attractive.

Run from the game directory. These prefixes are independent of the exploratory nine-card comparison.

```sh
node --experimental-strip-types heist/breakerBench.ts raid breaker-doors 240
node --experimental-strip-types heist/breakerBench.ts finale breaker-street 216
```

For city stock, a separate probe cycled five contacts through 240 finales, replacing the pin in Pressure. The pilot never played Rejig or Take a Dive in its 48 and 47 finales respectively, so wins from those arms cannot tell us their human value. Spec Work often cashed in a sole breaker. On 141 new finales with Spec Work pinned, protecting the only breaker of each class cut plays from 60 to 30 and yielded 75 wins against 70 previously (seven gains, two losses). That result describes a particular loadout. It is not an estimate of the overall win rate.

## Mid-heist refits and the city (edition 12)

[Sideboard, loans and district progression](heist-refit.md) isolates deck changes from the second free tool, compares two second-raid objectives and measures the time to recruit a city network. The older 5.46-point finale estimate below changed the sideboard and equipment together.

## Physical systems (edition 12)

[System balance playtests](heist-systems.md) compares all eight hardware rewards and upgrades against cash, tracks the cost of taking contracts on real routes, and records three hand-played situations. The [system benchmark](../heist/systemBench.ts) reproduces the final deals.

## Clinic and the shared Corp pilot (edition 11)

[Clinic and first attempts](heist-clinic.md) covers six fresh two-heist careers, the counterplay to an asset becoming a scoring server, three rejected deck variants and the paired Skirmish results.

## Selective deadlines (edition 10)

[Timing and Corp pressure](heist-pressure.md) records two kit-specific playthroughs, two continuations of prior finales, and the Corp’s ability to win without opposition. Ordinary raids now race a four-point Corp goal, a push starts a short deadline, Relay retains its two-turn sprint and Headquarters uses the natural seven-point race. Earlier clock results below describe superseded builds.

## Fresh careers by hand (edition 9)

[Fresh starts and the finale clock](heist-fresh-starts.md) records every attempt across the previous release and the prototypes. The Runner chose actions from the player view on unseen deals. Only the Corp used its normal pilot. The two final careers each ended with a win and a loss. Earlier experiments and deliberate wrong-breaker branches below describe other builds.

## Reading the board by hand (edition 8)

These playthroughs used the projected Runner view to make decisions against the Corp bot. Branches share deals and are useful for checking whether the alternatives were readable and playable. They cannot estimate human difficulty or retention. The numerical results below are from earlier editions.

- [First heists](heist-first-hands.md) covers the Clinic win, Retaliation flatline and the equipment swap that survived it.
- [Audit trail](heist-audit-hands.md) covers the quiet project, urgent guard and alternate orders for three Runner and Corp pairs.
- [Contact loans](heist-loan-hands.md) covers loan openings, tradeoffs and the builds available from the sideboard.

## Safehouse and contracts (edition 7)

The first two raids still teach the tools. The finale now uses a Hard pilot with 11 credits on every tier. Records and old in-progress heists retain their previous rules. The following reports cover different questions and samples.

- [Learning and difficulty](heist-learning.md) compares stock play, better equipment and better execution on the same deals, then measures deliberately drawing a guard away from Server 1.
- [Audit trail](heist-audit.md) compares first targets and the cash versus bad publicity payout.
- [Contact progression](heist-contacts.md) compares four alternate targets plus Audit, individual card loans, and the pace of a career.
- [Ghost Probe](heist-probe.md) compares different payouts and what happens when the pilot plans an unsuccessful run.

The edition 6 trials below are historical. Their commands point to the current benchmark. To reproduce the former rules and pilots use commit `683410b`.

## Raids, powers and commanders (edition 6)

**Scouting pays most when it changes which servers you can reach.** At Security III–IV, a strong fixed plan that already matched its first breaker won 46.64% of attempts. Changing the six-card preset and second tool for the matchup, scouted plan, ice and stolen powers raised that to 52.10%. Also choosing jobs for the particular map raised it to **53.88%**. The total gain was **7.24 ± 0.52 percentage points**. The gain from just the finale loadout was **5.46 ± 0.45**. We kept two short raids and put more of the decisions before and during each one.

### A route choice that reverses when you scout

Play the [third-heist example](../HEIST.md#two-example-routes-after-your-first-unlock) as Zahya with WAKE Implant. Start at Evidence. Then choose between the Warehouse with Salvage and the Lab with Switchboard. Both routes get the same adaptive finale policy. The stronger route **depends on the plan you saw at HQ**.

| Scouted Jinteki plan | Paired deals | Warehouse wins | Lab wins | Change from choosing Warehouse |
|---|---:|---:|---:|---:|
| Clinic network | 3,296 | 80.6% | 71.2% | +9.38 ± 1.81 points |
| Retaliation | 2,946 | 49.1% | 56.0% | −6.96 ± 2.35 points |
| Accelerated trials | 3,232 | 66.2% | 70.9% | −4.70 ± 1.95 points |

10,800 fresh deals split evenly across the three levels reachable by attempt 3. Includes 9,474 attempts that survived Evidence and earned the HQ report. The direction held at all three tiers. Against Clinic, the Warehouse advantage grew from 2.1 points at I to 16.1 at III. These are complete branches including the chance of missing the job, both prizes and the system left to the Corp. The broader second-site comparison below includes many less consequential maps.

### Full heists on fresh maps

24,000 paired draws, 2,000 per Runner–Corp matchup. Each produces the same public route and hidden enemy for four security levels and nine strategies. Identical games reuse their results. The two seats play from their own views. The planner knows the public map and the reports it actually earned. Every attempted heist counts, including early flatlines. The first, guided attempt is tested separately. Rates are percentages. The ± values here and below are approximate pointwise 95% intervals for paired differences, averaging repeated outcomes within each draw before calculating uncertainty.

| Strategy | I | II | III | IV |
|---|---:|---:|---:|---:|
| Fixed order, fracter, Deny + Cacophony | 59.02 | 54.14 | 46.77 | 34.00 |
| Match the breaker to R&D intel | 71.63 | 66.14 | 54.08 | 39.21 |
| Match the breaker, personal preset + Cacophony | 73.30 | 66.84 | 54.08 | 39.97 |
| Match the breaker, Deny + Cacophony, always push | 70.76 | 65.03 | 52.82 | 38.24 |
| Fixed order, adapt the finale loadout | 72.73 | 67.65 | 57.99 | 46.21 |
| **Choose sites and adapt the loadout** | **74.10** | **69.16** | **59.77** | **47.99** |
| Same plan, push at every offer | 72.65 | 67.46 | 58.36 | 46.99 |
| Same plan, leave at every offer | 70.28 | 64.80 | 54.01 | 41.64 |
| Same plan and raids, Medium in the finale | 62.75 | 58.06 | 48.30 | 38.73 |

The fixed order takes the first two available jobs in Warehouse, Evidence, Relay, Lab order. All strategies configure for the job, including the Relay loan. Without R&D intel the first breaker defaults to a fracter. The map planner values Docklands Pass, certain powers and jobs, and still uses the fixed ordering for the two sites it chooses. The [actual decision rules](../heist/campaignBench.ts) were written before this evaluation. Across III–IV both reports reached the planner on 91.3% of maps. Early flatlines ended 0.8%. A heist averaged 15.0 turns including 10.7 at Headquarters.

In a separate pacing trial, 7,388 III–IV heists reached the finale. The two prep jobs together had a median of 13 Runner action decisions and seven runs. Headquarters had 42 decisions and 12 runs. A complete heist typically involved 56 main actions, with the middle 80% spanning 34–81. Count a decision when the Runner can take a basic credit during the action phase. Encounter, access and triggered ability choices come on top of that. This measures workload in the engine, without assuming how long a person takes per decision.

Several skills have different payoffs at III–IV.

- **Match the main ice.** Using the report for the first breaker added 6.26 ± 0.48 points over always taking the fracter. On Fortress it *lost* 7.46 ± 1.27 points if the player kept Cacophony. The main breaker opens Server 1 but can leave both centrals inaccessible.
- **Spot an exception.** Relative to the matched Deny build, refitting alone gained 17.96 ± 1.70 points against Fortress, 8.65 ± 1.61 against Memory Wipe, 6.01 ± 1.89 against Retaliation and 0.68 ± 1.05 against Blackout. On the first two plans, pressure and two breakers open both centrals and Server 1. Esâ gained 8.59 points from refitting across all plans, Zahya 4.04 and Padma 3.74.
- **Choose what to leave the Corp.** Selecting sites on the public map added 1.78 ± 0.38 points over refitting alone. It also changed which loot, powers, reports and raid difficulties the Runner encountered.
- **Judge a live risk.** The ordinary pilot pushed on 68.6% of offers. It beat always leaving by 6.05 ± 0.51 points and always pushing by only 1.20 ± 0.37. Always pushing increased Perfect clears from 23.7% to 34.5% and early flatlines from 0.8% to 2.0%.
- **Play the resulting hand.** With the same raids and loadout, the Hard pilot won 10.37 ± 0.56 points more than Medium. Total flatlines fell from 19.4% to 8.2%.

With the map planner and adaptive loadout, the Security IV matchups have different strengths.

| Runner | Jinteki | Haas-Bioroid | NBN | Weyland |
|---|---:|---:|---:|---:|
| Zahya | 44.8% | 43.9% | 45.8% | 55.1% |
| Esâ | 40.0% | 46.1% | 47.0% | 61.4% |
| Padma | 44.2% | 45.8% | 51.6% | 50.4% |

Across Runners, Retaliation was hardest at 33.8% and Demolition easiest at 61.2%.

### Which powers are worth risking the card?

Force all nine raid outcomes on the same two sites over 12,000 fresh draws at each of III and IV, for 216,000 finales. Give both reports, the matching breaker, a random utility and a random preset. This deliberately separates changing the rewards from the difficulty of earning them. Compare each system against itself on each draw, averaging over the other raid’s three states and both security levels. The skipped system always belongs to the Corp.

| System | Successful theft vs safe exit, win points | Safe exit vs losing the job, win points |
|---|---:|---:|
| Backup | +3.64 | +7.33 |
| Express | +8.49 | +11.04 |
| Index | +4.36 | +9.29 |
| Perimeter | +8.34 | +10.71 |
| Salvage | +3.97 | +8.46 |
| Switchboard | +5.86 | +10.20 |
| Voltage | +8.10 | +10.54 |

Each interval is narrower than ±1 point. On the left, the Runner trades 3 credits for the power and keeps the same card. On the right, the Runner gets the card, 3 credits and removal of a Corp advantage. Neither column accounts for the odds of *earning* the reward. Salvage was worth **13.61 ± 2.68 points** over a safe exit against Clinic network, where the pilot could trash many assets. It was worth **0.74 ± 2.85** against Retaliation and **0.19 ± 2.44** against Accelerated trials.

In this controlled trial, losing both jobs still left a 22.9% chance of winning at III and 16.2% at IV. Disabling both systems gave 43.8% and 31.5%. Stealing both gave 56.2% and 43.6%. The campaign planner has different gear and routes and can use the first theft during prep.

**There’s a difference between owning a power and planning around it.** Take 36,000 fresh post-intro maps with the campaign strategy. On the 29,489 III–IV finales with at least one stolen system, hide the Runner’s system list and Express target only from the pilot. Actual powers, public stats, gear, cards and Corp threats stay the same. Showing the list raised wins from 52.11% to 56.52% (+4.41 ± 0.55 points). The first three run targets changed in 53.8% of games. With Express, the pilot collected its payout on an average of 5.27 turns, up from 2.06. With Voltage alone, identical wins were expected because the pilot already sees the higher breaker strength.

We also tried making the pilot prioritize denying the Corp its end-of-turn Index and Switchboard credits. Giving a small bonus to the missing central looked promising (+0.95 ± 0.88 points on 11,834 deals). On 14,121 fresh eligible finales it gained only 0.28 ± 0.81. A stronger preference **lost** 1.33 ± 0.94 points on the new set. The HUD shows the credit at stake. The pilot keeps its original priorities.

### What changed during development

**A job determines both a card and a power.** There is no separate draft or forced refit. The skipped site is one of the Corp’s advantages. Steal a power and it also affects the next raid. Get a card safely and it still starts in hand. A trial guaranteeing both pickups raised play of the earlier pickup from 77% to 84%, with little change in overall wins.

**Make cash compete with theft.** In an earlier paired trial, paying two credits on any success barely rewarded declining a risk. On 10,000 held-out deals the win rates for always leaving, following hints and always pushing were 38.0%, 48.0% and 48.0%. Starting with seven and paying three only on safe exits brought those to 42.0%, 48.3% and 47.2%. A more selective policy learned from visible offers improved on the new hints by 1.3 ± 0.7 points. Paying even more for safe exits reduced the incentive to earn powers. This trial used earlier defense and pilot settings.

**Make Archives sabotage a choice.** Early trials gave a strategy exploiting the plan only 1.6 points over Deny with Cacophony at III. The two new paired guards let a second breaker cover two lanes. HB also uses Nightmare Archive at III–IV. When the pilot always took the point penalty there, the advantage of switching from sabotage to two breakers shrank from 8.1 to 1.9 points on idealized deals. Choosing between core damage and points matters. On other plans, particularly ones with many assets, open Archives remains an excellent reason to take Cacophony.

**Keep matches moving.** On 692 earlier Paywall deals at III–IV, the revised NBN scoring policy and the Runner’s response to Magistrate Revontulet cut games with ten rounds of no points from 31.9% to 1.7%. R&D exhaustion fell from 28.6% to 0.3%. The Corp now pressures the scoring remote. Jeitinho’s pilot plans central runs with a click and money left for Deep Dive. In a separate trial with a deliberately specialized kit, the three-copy alternate victory was still rare (3.6%).

### When does one opening card matter?

In 15,600 first heists across the 12 matchups, both pilots took Swift at the guided Warehouse on every deal. Keep the stock Docklands Pass support. Always take the safe exit, or always push **if offered**. Evidence can give the theft automatically when both goals are complete together.

| Pilot and finale gear | Lab, leave | Lab, push | Evidence, leave | Evidence, push |
|---|---:|---:|---:|---:|
| Medium, original fracter + decoder | 49.1% | 46.6% | 48.7% | 51.2% |
| Hard, matching breaker + selected utility | 67.1% | 65.5% | 64.0% | 68.4% |

Compare across each row. Both pilot and gear changed between rows. The hard pilot originally paid to install a fracter before the first R&D breach. Treating the opening Lab guard as a code gate raised thefts when pursuing the bonus from 67.9% to 81.0%, including 7.2% to 58.4% for Zahya vs Jinteki. The previous and revised Hard pilot made identical decisions on all 48,762 opening Lab boards in the full post-intro trial above.

On 3,900 fresh first heists as Zahya vs Jinteki, swapping Tailgate for Tread Lightly in the opening grip raised Lab thefts from 58.2% to 86.7% when pushing. It **lowered** thefts from 96.0% to 90.2% in the introductory Evidence room. The Runner comes with two installed breakers on this first attempt.

On later raids, the opening rig and the tradeoff change. In 14,400 paired prep scenarios at III with mandatory pushes, compare two opening picks from each existing deck. Tread Lightly **gained** 14.9 ± 5.2 points of thefts in Evidence. Jeitinho’s S-Dobrado did 23.4 ± 4.7 points better than Deep Dive there. Deny with Overclock in hand gained 8.5 ± 1.1 points over Gourmand at the Relay. In a different trial, taking a detour to scout R&D at the Warehouse helped the next Relay but cost enough Warehouse thefts to *lose* 3.3 ± 1.1 points of heist wins. Free information is worth taking. Time spent scouting has a cost.

The finale opener matters less. In a held-out trial of 8,400 III–IV finales with fixed gear and six distinct personal, signature or pickup cards, choosing the opening card gained 1.36 ± 0.95 points over pinning the personal card. The quick selector keeps this decision available without requiring a deck edit.

### How much deckbuilding can you skip?

Try eight combinations of six cards and opening picks in real III–IV finales. Keep the same prep results, main breaker and campaign pilot. Fit a fixed deck per Runner on maps 0–5,039 and evaluate on the next 6,000, of which 5,955 reached Headquarters. With Cacophony the fitted decks won 48.92%. With the full scouted loadout, the campaign strategy won 53.37% (+4.45 ± 1.49 points). **Fitting one deck per Runner and adapting only the second tool won 53.79%.** This is a limit of the current design. Changing the six cards every game still looks optional. The experiment includes custom blends of personal cards, Overclock, Gourmand, AirbladeX and Steelskin Scarring. It does not search every legal deck.

### Can you protect yourself against Retaliation?

Test 5,700 attempts per Jinteki plan at III–IV, split across all Runners. Keep the attempts that reached Headquarters and scouted the plan. Compare the same main breaker, powers, enemy, rewards and pilot.

| Plan | Paired finales | Deny + Cacophony | Protect + DreamNet | Change in wins |
|---|---:|---:|---:|---:|
| Retaliation | 5,399 | 36.7% | 42.3% | +5.63 ± 1.63 points |
| Clinic network | 5,581 | 56.3% | 41.7% | −14.62 ± 1.63 points |

Against Retaliation, Protect + DreamNet installed AirbladeX in 91.9% of games, used it to prevent damage in 82.1%, and prevented an average of 3.52 net damage per game. Switching only the second tool from Cacophony to DreamNet added 3.91 points with Protect against Retaliation and lost 10.82 with Protect against Clinic.

Hold the rest of Protect constant and replace its three AirbladeX cards, including the pinned copy. Against Retaliation, AirbladeX beat Lie Low by 2.52 ± 1.14 points and cut flatlines by 8.16 points. Overclock instead of AirbladeX gained 3.06 ± 1.20 points **and** increased flatlines by 9.15 points. These comparisons weight both tools equally. Racing and prevention both have a place.

**The Runner matters.** After exploring eight blends with DreamNet, we tested three on 10,216 new Retaliation finales. Keep two Steelskin Scarrings and one Ashen Epilogue. Vary the remaining three cards and start with Overclock if present. Rates below are wins / flatlines.

| Runner | Three AirbladeX | One Overclock, two AirbladeX | Three Overclock |
|---|---:|---:|---:|
| Esâ | 41.0% / 17.4% | 38.2% / 22.7% | 37.6% / 29.1% |
| Zahya | 45.6% / 15.3% | 47.0% / 19.7% | 49.2% / 24.2% |
| Padma | 46.8% / 9.9% | 46.5% / 13.9% | 46.5% / 22.4% |

With DreamNet, the all-Overclock build’s earlier overall advantage disappeared. It won 44.42% vs 44.45% with Protect. Protect gained 3.38 ± 2.04 points for Esâ and lost 3.59 ± 2.11 for Zahya. We predicted the blend would help Padma. Her wins were very similar, and full prevention left the smallest risk of flatlining.

### What keeps routes interesting after the last unlock?

On **5,760 fresh maps** with all eight starters available, play out each starter’s legal version of the map. The same upgrade and route policy applies to each. Training used a separate 5,760 paired maps. The strongest fixed starter for wins was Docklands Pass (57.92%). The strongest for Perfect clears was Jeitinho (26.09%). Choosing the starter from the public map, matchup and tier gained 1.01 ± 0.76 points for wins or 2.71 ± 0.91 for Perfect clears, with a different strategy for each goal.

- **Start another kit if its planned route offers Docklands Pass.** Averaging the seven alternative starters changed the kit on 40.1% of maps at −0.25 ± 0.70 points of wins compared with always starting Pass.
- **Try Jeitinho for a Perfect when raiding Evidence outside Weyland.** Otherwise start Pass. This simple rule achieved 28.07% Perfect clears. On the 828 NBN maps with Evidence on Jeitinho’s route, it raised Perfect clears from 13.65% with Pass to 23.07%. S-Dobrado helps get past the central guards.

Is it worth changing your **second** site once you have intel? Fork after the first job and play both remaining routes. A model trained to maximize wins added essentially nothing to the initial map plan (−0.07 ± 0.59 points). A model trained for Perfect clears raised them from **24.30% to 28.72%**, at −0.52 ± 0.62 points of overall wins. Of that 4.42-point gain, 1.80 ± 0.31 came from including the first raid’s result and earned reports. A simpler rule recovered 2.79 points. After a theft, favor the Relay outside Jinteki, the Evidence room or Warehouse against Jinteki, and rank the Lab last. Training and evaluation each used 15,000 attempts at III–IV. There were 14,937 second-job decisions in the evaluation half.

### How long is a career?

Repeat 1,300 careers per policy with the final pilot. Each starts as Zahya vs Jinteki at I, takes Warehouse then Lab, and follows the in-game signature, level and eventually matchup suggestions. All careers can take an alternate second site if it holds an unowned card and neither selected raid would yield one. The **Chase** pilot starts pushing for missing Perfect marks once it has all kits. It uses III if only Perfect marks are left. The **Hints** pilot always takes the ordinary risk advice.

| Milestone | Hints, median attempt | Chase, median attempt |
|---|---:|---:|
| First signature unlock | 1 | 1 |
| Security IV unlocked | 4 | 4 |
| First IV win | 6 | 6 |
| All eight kits available | 10 | 10 |
| IV win with every starter | 24 | 24 |
| IV win in every matchup | 33 | 34 |
| All eight Perfect marks | 45 | 32 |
| All records and marks | 45 | 35 |

Before collecting all kits, **62.0% of lost attempts** still earned a new signature. A third pilot that always banked an unowned card safely shortened collection by just 0.30 ± 0.06 attempts. The three-map shuffle guarantees an opportunity, never a successful theft or unlock. In this sample every pilot completed the collection by attempt 16.

The central 80% of careers finished everything on attempts 31–68 under Hints and 28–45 under Chase. Mean paired savings were 12.13 ± 0.84 attempts. The median longest stretch without an improved record or unlock fell from seven attempts to four. Both policies also averaged over 500 turns in total. Players can choose their own objectives and lower security at any point.

### Reproduce the main edition 6 comparisons

From the game directory with Node’s TypeScript support, write the CSVs outside the repository. Use a smaller count for a smoke test. An optional final number sets the starting draw, so separate workers can cover disjoint ranges.

```sh
node heist/campaignBench.ts estuary 24000 > /tmp/estuary.csv
SECURITY=3 node heist/raidBench.ts outcomes moorings 12000 > /tmp/systems-iii.csv
SECURITY=4 node heist/raidBench.ts outcomes moorings 12000 > /tmp/systems-iv.csv
node heist/campaignBench.ts --careers careerFinal1 1300 > /tmp/careers.csv
```

Pair the campaign rows by draw number and level. Count every attempt in the denominator, including ones that end before Headquarters. For pooled comparisons, average differences within draw number and take 1.96 times the standard error across draws. For careers, use the first attempt reaching each milestone, then take the median across career numbers. The [raid benchmark](../heist/raidBench.ts) also has `routes` and `builds` modes for comparing all orders and combinations. Custom experiments using alternative policies, prototype payouts, individual card swaps and learned predictors were run in scratch copies. The commands above reproduce only the full heists, controlled outcomes and careers.

These are tests of decision opportunities under imperfect AI play. The pilot sometimes overpays to break ice, takes risks a human could avoid and rarely pursues some alternate win conditions. The fixed strategies provide strong baselines but cannot rule out a more dominant build. Human comprehension, enjoyment and willingness to play again remain unmeasured. The earlier editions below used different rules and payouts.

## Factions and six editable slots (edition 5)

The [historical benchmark](../heist/bench.ts) runs the earlier editions. Unless stated otherwise, the Runner is Architect (Hard). The Corp uses the skill assigned to that job in the game.

### Does scouting the plan change which deck wins?

At Security III against Jinteki, **using the plan added 4.4 percentage points** to a planner that already used the Runner and the dominant ice class. The approximate paired 95% interval is +2.6 to +6.2 points. The same comparison before moving the starting guard from HQ to Archives on two plans yielded only +0.3 points (−1.1 to +1.7 on a separate 3,600-deal validation set).

On every deal the planner picked the permanent breaker matching R&D's report. It then chose one of 15 combinations of a six-card preset and a second installed tool. Even the fixed strategy matches its breaker. The in-game Runner pilot had the same intel in every trial. The comparison isolates **what the deck planner does with the information**.

| Information used to choose preset and tool | Wins on 3,000 fresh deals | Win rate |
|---|---:|---:|
| One combination for everyone | 1,024 | 34.1% |
| Runner | 1,125 | 37.5% |
| Runner and ice | 1,137 | 37.9% |
| Corp plan | 1,213 | 40.4% |
| Runner and plan | 1,260 | 42.0% |
| Runner, plan and ice | 1,268 | 42.3% |

The three strategies below each led on a different plan in training. Here are their win rates on the fresh deals.

| Preset and tool | Clinic network (952) | Retaliation (1,054) | Accelerated trials (994) |
|---|---:|---:|---:|
| Deny + Cacophony | 41.8% | 27.1% | 34.2% |
| Protect + K2CP Turbine | 26.5% | 39.4% | 33.6% |
| Pressure + K2CP Turbine | 27.6% | 31.4% | 40.2% |

One reason to learn the matchup is that sabotage can put agendas *behind* ice you can't break. For example, if Retaliation favors code gates, your decoder can contest Server 1, but Palisade starts on Archives. Jinteki gives up its starting ice on HQ. That's a reason to bring Tailgate, attack HQ early, or take a fracter alongside your decoder.

During development, an extra Archives guard cut wins even for decks that didn't rely on sabotage. Three copies of Byte! made Retaliation much harder. Moving one guard kept the total number of defended servers constant. In another development trial, a preset offering more credits for runs beat the one with Azimat and Gourmand. With Cacophony on 560 Clinic deals, the initial Deny preset won 34%, three variants using Audrey v2 won 35–36%, and three Gourmand plus three Overclock won 40%. We kept the latter. Azimat is still an option for custom builds.

#### Method and reproduction

Use two ordinary random loot picks, a seeded starting signature and Runner, both reports, and alternating security rules. Freeze these, the match seed and the Corp list within each deal. Fit the planner on 2,400 deals. For each group, choose the combination with the most training wins, resolving ties by benchmark order. For the three-way planner, average the win rate in its three-way group and each of its three two-way groups to reduce sensitivity to small samples. Use the same choices on the independent test set. The interval uses the standard error of the paired win differences, conditional on the trained policy.

From the game directory, run the following with Node. The optional fourth argument to the benchmark sets the seed offset for splitting a batch. Use FACTION and CORP to test a specific matchup. SECURITY defaults to 3.

```sh
FACTION=all node --experimental-strip-types heist/bench.ts tactics faction-train 2400 > /tmp/train.csv
FACTION=all node --experimental-strip-types heist/bench.ts tactics adapt-final 3000 > /tmp/test.csv
node --experimental-strip-types heist/compare.ts /tmp/train.csv /tmp/test.csv
```

These results apply to the current pilots, a matching breaker and a limited set of presets. They exclude second breakers, custom mixes and changes to play or loot selection in the prep jobs. They don't show how quickly people learn these choices or whether mastery lasts. Older editions below record earlier experiments. Their commands reproduce the original numbers only with the corresponding older code and pilots.

### Can the Runner prepare for Retaliation?

In early tests most flatlines came after the Runner exhausted the stack. Once the HQ report reveals Retaliation, the Hard Runner saves grip cards for Corp scoring and avoids drawing just to discard. It counts AirbladeX only during runs, and DreamNet’s first successful-run draw only after passing ice.

Two tuning results predate the change to the starting ice. With **HQ guarded**, the old breakers and three copies each of AirbladeX and Steelskin Scarring alongside DreamNet, the pilot changes cut flatlines from 37% to 21% and lifted wins from 26% to 36% in 666 paired games. In a later test with the new breakers, Padma won 24% with Protection before replacing an extra VRcation with a preinstalled Coalescence and teaching the pilot to preserve its last counter. She won 38% after both changes.

With **Archives guarded and HQ open**, we replayed 614 Security III finales per Runner and sideboard. Each seed held the signature, two ordinary pickups and both reports fixed. We gave each Runner the matching breaker and Turbine against barriers or DreamNet otherwise. The table shows win rates. Custom counts refer to AirbladeX, Steelskin Scarring and Ashen Epilogue in that order, with AirbladeX guaranteed in the opening grip.

| Runner | Signature | Protection (3/2/1) | 2/2/2 | 1/3/2 | 3/3/0 |
|---|---:|---:|---:|---:|---:|
| Zahya | 31.4% | 40.2% | 40.9% | 39.7% | 39.4% |
| Esâ | 30.1% | 37.5% | 36.3% | 36.3% | 35.0% |
| Padma | 34.7% | 42.7% | 39.7% | 39.4% | 40.6% |

Protection raised wins by 7–9 percentage points per Runner (approximate paired 95% intervals of ±5 points). Flatlines fell from 37.9% to 14.0% for Zahya, 39.1% to 19.5% for Esâ and 31.6% to 9.0% for Padma. The smaller differences in wins between protection variants are inconclusive.

Across the three Runners, opening HQ raised the Signature preset’s win rate from 26% to 35% in the 174 seeds with Docklands Pass or Wake Implant. It rose from 28% to 31% with the other signatures.

Padma’s Coalescence paid an average of 11 credits per game with Protection. Changing her six slots to one pinned AirbladeX, one Ashen Epilogue, two Creative Commission and two Overclock yielded 252 wins and 102 flatlines, compared with 262 wins and 55 flatlines with Protection.

To reproduce the two preset columns, run `PLAN=damage FACTION=shaper node --experimental-strip-types heist/bench.ts tactics retaliation-hq 1800` from `game/`, then repeat with `criminal` and `anarch`. Filter to the equipment policy above. The other columns used a local variation replacing the six protection slots with the counts shown.

### Is Lie Low a counter to NBN?

The old pilot always chose the draw effect. In heists it now spends Lie Low to clear two tags for one credit, uses basic removal for a single tag, and draws four when short of cards. With Lie Low guaranteed in the opening grip, it cleared a pair of tags in 47% of Blackout games and 28% of Paywall games.

We measured **win rates** in 2,000 paired Security III finales using the three Runners, two ordinary pickups, both reports, the matching breaker and Turbine for barriers or DreamNet otherwise. The swap replaces both VRcations in Signature with Lie Low. Pinning guarantees Lie Low instead of the first signature support. The last column replaces all six slots with three Lie Low and three Steelskin Scarring, with Lie Low pinned.

| NBN plan | Seeds | Signature | Swap | Swap, pinned | Lie Low + Steelskin |
|---|---:|---:|---:|---:|---:|
| Blackout | 1,009 | 36.9% | 37.3% | 39.5% | 38.1% |
| Paywall | 991 | 35.6% | 37.6% | 33.6% | 35.4% |

Pinning after the swap changed wins by +2.3 percentage points against Blackout and −4.0 against Paywall. It did little to prevent Blackout flatlines (26% with Signature, 27% with Lie Low pinned). In a separate control using the same pinned deck, enabling tag removal on Lie Low changed wins by +1.4 ± 2.2 points against Blackout and −0.4 ± 1.3 against Paywall (approximate paired 95% intervals). The results support offering Lie Low as a flexible choice. They give little reason to prescribe a dedicated anti-tag preset.

The local trials used the seed and roster selection from `CORP=nbn FACTION=all node --experimental-strip-types heist/bench.ts tactics lie-low 2000` with the custom lists above. Changing a list or its opening card can also change the order of subsequent draws.

### Expanded Corp roster

The sample paired each Runner with all four Corps on 200 seeds. Padma started the finale with Coalescence installed and two hosted power counters. Retaliation and Accelerated trials started with ice on Archives and HQ open at Security III. Each finale was played at Security I, II and III on the same seed. The Runner had the signature preset, two regular loot picks, both reports and the breaker matching the dominant ice class. The second tool was K2CP Turbine against barriers or DreamNet against other ice. Neither choice used the Corp’s plan. The percentages are hard Runner wins and flatlines in isolated finales.

| Plan | Deals per level | I | II | III | III flatlines |
|---|---:|---:|---:|---:|---:|
| Jinteki · Clinic network | 219 | 68% | 55% | 32% | 6% |
| Jinteki · Retaliation | 201 | 64% | 44% | 28% | 38% |
| Jinteki · Accelerated trials | 180 | 62% | 48% | 28% | 7% |
| NBN · Blackout | 312 | 65% | 54% | 38% | 25% |
| NBN · Paywall | 288 | 62% | 56% | 39% | 3% |
| Weyland · Demolition | 312 | 71% | 56% | 44% | 44% |
| Weyland · Fortress | 288 | 69% | 63% | 48% | 6% |
| Haas-Bioroid · Skunkworks | 312 | 67% | 45% | 32% | 2% |
| Haas-Bioroid · Memory wipe | 288 | 71% | 59% | 39% | 17% |

The same Runners tried both prep jobs as the first job of a later heist. Each policy played 480 deals per Corp and job. The table reports Runner wins including any ordinary victory before the offer or automatic exit at the deadline.

| Corp | Lab safe | Lab risk | Warehouse safe | Warehouse risk |
|---|---:|---:|---:|---:|
| Jinteki | 92% | 37% | 94% | 72% |
| NBN | 91% | 62% | 95% | 48% |
| Weyland | 84% | 70% | 96% | 54% |
| Haas-Bioroid | 76% | 49% | 97% | 78% |

At Security III, each cell shows Runner wins / losses across 200 deals.

| Runner | Jinteki | NBN | Weyland | Haas-Bioroid |
|---|---:|---:|---:|---:|
| Zahya | 48 / 152 | 70 / 130 | 88 / 112 | 81 / 119 |
| Esâ | 65 / 135 | 81 / 119 | 91 / 109 | 55 / 145 |
| Padma | 63 / 137 | 81 / 119 | 97 / 103 | 75 / 125 |

At Security III, NBN tagged the Runner in 98% of games. Fortress put counters on ice in 100%. The Runner took core damage in 77% of Memory wipe games and 23% of Skunkworks games. The core damage comparison excludes Esâ, who takes core damage to play Running Hot.

Seeds were `roster-independent-5/0` through `/199` for finales and `/0` through `/159` for prep. The harness used the `compareGear` planner draw for the signature, picks, job order and rule. Match seeds append the job name. The jobs use the normal Corp pilot for their security and a hard Runner. Each board was capped at 4,000 steps. The shared draws are correlated, and the rates reflect a fixed pilot and a fixed equipment policy. They do not measure enjoyment or player retention.

In an additional 800 Security III games, Padma kept the extra VRcation in her deck and started without Coalescence. With the same pilot and seeds, she won 222 games (27.8%) with VRcation and 316 (39.5%) with Coalescence. The comparison includes the change to the opening rig and the cards left in the stack.

To check a single Security III pairing, run `FACTION=shaper CORP=hb SECURITY=3 node --experimental-strip-types heist/bench.ts gear roster-independent-5 200` and keep the rows with the equipment policy above. Substitute the Runner, Corp and security level to check another pairing.

## Equipment against three Corp plans (edition 4)

### What changed in the pilot

Azimat already helped the Runner afford trashes. Encouraging more runs for cheap trashes raised the number of installed assets trashed from 4.05 to 4.72 per game without improving wins. Instead, the Hard Runner now weighs the cost of reaching **and** trashing a visible income asset. It discounts nearly empty campaigns and income the Corp can afford to lose. Before its first successful run it also values charging Cacophony. That timing is an approximation of the once-per-turn trigger.

We checked the change on 659 fresh Clinic network deals at III with a matching breaker. Azimat wins held steady (224 to 223). Cacophony wins rose from 273 to 306 despite *fewer* installed assets trashed per game (3.05 to 2.74). This pilot comparison used the edition 3 Clinic list with Cacophony added as an equipment choice.

### Complete heists

These runs use the final lists, including three copies of Magistrate Revontulet in Clinic network. The pilot matches its breaker to the R&D report. It takes Cacophony if HQ reports Clinic network. Otherwise it takes K2CP Turbine against barriers or Accelerated trials and DreamNet in the remaining cases. Without an R&D report it takes Cleaver + Unity.

In **240 first attempts** the Hard Runner completed both prep jobs every time and won 177 finales. Medium won 135 heists and cleared the Warehouse in 159 attempts. The first sentry remains a hurdle for that pilot.

For later attempts, each cell counts successes across the same **512 starts** (64 seeds × 8 signatures).

| Prep policy | I wins | II wins | III wins | Both pickups at III | Both reports at III |
|---|---:|---:|---:|---:|---:|
| Take safe exits | 353 | 306 | 186 | 465 | 492 |
| Always push and take the bonus card | 333 | 308 | 235 | 163 | 496 |

Pushing secured the Warehouse cache in 88% of visits and the lab cache in 33%. Despite the lost pickups, this pilot won 9.6 percentage points more often at III when it pushed. The approximate 95% interval is +4 to +15 points, using the 64 paired seed averages. The policies change which cards reach the finale as well as how many.

Pushing earned **66 Perfect heists (12.9%)**, with at least four for every signature. Only two came against Retaliation in 152 starts. Combining both policies, III wins were 42% against Clinic network, 36% against Retaliation and 45% against Accelerated trials.

All 96 collectors unlocked the full set in **7–11 attempts**, median 7. They took home a new signature on 370 of 397 losses. At that point the median collector had cleared III with one of the eight signatures.

```sh
node --experimental-strip-types heist/bench.ts first clinics-intro 240
RUNNER=medium node --experimental-strip-types heist/bench.ts first clinics-intro 240
node --experimental-strip-types heist/bench.ts heists clinics-road 64
node --experimental-strip-types heist/bench.ts collect clinics-coll 96
```

### Which second card pays off?

Retaliation used to have 14 trashable cards, just one fewer than Clinic network. Clinic now runs 18 assets and funds itself on the board. Retaliation uses operations for income and has Spin Doctor to recover agendas. Accelerated trials has no assets at all. Cacophony replaces Azimat in the equipment picker. The trash itself becomes progress toward a raid on Archives.

One copy of Magistrate Revontulet made Clinic too easy. On 488 separate development deals we replaced two Working Prototypes with two more Magistrates. The win rate for Cacophony fell from 62.5% to 47.3%, and for Turbine from 43.2% to 27.0%. We kept three Magistrates. Trashing a rezzed copy removes its 3-credit steal cost, including on agendas in Archives.

For the final trial we played all 12 equipment pairs per seed, fixing the Corp deal, signature, rule and two regular pickups. The table holds the permanent breaker fixed to match the main ice and changes only the utility. Each column uses the same 2,700 fresh Security III seeds.

| Corp plan | Deals | Cacophony | DreamNet | K2CP Turbine |
|---|---:|---:|---:|---:|
| Clinic network | 897 | **43.3%** | 29.1% | 31.8% |
| Retaliation | 867 | 24.7% | 24.0% | 26.3% |
| Accelerated trials | 936 | 30.1% | 28.0% | **39.6%** |

Cacophony beat Turbine by **11.5 points** against Clinic (approximate paired 95% interval +7.3 to +15.7). The Runner used sabotage 2.1 times per game on average and scored an agenda during an Archives run in 30.9% of games, up from 6.8% with Turbine. Against Accelerated trials, Turbine won by **9.5 points** (+5.7 to +13.3). The difference was large against barriers (44.8% vs 24.1%) and small against sentries (43.5% vs 42.3%). No tool clearly won against Retaliation.

### How much more does the HQ report tell you?

On 1,800 training seeds at III, choose the highest-win pair in each information group, breaking ties by the lexicographically last pair ID. Freeze those choices and score each on the same evaluation seeds. This also permits two-breaker strategies.

| Equipment selection | III wins / 2,700 | II wins / 750 |
|---|---:|---:|
| Fixed pair from training · Cleaver + Cacophony | 659 (24.4%) | 251 (33.5%) |
| Scouted ice only | 949 (35.1%) | 386 (51.5%) |
| Scouted ice and Corp plan | 984 (36.4%) | 383 (51.1%) |

At III the fixed pair from training was also the best fixed pair in hindsight. Knowing the plan added **1.3 points** over the ice-only policy (−0.1 to +2.7). The same policy gained nothing extra at II. The matchup reversals are clearer than the aggregate gain from the second report. For example, the ice-only policy already carries Cacophony against both sentries and code gates. These comparisons assume both jobs succeeded. They cannot establish how often a person should spend another click scouting or how much value a different pilot could get from DreamNet.

```sh
node --experimental-strip-types heist/bench.ts gear plan-learn 1800
node --experimental-strip-types heist/bench.ts gear plan-eval 2700
SECURITY=2 node --experimental-strip-types heist/bench.ts gear plan-middle 750
```

The gear CSV includes Cacophony activations and whether the Runner scored an agenda during an Archives run. Use `PLAN=assets`, `PLAN=damage` or `PLAN=rush` to restrict the comparison. Edition 3 results below describe the code at `4911de6`.

## Scouting and equipment (edition 3)

These historical results and commands describe commit `4911de6`. A heist started with these lists and Azimat retains them.

### How we tuned the Corp

An early Retaliation list had three copies of the executive in Server 1. Even if the Runner trashed Phật Gioan Baotixita, Jinteki could draw another. At III the Runner beat Clinic network, Retaliation and Accelerated trials in **39%, 17% and 25%** of games, respectively. We cut the executive to one copy, dropped some damage cards for income, gave Clinic network Let Them Dream, and added a three-point agenda to Accelerated trials. On the same 48 development seeds the rates moved to **26%, 20% and 27%**. Retaliation still flatlined the Runner in 47% of its games.

In another 96-seed trial we took the ice off Server 1 at I. That made the executive so easy to trash that its damage triggered in just **1 of 248** Retaliation games, down from **85 of 248**. We kept the guard at all levels. Both trials used an earlier Runner deck with spare breakers in the stack. They informed the design and use different starting conditions from the results below.

### The three Jinteki plans

For the isolated finale the pilot assumes two successful jobs, picks one of the two regular offers at each site by seeded draw and starts with both scouting reports. It takes Cleaver + K2CP Turbine against barriers, Unity + DreamNet against code gates and Carmen + DreamNet against sentries. All eight signatures face 128 fresh Corp seeds and both special rules at II and III. The plans and the main ice class are drawn independently.

| Corp plan | Seeds | Runner wins at I | II | III | What the Corp actually did at III |
|---|---:|---:|---:|---:|---|
| Clinic network | 42 | 85.7% | 72.8% | 36.3% | Peaked at 5.5 occupied remotes on average. Flood the Market advanced an agenda in 75% of games. |
| Retaliation | 46 | 57.1% | 41.8% | 19.2% | One of the five damage cards unique to this plan hit the Runner in 92% of games. Flatlines accounted for 43% of Corp wins. |
| Accelerated trials | 40 | 57.8% | 45.3% | 22.2% | Peaked at just 1.8 occupied remotes on average. La Costa Grid or Seamless Launch advanced an agenda in 69% of games. |
| All | 128 | **683/1,024** | **1,087/2,048** | **527/2,048** | The Runner installed its signature in 93% of III games and the latest pickup in 92%. |

The Retaliation cards counted here are Sting!, Fujii Asset Retrieval, Phật Gioan Baotixita, Reaper Function and Urtica Cipher. The executive itself dealt damage in just 2% of III games with this loadout policy. Flatlines accounted for only 5–6% of Corp wins under the other two plans. Across plans the III win rate ranged from 19.5% with Pichação to 32.0% with Swift. Clinic network was substantially easier for this pilot.

### Complete heists

On full routes the pilot uses the same equipment policy once it has breached R&D. If that report is missing it takes Cleaver + Unity. It never selects equipment based on a hidden card. The risky policy always takes the bonus card after a successful push.

| Policy | I wins | II wins | III wins | Both pickups at III | Both reports at the III finale |
|---|---:|---:|---:|---:|---:|
| Always extract | 746 | 591 | 280 | 928 | 982 |
| Always push | 684 | 589 | 286 | 319 | 972 |

Each cell is out of **1,024 heists started**. At III the risky pilot secured the Warehouse cache in 84% of visits and the lab cache in 36%. It cleared III with both bonuses **96 times (9.4%)**. Every signature got at least six Perfect heists. Losing a reward to lockdown often left the scouting report intact. The six extra III wins for the risky policy are too few to recommend it. Risking both jobs was costly at I.

- On 240 first attempts the Hard Runner won **182** heists and the Medium Runner won **150**. Hard cleared the Warehouse every time. Medium cleared it in 162 attempts. On deal 7 it skipped installing Carmen, ran into Karunā four times and jacked out after taking damage each time. Starting with Carmen installed brought Medium to 240 Warehouse clears but added just two heist wins. We kept the install decision and the explicit prompt to use Carmen.
- All 96 simulated collectors unlocked every signature in **7–10 attempts**, median 7. They took home a new card on **389 of 412 losses**. By then 69 had beaten III at least once, with a median of one signature cleared at III across all collectors.

Reusing deals across signatures, policies and levels makes the outcomes correlated. These results show differences between automated opponents and tell us where to look in human playtests. They leave open how quickly a player learns to plan a route or whether the late-game goals sustain interest.

### Reproduce the edition 3 comparisons

Run from `game/` with Node 22.13+ and redirect stdout for CSV. The optional last argument sets the starting seed index. In the per-job output, `peakRemotes` counts the most remotes with occupied roots at once. `agendaSupport` lists cards that placed counters on an agenda. `damageSources` lists sources of actual damage in the Runner transcript. These observations are for analysis only. The two pilots see their respective seat views.

```sh
node --experimental-strip-types heist/bench.ts hq dossier-hq 128
node --experimental-strip-types heist/bench.ts heists dossier-road 128
node --experimental-strip-types heist/bench.ts first dossier-intro 240
RUNNER=medium node --experimental-strip-types heist/bench.ts first dossier-intro 240
node --experimental-strip-types heist/bench.ts collect dossier-coll 96
```

### Does adapting the deck beat a fixed plan?

With one spare of every breaker and two copies of Mutual Favor in the stack, the best fixed pair (Carmen + K2CP Turbine) won 36.8% on 600 Security III development deals. Choosing the breaker that matched the main ice and adding Turbine won 36.3%. Those spare breakers made it easy to recover from bringing the wrong tools. In the final version the prep rig and tutors stay behind. Three Boomerangs and two Mayflies still let you challenge ice outside your chosen specialties.

We played each finale with **all 12 legal equipment pairs**. Each seed fixes a signature, two regular pickups, the public rule, both reports and the Corp shuffle. This isolates one deck decision, assuming two successful jobs. On 1,500 Security III training seeds, select the pair with the most wins for each group, breaking ties by the lexicographically last pair ID. Freeze the choices, then evaluate them on 1,800 fresh seeds. No seed or hidden card is input to the choice.

| Information used to select equipment | III wins / 1,800 |
|---|---:|
| None · best fixed pair on training seeds, Unity + Carmen | 356 (19.8%) |
| Starting signature alone | 361 (20.1%) |
| Corp plan alone | 369 (20.5%) |
| Dominant ice class alone | 540 (30.0%) |
| Corp plan and dominant ice class | 551 (30.6%) |
| Best fixed pair **in hindsight**, Cleaver + Unity | 395 (21.9%) |

On these deals the plan-and-ice choice gained **10.8 percentage points** over the fixed pair chosen in training (approximate paired 95% interval of +8.6 to +13.0 points). It also beat every fixed pair in hindsight. Adding the plan to the ice report gained only **0.6 points** (−0.9 to +2.1). Most of the benefit comes from the R&D report. The sample leaves the extra value of the HQ plan for equipment selection uncertain.

The ice-only strategy used Cleaver + Turbine for barriers, Unity + DreamNet for code gates and Carmen + Turbine for sentries. The policy with both reports also used Unity + Carmen and Unity + Turbine. Other signatures and human pilots may make better use of Azimat. These results do not establish the value of taking extra risks during prep to get an early report or a different pickup.

The same choices, frozen at III, transferred to fresh deals at both lower levels. Both plans and security rules alter the board, so a policy chosen at III need not be the strongest at I or II.

| Security | Deals | Best fixed pair in hindsight | Ice only | Ice and plan |
|---|---:|---:|---:|---:|
| I | 600 | 58.8% | 69.3% | 69.3% |
| II | 600 | 45.3% | 58.8% | 56.7% |
| III | 1,800 | 21.9% | 30.0% | 30.6% |

### Does the second slot matter?

A follow-up tested a particular tradeoff in code gate decks. Start with Unity. If either central starts with Palisade, take Cleaver. Otherwise take Carmen against Karuna and DreamNet when both guards are code gates. We chose this rule after examining the III results above and ran it on another independent set of 1,564 code gate deals.

On the 918 deals where the rule took a second breaker, it won **290 (31.6%)** against **241 (26.3%)** with Unity + DreamNet. Across the full sample it won 477 games against 428 with Unity + DreamNet. But Unity + Cleaver alone won 470. There’s good evidence for scouting the main type, and much less for fine-tuning the second choice beyond a strong fixed pair for that type. More work on the second slot should target that distinction.

Each command writes one row per seed and pair. Match rows by seed when comparing policies. The paired intervals use the mean win difference ± 1.96 times the standard error of the per-seed difference.

```sh
node --experimental-strip-types heist/bench.ts gear rig-train 1500
node --experimental-strip-types heist/bench.ts gear rig-test 1800
SECURITY=1 node --experimental-strip-types heist/bench.ts gear rig-intro 600
SECURITY=2 node --experimental-strip-types heist/bench.ts gear rig-middle 600
ICE='code gate' node --experimental-strip-types heist/bench.ts gear rig-gates 4500
```

## Signature kits (edition 2)

These historical results and reproduction commands describe commit `f798f61`. Heists already in progress retain their original rules, including the option to refit support cards.

### What changed with playtesting

Adding engines and support cards to the 30-card deck squeezed out income. With two successful jobs and the initial kits, the Runner won 61%, 43% and 17% of headquarters games at I, II and III across 60 development seeds. We traded one DZMZ Optimizer for a third Clean Getaway, and made Into the Depths the opening support for Pichação. In a later paired trial on those seeds, giving the Runner 5, 7 or 9 opening credits at headquarters yielded 18%, 21% or 26% wins at III. Guaranteeing Sure Gamble instead yielded 20%. Each successful prep now supplies **2 credits** at headquarters. Pushing for a bonus puts that money at risk along with the card.

### Do the kits play differently?

The pilot kept its signature as the focus at all three sites. In this comparison it won both prep jobs by assumption and chose ordinary pickups by seeded draw. Each signature faced the same 240 fresh seeds at three security levels, including both special rules at II and III. The Runner won **1,500/1,920 (78.1%) at I, 2,201/3,840 (57.3%) at II and 988/3,840 (25.7%) at III**.

| Signature | Installed | Observed at headquarters across all levels | III wins / 480 |
|---|---:|---|---:|
| Docklands Pass | 94% | 6.3 HQ accesses per game, 3.2 R&D accesses | 124 |
| Wake Implant | 90% | Spent 2.2 counters per game for extra R&D accesses | 110 |
| Swift | 96% | 5.1 runs started by events per game, the most of any kit | 184 |
| Pichação | 91% | Took the click refund 2.9 times per game | 102 |
| Chisel | 73% | Trashed installed ice in 59% of games | 111 |
| Bankhar | 88% | Replaced a subroutine in 47% of games | 146 |
| Conduit | 99% | 7.3 R&D accesses per game, 2.8 HQ accesses | 126 |
| Jeitinho | 96% | Scored at least one copy in 53% of games and all three in 46 of 1,200 | 85 |

Access counts include all cards accessed from that server. The ice count covers all public trashes of installed ice. Each kit had two pickups that could contribute to these results. Swift and Jeitinho are the strongest and weakest picks at III for this pilot. The gap is large enough to watch in human playtests.

**The pilot matters.** The old Runner never spent Wake Implant counters and almost ignored Bankhar and Pichação. Repeating the first 120 evaluation seeds with the four Runner policy files from `52a83dc` yielded no counter spends in 600 Wake games. With the new priorities, 53% spent counters. Pichação click refunds rose from 4% of games to 70%, and Bankhar replacements rose from 3% to 48%. For Jeitinho, the updated pilot scored at least one copy in 57% of games, up from 1%, but its III win rate on this subset **fell from 32% to 18%**. It sometimes pursues all three centrals when racing for points is more profitable. The new priorities improve coverage of the alternate win and provide hints for it. They don't establish the best strategy.

### Complete heists and unlocks

The following runs played out both jobs, including missed objectives and the decision to risk the current reward. Neither policy changed focus.

- In 240 first attempts the Hard Runner won **198** heists. The Medium Runner won **176**. Both always earned at least one new signature.
- The 96 simulated collectors chose their newest signature, the highest unlocked security and unowned cards first. All eight signatures were unlocked in **7–12 attempts**, median 7. A new card came home on **402 of 438 losses**. At that point the median collector had won at III with just one signature.
- Across 96 later deals per signature, level III clears were **178/768** taking safe exits and **162/768** always risking the reward. Both caches plus a win happened in **67/768 (8.7%)** risky starts, with successes for all eight signatures. There were no prep flatlines in this sample. Taking the risk mainly meant losing the reward at lockdown.
- At III the safe policy revealed both central defenses in **658/768** heists. The risky policy did so in **653/768**. Both obtained at least one scouting report on every deal.
- The new pickups are more useful in longer matches. The pilot installed the first pickup in only **17%** of second prep jobs where it was available. It installed the newest pickup in **94%** of III headquarters matches where it had one. Buying an access engine for a short breach objective can be a poor use of a click.

These results use the default support cards throughout. They measure how the pilots use the starting plans and pickups. They cannot establish human play times, difficulty or enjoyment. The policies share deals and therefore their results are correlated.

### Reproduce the edition 2 comparisons

Run from `game/` with Node 22.13+ and redirect stdout for CSV. The last optional argument sets a starting seed index. `TRACE` selects a game by its first seven comma-separated fields.

```sh
node --experimental-strip-types heist/bench.ts hq kits-v2 240
node --experimental-strip-types heist/bench.ts heists kits-road 96
node --experimental-strip-types heist/bench.ts first kits-intro 240
RUNNER=medium node --experimental-strip-types heist/bench.ts first kits-intro 240
node --experimental-strip-types heist/bench.ts collect kits-coll 96
```

The paired pilot comparison used the same engine and kits with `ai/choices.ts`, `ai/runner/choices.ts`, `ai/runner/cards.ts` and `ai/runner/runs.ts` from the original edition.

### When should you change plans?

Consider a Security II run with Chisel. You took WAKE Implant at the Warehouse and secured the lab cache. You can take Docklands Pass to attack HQ or Conduit to attack R&D. Do you keep Chisel’s Devil Charm and Scrounge, or switch to the new card’s support? We played each finale four ways, starting from the same Corp seed. Both regular breaches have revealed the opening defenses. The Corp still acts first.

Across 2,400 development seeds, always taking and refitting around the open server won 66.0%. Always taking Docklands Pass with Chisel support won 66.4%. Checking *which* ice was on HQ looked more promising. We then tested the following rule on 3,000 fresh seeds. Switch to Conduit and its support when HQ ice costs at least 4 credits to rez before discounts. Otherwise take Docklands Pass and keep Chisel support.

| Opening HQ defense | Deals | Pass + Chisel kit | Pass kit | Conduit + Chisel kit | Conduit kit |
|---|---:|---:|---:|---:|---:|
| Open | 1,515 | 73.7% | 72.1% | 62.9% | 65.3% |
| Printed rez cost below 4 | 1,216 | 63.2% | 57.7% | 57.8% | 56.7% |
| Printed rez cost of 4 or more | 269 | 52.8% | 44.2% | 56.5% | 58.7% |

On the last row, switching both loot and support beat keeping Pass with Chisel by 16 wins. That position came up only 9% of the time. The scouting rule won **2,042/3,000 (68.1%)**, compared with **2,026/3,000 (67.5%)** for the best fixed option tested. The paired difference was 0.53 percentage points, with an approximate 95% interval of −0.16 to +1.22 points. The overall advantage remains uncertain. Rez cost here groups three cards with different abilities. The test covers one starting kit, one pair of offers and one pilot. It does not measure the value of seeking an extra report during prep or the cost of risking the cache.

```sh
node --experimental-strip-types heist/bench.ts refit refit-confirm 2400
node --experimental-strip-types heist/bench.ts refit refit-defenses 3000
```

## Original edition (historical)

These results and reproduction commands describe commit `52a83dc`, which used the original eight signatures and fixed opening defenses. Existing heists begun under those rules keep them. New heists use the kits above.

### What changed during playtesting

- In the first 3,600 headquarters games, Runner wins at Security I, II and III were 88%, 83% and 53%. The first step in difficulty was small. The Whitespace package allowed 69% wins at III. Replacing Semak-samun with Boto cut that to 34% on the same 480 deals. Pharos gave 23% and very few flatlines. We kept Boto for its damage threat.
- With the 30-card kit and Boto, switching directly to Hard at II made the first step too steep. On 96 development seeds, the rates were 83%, 47% and 38%. Starting with ice on HQ at II, then adding ice on R&D and switching to Hard at III, gave 83%, 64% and 34%. Another 3 Corp credits at III gave 33%, so we removed the cash bonus.
- With Unity and Cleaver preinstalled, the safe Warehouse job was a near certainty and lasted 1.2 Runner turns. Keep that opening for the first heist. From attempt two, start with Carmen installed and Mutual Favor in grip. In 90 development seeds this increased Warehouse duration to 2.5 turns, and use of the newest pickup there from 20% to 43% on the safe route.
- In early traces the Runner pursued an apparent agenda in Server 1 before the bonus was available. The Runner planner now prioritizes required breaches and prepares for visible ice. Clean Getaway both earns credits and counts toward a breach objective. Correcting its evaluation on the 960 first prep jobs in the safe-policy sample increased its use from 116 to 339 games, with 830 wins compared to 828 before the change.

### Results on evaluation seeds

#### Getting started and collecting cards

On 240 first attempts, the Hard Runner returned with two choices of new card in 239 and won 200 heists. The Medium Runner on the same seeds won 190 and brought home at least one new card in 236. Both pilots started at the Warehouse. Neither pilot represents a beginner.

In a separate simulation, 120 fresh profiles played their newest signature at the highest unlocked security level, favored unowned cards and risked a bonus only when it was the sole new option. All collected eight signatures within **7–11 heists** (median 7). **396 of 441 losses** still earned a new signature. At completion the median profile had cleared III with **two** signatures.

#### Prep and the risk decision

These results cover 120 seeds, all eight signatures and both policies. Each seed chooses one job order. Prep is identical across security levels, so these counts use only level I. Flatlines can end a heist before the second job.

| Job | Safe policy wins | Always risk wins | Bonus when offered and attempted | Mean Runner turns, safe / risk |
|---|---:|---:|---:|---:|
| Test lab | 820/954 | 607/954 | 586/801 (73%) | 2.8 / 3.4 |
| Warehouse | 835/960 | 669/960 | 642/812 (79%) | 2.4 / 3.1 |

Most failed bonus attempts lost the reward to lockdown. Only three of 1,613 attempts to take the bonus ended in a flatline. The safe policy reached headquarters with two pickups in 706 of 960 starts. Always risking it did so in 425.

**Opening grips matter.** In 1,457 second jobs with loot from the first, the Runner played that loot in 688 (47.2%). Removing the opening-grip guarantee on the same deals dropped this to 287 (19.7%). The two copies remain in the deck in both cases. Playing a card includes installing it and does not imply that its ability fired.

#### Headquarters and repeat victories

This comparison assumes both prep jobs succeeded without a bonus. It uses the same 240 seeds and rewards across levels and tests both special rules independently at II and III.

| Security | Runner wins | Flatlines | Mean rounds |
|---|---:|---:|---:|
| I | 1,564/1,920 (81.5%) | 44 | 10.4 |
| II | 2,355/3,840 (61.3%) | 156 | 11.1 |
| III | 1,461/3,840 (38.0%) | 375 | 13.4 |

At III, the win rate ranged from 27% against the Boto package to 46% against N-Pot. On the first 120 seeds, two pickups yielded 38.2% wins at III versus 35.7% with no pickups. This pilot gets a modest advantage from the swaps. Its signature and latest pickup both figured frequently in play.

The last column below returns to **complete heists**, including prep failures. The risky policy always takes the bonus card if it succeeds. A win with both bonuses at III happened in **139 of 960 starts (14.5%)**.

| Signature | III headquarters win rate with two ordinary pickups | III heist wins with both bonuses per 120 starts |
|---|---:|---:|
| Boomerang | 35.4% | 16 |
| Bravado | 43.8% | 21 |
| Conduit | 26.7% | 9 |
| Docklands Pass | 43.3% | 19 |
| Jailbreak | 42.3% | 19 |
| Overclock | 38.5% | 25 |
| Swift | 36.2% | 11 |
| Tread Lightly | 38.1% | 19 |

### Reproduce the final comparisons

From `game/`, run the following with Node 22.13+ and redirect stdout to collect CSV. The last optional argument sets a starting seed index. For a single move trace, set `TRACE` to the first seven CSV fields of a game, separated by commas.

```sh
node --experimental-strip-types heist/bench.ts first vault-first 240
RUNNER=medium node --experimental-strip-types heist/bench.ts first vault-first 240
node --experimental-strip-types heist/bench.ts collect vault-goal 120
node --experimental-strip-types heist/bench.ts heists vault-final 120
RANDOM_LOOT=1 node --experimental-strip-types heist/bench.ts heists vault-final 120
node --experimental-strip-types heist/bench.ts hq vault-final 240
NO_LOOT=1 node --experimental-strip-types heist/bench.ts hq vault-final 120
```

Each pilot sees its seat's projected view. The benchmark chooses ordinary rewards by seeded draw and starts a new pilot memory at every site. The Runner does not use intel to infer which other ice is in a package. A different signature can change the available rewards. Paired games share seeds and are correlated. These results measure the automated policies and the current card pool. Minutes per job, the value of scouting to humans and long-term enjoyment need human playtesting.

### Does better opening play improve the prep jobs?

We paired the previous and revised Hard Runner on both site orders using the same 2,400 new seeds, covering all eight signatures and 12 matchups with the Kit preset. The pilot funds the opening with Sure Gamble, fetches the breaker for the objective, saves money on slow installs and tries to leave enough cards to absorb damage. Its decisions use the Runner’s own view. All percentages in the table include *every* first-site start. The cache columns always accept the risk when offered.

| First site | Safe exit before | Safe exit after | Cache before | Cache after |
|---|---:|---:|---:|---:|
| Warehouse | 95.1% | 98.2% | 61.7% | 72.8% |
| Lab | 87.9% | 96.2% | 55.9% | 70.6% |

The gains in first-site cache success were 11.1 ± 2.0 and 14.8 ± 1.8 percentage points respectively (approximate paired 95% intervals). With a safe exit at the first site, the second-site cache rates rose from 57.0% to 72.1% at Warehouse and 52.3% to 66.5% at Lab. In 480 first-attempt runs with Docklands Pass, both pilots completed every Warehouse. Lab completion rose from 97.3% to 99.8%.

The previous hint always recommended extracting. The new hint considers time, credits, tags, grip, visible threats and whether an installed breaker covers the reported ice class. On the opening Lab it recommended pushing on 913 of 2,295 offers. Of those, 93.1% secured the cache and two flatlined. With earned R&D intel available on the second Warehouse, it recommended 666 of 2,357 offers and secured 96.4%. With Warehouse first it suggested just nine pushes because the R&D report was usually missing. The hint is cautious and does not weigh the prize against a player's collection or a perfect clear.

The local comparison used seeds `heist-practice/0` through `heist-practice/2399`, the benchmark planner’s signature and Runner draws, Corp from planner byte 5, and site-specific ordinary picks. Second-site comparisons include seeds where both pilots reached that site. These are prep results. They don’t measure finale wins or how often a player follows a hint.
