# Security and counterplay · edition 22

The ladder keeps the same three prep raids and a seven-point finale. Security I leaves the centrals open. II guards one central and III guards two, with a public opportunity to divert a third guard away from Server 1. IV adds a commander and starts one known lane with rezzed ice. The Runner can see the lane before choosing equipment. III and IV give the Corp the same eight credits. Neither side starts with points.

## Matched attempts

Each row uses the same 1,440 seeds, ten games for each of the 144 Runner and Corp identity pairs. Each of the five approaches plays all four levels. Identical branches reuse the same result. Both pilots see their own projections. The planner sees the public map and earned reports. The benchmark records the hidden Corp plan only after the attempt ends. Losses during prep count.

| Security | Route chosen up front | Reroute after scouting | Reroute with a generalist kit | Practiced opener | Medium pilot |
|---|---:|---:|---:|---:|---:|
| I | 77.3% | 81.9% | 82.7% | 82.5% | 67.2% |
| II | 68.6% | 74.6% | 74.2% | 74.9% | 59.7% |
| III | 56.8% | 64.8% | 63.6% | 64.0% | 49.7% |
| IV | 45.3% | 54.0% | 53.3% | 55.8% | 39.7% |

- **Routing.** Both Hard pilots favor the same loot and systems and fit gear using the same reports. The second also tries to cut power to the main ice class after an R&D breach. This changed the path on 436 deals. At IV it turned 173 losses into wins and 47 wins into losses, a net gain of 8.75 percentage points across all deals. The approximate 95% paired interval is +6.8 to +10.7 points.
- **Equipment.** The generalist still matches the primary breaker but favors Denial and Cacophony regardless of plan. At IV the adaptive sideboard and second tool helped on 91 deals and hurt on 80. The net gain of 0.76 points has a paired interval of −1.0 to +2.5. The test found a clear payoff for routing. It leaves the value of the other adjustments unresolved.
- **Piloting.** Medium makes every in-game decision at level one with the same responsive planning rules. The practiced opener uses Docklands Pass, or Swift for Esâ, selected before seeing the Corp. Other arms draw from the eight shared signatures. All have the unrestricted equipment pool. These results cannot estimate human clear rates, first-career difficulty or optimal play.
- **Matchups.** Responsive IV clears ranged from 45/124 against Skunkworks to 84/123 against Blackout. Differences between plans persist. Some plans were easier at III than II on this sample. Individual matchups are smaller samples than the full ladder.

## How much time did the Runner get?

Count the last turn on which the Runner received an action window. A loss on the Corp’s fourth turn counts as three. Median turns and early losses below cover finale defeats only, using the responsive Hard pilot.

| Security | Prep losses | Finale flatlines | Finale losses on points | Median Runner turns in a lost finale | Lost by four Runner turns |
|---|---:|---:|---:|---:|---:|
| I | 19 | 47 | 194 | 13 | 7 |
| II | 19 | 53 | 294 | 12 | 19 |
| III | 19 | 82 | 406 | 12 | 17 |
| IV | 19 | 79 | 564 | 12 | 18 |

At IV, 17 of those 18 quick defeats were flatlines. In 94 of the 778 wins, the Runner carried no stolen hardware. These clears now earn the print of the skipped system that defended Headquarters. An already owned print stays owned.

## Decisions replayed by hand

These are replayed positions with the normal Corp pilot. They test whether an alternative exists. They are not blind first attempts.

- **Security IV, security-audit/219.** The sole quick points loss. The pilot redrew a duplicate Conduit hand with Boomerang, then bounced off the new ice on Server 1. Keeping Boomerang let Hoshiko mark the unknown ice, break Ablative Barrier, spend two clicks on Manegarm Skunkworks and steal Project Ingatan. She trashed Manegarm and recycled Boomerang. Drawing it again let her steal Project Vacheron on turn two. Gourmand trashed Nico Campaign and Cacophony sabotaged three. After those two manual turns the same pilot finished 7–4 on turn six. The favorable redraw mattered.
- **Security IV, capetown-night/15.** Against Skunkworks, the pilot lost 4–7. A hand-played line used Pinhole Threading from Archives and Gourmand to remove Manegarm. When the Corp had one credit it could no longer rez the scouted HQ guard. Boomerang and Overclock secured the last remote steal for 8–3 on turn seven.
- **Security IV, capetown-night/14.** Against Earth Station, a manual line won 8–0 on turn eight. After marking HQ ice with Boomerang, running Archives and then HQ flipped Earth Station and collected two credits from Express. Bankhar took three Tocsin subroutines as damage, leaving exactly two credits for Shibboleth to pass Afshar and steal Offworld Office. The pilot won the same deal on turn 17.
- **Security I, security-training/114.** The pilot paid through Colossus and lacked the three credits to trash Clearinghouse. It then ended the turn with two cards against three advancements. Installing Gourmand before that run let the Runner trash Clearinghouse for free and hand off an 8–0 win. The shared pilot now uses its last safe draw when an identified Clearinghouse would kill it. It won this deal 8–4 on its own. The change did not flip any win or loss in the independent ladder sample.

## Tuning trials

On 1,440 separate development deals with the route chosen up front, the previous ladder cleared at 76.2%, 58.8%, 46.5% and 34.2%. The following comparisons used the same seeds and kept other rules fixed within each trial.

- Removing the free Superconducting Hub at IV raised clears from 34.2% to 40.8%. Median turns in a lost finale rose from nine to eleven. Scoreless losses fell from 14.6% to 10.7% of attempts. Removing the commander or the free rez as well gave 44.8% in each trial. The latter two create visible decisions about servers, ice and the Corp’s credits, so both stayed.
- Removing the Security II guard triggered by stealing hardware raised clears to 60.9%. Giving II the normal five starting credits raised that to 66.7%. III cleared at 59.4% with five credits and 53.2% with eight. IV with no Hub and eight credits cleared at 45.6%. That leaves the same budget for III and IV and keeps both guards worth scouting.
- In 499 matched Memory wipe deals, using Nightmare Archive at I instead of Nico Campaign gave 74.5% versus 73.5% clears. At II it gave 61.5% versus 66.5%. The card changes how players value damage and points, and its effects reset between jobs. The same deck now appears at every tier, keeping prep consistent. The 499 deals were the Memory wipe subset of 5,760 starts under security-archive.

## Reproduce the final ladder

From the game directory, run the following command. The optional last argument is an offset for splitting the sample. Each line is one attempt. Pair on the deal index and Security when comparing approaches.

```sh
./with-bun bun heist/securityBench.ts security-audit 1440 0 > /tmp/heist-security.jsonl
```

For the two capetown-night hands, use the normal public route and equipment planner, MuslihaT with Built to Last at index 14 and MuslihaT with Precision Design at index 15. The numerical ladder uses its own balanced rotation of all twelve divisions.
