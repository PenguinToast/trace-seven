# Three raids and a changing opening hand

Edition 16 plays three of four raids, then Headquarters. The extra raid gives a kit earned on raid two a whole match before the finale. After each win, its signature can take the guaranteed lead slot as early as the next job. The other guaranteed slot is still the sideboard pin. Players can keep either selection until they want to change it. The starter still determines records, and only one kit is banked at debrief.

The first and second pickups replace Side Hustle and Verbal Plasticity. The third replaces one Sure Gamble and one Clean Getaway. The deck stays at 30. The third win therefore trades some general income for a specialized card. This can hurt when an expensive finale goes long. The outgoing cards are visible before committing to the job. Jeitinho always gets its third copy from Daily Casts. Security III and IV now count watched-central breaches in any two distinct raids. There is no new timer.

## Three hand-played comparisons

I chose Runner moves, pins, equipment and routes from a terminal view of the Runner’s legal moves, hand, public board and scouted reports. The normal Corp AI played the other seat. The harness advanced forced choices and routine approach/continue windows automatically. The same seed, Corp, Runner and choices through raid two were replayed into both formats. I played the remaining branches by hand. I knew the earlier branch by the time I played its pair. These are three comparisons with a shared opening, without independent human participants or a blind ordering of endings.

Both lengths in the main comparison kept the original signature in the lead slot. I then played additional branches with the new lead selector. Scores are Runner–Corp. Total turns sum the turn number at the end of each job, including a Corp win before the Runner acted. They measure game length, not minutes. All branches used the ordinary heist deal and a fresh match seeded with the heist seed plus `/` and the job ID.

| Runner and seed | Shared raids | Added raid | Two raids, HQ score and total turns | Three raids, HQ score and total turns |
|---|---|---|---|---|
| Zahya vs NBN, `three-hand-1` | Warehouse, Lab | Evidence | 7–0, 6 turns | 7–2, 15 turns |
| Padma vs Jinteki, `three-hand-2` | Warehouse, Evidence | Lab | 3–7, 20 turns | 7–5, 23 turns |
| Esâ vs Weyland, `three-hand-4` | Audit, Lab | Warehouse | 8–2, 14 turns | 0–0 flatline, 8 turns |

**Zahya, Security I, attempt 1.** Started Docklands Pass with Tread Lightly. Switchboard and Index came home in the first two raids. The Paywall report and code gates made Sang Kancil worth pinning, and I took Makler and Sang Kancil into both finales. Evidence took one more turn. It gave me Salvage and Pichação. Pichação refunded a click on R&D and Salvage made Spin Doctor free to trash. The tight spot came after paying 8 to steal Bellona. I spent several turns funding another access. The headline difference of nine turns is mostly the finale, including different cards drawn and my decisions. Only one turn came from the new raid.

**Padma, Security I, attempt 1.** Started Docklands Pass with VRcation. After seeing Clinic, I chose Evidence for Salvage. Ballista held its server, so I finished on two asset trashes for the cash. In the short finale I had Switchboard, Pressure Spike and Orca. I twice got into Server 1 with too little money left to pay Magistrate Revontulet’s 3-credit steal cost. In the longer branch, the Corp scored Index during the Lab, so it kept Index as well as the skipped Perimeter. I still earned Conduit and could pin its Jailbreak support for Headquarters. I kept the same installed breakers, eventually trashed Magistrate and won through HQ. Conduit itself stayed in the stack or grip. The different outcomes do not isolate a single card.

**Esâ, Security III, attempt 5, four kits.** Started Swift with Overclock, published the Audit project for bad publicity, then left a three-advancement Index behind and finished the Lab for cash. Both scouted centrals started behind Maskirovka. In two raids I chose Cleaver and Boi-tatá and used the cheap central runs to reach 8 points. The extra Warehouse gave me Backup and Chisel, but my second HQ breach tripped the watched-central response and I left Perimeter with the Corp. My first attempt at the new finale was a clear pilot error. I attacked a stacked remote, lost both breakers, and later played Running Hot with an empty grip after paying its cost. I flatlined. I replayed the same finale from turn one, ran centrals first, and used Chisel to remove the R&D barrier. It ended **6–8 on turn 15** (20 total). Neither loss establishes that this deal was unwinnable.

## Replaying with a new lead

- **Zahya, Relay instead of Evidence.** I kept the shared first two raids and switched the guaranteed card to Swift for Relay. With Sang Kancil pinned and Tread Lightly drawn, I installed Swift and Sang Kancil, ran HQ with Tread Lightly, stole Perimeter from Server 1 and ran R&D. The Swift refund fit all five actions into turn one. At HQ I changed to Conduit and pinned Rigging Up. After the redraw, those two were still in hand. Rigging Up installed Conduit for 1 credit. I later used Chisel on N-Pot and won 7–2 on turn 11 by breaking into Server 3. Perimeter supplied two run credits there. The new system, the extra pickup and both earlier leads all saw play.
- **Padma, two branches.** With Pichação leading the Lab, I got a click back passing the R&D guard. A gamble on Karunā at Server 1 emptied my grip. I took credits instead of rebuilding my hand, and Bladderwort flatlined me in prep. From the previous successful Lab, I replayed HQ with Conduit and Rigging Up as my opening pair, swapping Pressure Spike for Unity. The first few multiaccess runs paid off, then the Corp guarded R&D and put a new Magistrate in play. I lost 3–8 on turn 14. This shows a real trade between reaching more cards and affording steals. The changed pin and gear prevent attributing the loss exclusively to Conduit.

I initially skipped Relay in all three longer runs. The successful Relay branch is a reason to look again at a timed job when the earlier rewards changed my setup. All four jobs are now offered every time. Systems, loot, Audit timing, contacts and the Corp still vary. The job menu itself has less variety.

## Matched self-play

Run from the game directory.

```sh
./with-bun node --experimental-strip-types heist/campaignBench.ts --lengths third-site 240
./with-bun node --experimental-strip-types heist/leadBench.ts lead-line 480
```

The length trial holds the two initial jobs and skipped system fixed. The longer version visits the fourth map slot as its last raid. In fresh starts this gives Warehouse, Lab, Relay and leaves Evidence. Each cohort balances all 12 Runner/Corp combinations. Fresh uses the real one-kit sideboard restrictions. Mixed uses varied starters and the unrestricted benchmark pool. Both sizes keep the opening lead on the starter. The first two raids use identical policies, the same hidden deal and the same public reports. The decks can diverge after the fork.

| Cohort, 240 pairs each | Two-raid wins | Three-raid wins | Difference, paired 95% interval | Mean total turns, two → three | Mean Runner action decisions, two → three |
|---|---|---|---|---|---|
| Fresh I | 182 (75.8%) | 188 (78.3%) | +2.5 pp [−3.5, +8.5] | 14.90 → 16.70 | 68.0 → 75.3 |
| Mixed I | 207 (86.3%) | 209 (87.1%) | +0.8 pp [−5.0, +6.6] | 13.52 → 15.82 | 61.9 → 71.0 |
| Mixed IV | 105 (43.8%) | 109 (45.4%) | +1.7 pp [−6.1, +9.4] | 14.69 → 17.29 | 65.9 → 76.3 |

The paired interval uses 1.96 times the standard error of the per-seed win difference. Action decisions count Runner prompts during their action phase, including end-turn prompts. They exclude mulligans and in-run decisions. Mean HQ turns changed by −0.07, −0.36 and −0.05 respectively. Fresh runs earned 1.90 → 2.69 kits on average. The extra job added about two turns, and most starts still reached HQ. These results do not establish a win-rate advantage for either format or estimate a human win rate.

We also replayed the other legal raid from the last fork. The two choices produced different winners in 49/238 fresh, 48/238 mixed I and 85/238 mixed IV deals that reached it. For fresh starts Relay alone won 24, Evidence alone won 25. Those are hindsight counts. Some changes are due to deck order and subsequent bot actions. They do not show that a player can predict the winning option.

## Is it worth changing the lead?

The second trial pairs three policies on 480 deals per cohort. The route, equipment and pin policy are shared. The switching policy reads the public job, pin and scout reports. It favors Conduit for the Lab, Swift alongside run events and central-specific leads for HQ. The fresh route here ends with Evidence, so compare policies within this table.

| Cohort | Original lead throughout | Switch only at HQ | Switch whenever useful |
|---|---|---|---|
| Fresh I | 368/480 | 367/480 | 368/480 |
| Mixed I | 409/480 | 416/480 | 418/480 |
| Mixed IV | 232/480 | 233/480 | 234/480 |

In fresh starts the switching pilot installed the actual recovered opening card in 150/456 Lab jobs, 22/453 Evidence jobs and 127/135 finales when it changed leads. Mixed I and IV installed 260/289 and 246/296 changed HQ leads. The policy usually played the card at HQ. In a short job an immediate run often took priority. Switching at every opportunity showed no reliable overall advantage. It is optional and the last choice persists.

An isolated variant discounted the first install of the selected earned card by 2 credits during raids two and three. Fresh Lab installs rose to 166/456 and Evidence to 23/453. Wins moved by +3, −3 and −2 per 480 deals. Even removing that credit cost entirely left Evidence installs unchanged in a 240-deal check. We discarded the discount. No recurring modifier, new currency or automatic rig install was added. The open question is whether people can reliably turn intel into a better choice of route and opening pair. This needs more human play and a planning policy that chooses the pin and lead together.
