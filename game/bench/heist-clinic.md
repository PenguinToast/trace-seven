# Clinic and the first two heists

The first two attempts still had meaningful pressure without a deadline. I won three of six in each batch. On the final rules I won two of three first attempts and one of three second attempts. These are practiced decisions in six fresh collections. They cannot establish that a typical newcomer will lose both attempts. I kept the first Warehouse as a predictable lesson, left the safe exit at +3 credits and kept the starting equipment, seven-point goal and selective deadlines.

## Hands

I picked the routes, exit, next signature, gear, plays, runs and responses using the Runner's projected seat. The harness took forced actions and let the normal Corp pilot play. Each pair started from an empty collection at Security I, with Zahya against Jinteki and Docklands Pass. Attempt two used a signature actually earned on attempt one. The six seed pairs were named before dealing. The batches use different deals. The final defense adjustment changed two of the 18 revised jobs. I replayed those two finales from the first changed decision, so the final rows below describe the shipped behavior. These are continuations of the same deals.

Scores put Runner first. A flatline ends the game regardless of points. The ice class in the table is the actual dealt class. Only a successful R&D scout guaranteed that information before equipping.

| Deal | Plan / ice | Signature | Key choice and consequence | Finale |
|---|---|---|---|---|
| alder.1 · before | Rush / barrier | Docklands Pass | Both safe exits. Switched from guarded R&D to HQ and stole the last points with a remote advanced. | Win 8–3, T12 |
| alder.2 · before | Clinic / barrier | Conduit | Chose both safe exits. Checked an advanced remote, then found four points in HQ with two runs while Clinic held 60 credits. | Win 8–4, T14 |
| inkstone.1 · before | Retaliation / sentry | Docklands Pass | Pinned AirbladeX and reached six. The Corp purged Conduit. I ran out of cards and the score plus Phật finished me. | Flatline 6–6, T13 |
| inkstone.2 · before | Clinic / code gate | Swift | Trashed Cohort and used Chisel on R&D. Passed on severing the income network, and a late Flood and guarded scores caught up. | Loss 5–7, T13 |
| veil.1 · before | Clinic / barrier | Docklands Pass | Stole Switchboard and Salvage. I checked a new remote with one card in hand and ran into Karunā. | Flatline 3–1, T4 |
| veil.2 · before | Clinic / code gate | Pichação | Stole Voltage. Chisel removed HQ’s only guard and my cheap repeated accesses won the race. | Win 7–1, T6 |
| dusk.1 · revised | Clinic / sentry | Docklands Pass | Stole Switchboard, lost the Evidence push and went in without a class report. Mayfly, then Boomerang, let me catch two consecutive agenda installs behind Ballista. I couldn't cover the next window. | Loss 5–7, T9 |
| dusk.2 · revised | Clinic / barrier | Swift | Took two safe exits. Paid to trash Magistrate twice, attacked both centrals and saved Boomerang for a two-advance remote. | Win 7–3, T8 |
| lemon.1 · revised | Retaliation / barrier | Docklands Pass | Took both safe exits, prevented early damage and removed Phật. Urtica emptied my grip at six points. I rebuilt and won with Conduit. | Win 9–5, T11 |
| lemon.2 · revised | Retaliation / code gate | Conduit | Took both safe exits. Conduit reached four counters but missed agendas and drew a purge. With the Corp on five I stole a three-pointer in the remote with too little grip to survive the steal. | Flatline 4–5, T14 |
| drift.1 · revised | Rush / sentry | Docklands Pass | Took Switchboard, left the Lab safely. R&D drew multiple layers so I used Boomerang and Mayfly to cross HQ’s Palisade for repeated multiaccess. | Win 8–1, T7 |
| drift.2 · revised | Retaliation / barrier | Swift | Both safe exits. Spent Boomerang on Boto behind Ivik to steal a remote agenda. At 6–6, I spent my last card on Sure Gamble. AirbladeX covered three of Karunā’s four damage. Keeping the card instead survives the hit but loses 6–7 on T16. | Flatline 6–6, T15 |

The lesson in the first Warehouse is easy to repeat. Every opener could use Sure Gamble, Archives and HQ on turn one. The consequential choice there was whether to spend the next turn trying to get Switchboard. The three second attempts on the revised build all took two safe exits, for 13 starting credits and two pinned pickups. Two of them still lost. A veteran opening with two safe exits merits more testing, especially with identities other than Zahya.

## What changed

On alder.2, Clinic reached turn 14 with seven protected, occupied remotes. It drew three times with an agenda already in hand because the pilot would replace an income asset only for an immediate score. It left two agendas in HQ. The new pilot can retire an income asset for a funded next-turn score, and prefers an equally well defended empty server. It keeps control assets such as Magistrate. Once three defended remotes are online, a funded Corp with no agenda and room in hand can draw ahead of installing yet more income.

This gives the Runner a visible signal. In dusk.1 a Public Health Portal disappeared. I ran the new card, saw Ballista rez, and spent Mayfly to get through. Saving Boomerang was valuable when Clinic refilled the same server. The opponent can make that move in Skirmish with the same pieces.

The Corp can protect a thin hand and cover an open central before adding a third layer elsewhere. This changed lemon.2 on T2 and drift.2 on T5. Both were previously agenda losses on T15 and T14 respectively. Both ended in flatlines with the new guard. This small sample supports a change in the decisions required, with no evidence here of a higher human loss rate.

## Paired checks

The bots were used for engineering comparisons. The earlier version was `f64995a`. The Runner pilot was fixed at that version's Architect in all pairs. Only the Corp policy varied in the final comparison. Neither pilot received the other seat's hand or hidden card identities.

| Clinic, 120 additional matched finales | Before | Revised |
|---|---:|---:|
| Corp wins by scoring | 54 | 71 |
| Corp flatline wins | 4 | 4 |
| Runner wins by R&D exhaustion | 2 | 2 |
| Runner wins by scoring | 60 | 43 |
| Median / 90th percentile end turn | 11 / 16 | 11 / 16 |
| Corp turns beginning the action phase with at least 20 credits | 742 | 616 |
| 90th percentile of peak Corp credits at start of action phase | 102 | 82 |

Of the 120 pairs, 21 switched to Corp wins, four switched to Runner wins and 95 had the same winner. Salvage can still build a large bank. This sample covers one opener and one opponent strategy.

On the original 48 tuning deals, the final policy raised Clinic wins from 31 to 32, moved the median end turn from 13 to 11 and reduced exhaustion wins from three to zero. I also tested swapping one Regolith for a third Flood (28 Corp wins), two Regoliths for Seamless Launch (33), and two for one of each (31) with an intermediate pilot. None justified losing the 18-asset identity.

Blindly transferring finale urgency and reserving every vacant lane hurt Skirmish. In one set of 24 games, the Precision Design / Fully Operational deck dropped from 15 Corp wins to six. Keeping its remotes occupied protects its income and draw engine. The finale's higher willingness to risk a score also performed poorly outside that opening, particularly in NBN. The final version shares defense and asset decisions and selects the risk setting once per board.

| Skirmish, 78 games per Corp | Before | Revised |
|---|---:|---:|
| Precision Design / Fully Operational | 44 | 49 |
| HB sparring | 46 | 43 |
| Jinteki sparring | 36 | 35 |
| NBN sparring | 43 | 43 |
| Weyland sparring | 43 | 45 |
| Total Corp wins | 212 / 390 | 215 / 390 |

Thirteen pairs flipped to Corp wins and ten to Runner wins. The totals do not show a general strength increase. The Skirmish set was used during tuning.

### Reproducing the comparisons

- Clinic uses `clinic-check-0`, `clinic-check-1`, and so on for tuning. For the independent 120, start at `clinic-holdout-0`. Keep the first 48 or 120 seeds where `profile(seed, 'jinteki').plan === 'assets'`. Use `planHeist('docklands_pass', 1, 1)`, take Swift in the Warehouse and Conduit in the Lab via `nextHeist`, and use the default sideboard. Equip Makler and Sang Kancil against barriers, Carmen and Sang Kancil otherwise. Generate via `heistDeal` and start a match with `seed + '/hq'`. This isolates the finale after two safe exits.
- Skirmish uses `sk-clinic-check2-0` through `sk-clinic-check2-77` per Corp list, with `nrdb99046`, `spar-hb`, `spar-jinteki`, `spar-nbn`, `spar-weyland`. Cycle Runner lists `spar-criminal`, `spar-anarch`, `spar-shaper` by index modulo three. Both seats play on Architect.
- Use separate memories, pass the active seat's projection to `choose`, apply the selected action, and stop on a winner. Count high-bank turns once on the first Corp action-phase decision per turn. Percentiles use sorted index `floor((n-1) * p)`.
