# Historical decks with server defenses

The Hard Runner made fewer unsuccessful repeat attacks against known copies of Ash in development. In 30 fresh matchups, known Ash was too rare to test this reliably. For the decisions that motivated the changes, see [six attacks on an Ash remote](replay.md) and [one credit against a forced encounter](psi.md).

## What we tested

We matched 180 new shuffles of 111 historical NetrunnerDB pairings from the [run-sequence](../sequences/deals.jsonl.gz) and [jack-out](../access-exits/deals.jsonl.gz) studies. We kept each original pairing. These public lists span 2013–2025, with 26 Corp and 27 Runner identities.

[Selection](registrations.py) gives the rarest upgrades first choice of Corp lists. Within each group, it prioritizes decks with more copies, then sorts by registration ID. It cycles through the smaller groups to get 36 shuffles per upgrade. This deliberately overrepresents rare upgrades. The decks and selection rule were fixed before testing the updated Runner.

We selected a second panel of 90 fresh shuffles before the final test. We prioritized unused Corp lists and paired each with a different Runner registration from the same year. Before opening results we set a workload limit. We would test every third pair first and play the rest only if the host's one-minute load average fell below 100 during that run. It stayed above the limit. We tested **30 fresh matchups**, six per upgrade. Nine of the 27 Corp registrations and all 30 Runner registrations were absent from the first panel.

Both seats play at Hard difficulty. Matchups use the same Corp pilot, deck registrations, shuffle seed and game rules. The engine uses `a8f057268` with a seat projection for public upgrades that can still affect the current run after being trashed. We replayed the original pilots without that addition and got the same action sequences and outcomes in all 180 games. For the next comparisons we added public ice annotations that say where an installation comes from and whether it is required. Replaying the original pilots on all 36 development shuffles with those ice cards reproduced every game record. The 30 fresh games in each arm also include the new public psi bid limits.

We record the following after the engine resolves each choice. Neither pilot sees the observations.

- A game counts toward **installed** or **rezzed** once per title if a copy appeared in that state in a server root.
- An **effect** is an Ash trace, or an accessed agenda with an active steal surcharge or restriction from one of the other upgrades. We check the contributing sources at the time of access, even if the upgrade has left play. This excludes deterrence, costs that prevented access altogether and Old Hollywood Grid when the Runner already has a matching title.
- **Passed** means the Runner beat that trace or took that agenda on this access. Beating Ash does not imply there was an agenda to steal. Declining to pay is not necessarily a mistake.
- **Known Ash** means the same installed copy was identified or remembered in the Runner's view when initiating that run. **Blocked and left** means the Corp won the trace and the Runner did not trash that copy during the run. Such runs can still earn income or force the Corp to spend credits.

## Development matchups

Inspecting the first update helped us identify a mistake in pricing runs that change servers after passing the ice. The second update below includes that correction. Each row covers the same 180 shuffles. All games finished.

| Hard Runner | Wins | Gained / lost vs. original | Games with any effect | Known Ash traces | Known Ash blocked and left | Unknown Ash blocked and left |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| [Original](before.jsonl.gz) | 76 | — | 41 | 15 | 8 | 16 |
| [First update](interim.jsonl.gz) | 80 | 7 / 3 | 39 | 5 | 1 | 14 |
| [Second update](after.jsonl.gz) | 79 | 7 / 4 | 39 | 2 | 0 | 13 |

The second update faced fewer Ash traces. Both times it faced a known Ash, it lost the trace and trashed Ash. The other four upgrades applied to only 4–6 agenda accesses each. Before the updates, nine accesses still had a steal restriction or surcharge after the upgrade was trashed. Neither update had any such access. The Runner can change access order or avoid a defended server altogether, so these counts compare different sets of attempted steals.

| Upgrade | Installed games | Rezzed games | Effects | Passed |
| --- | ---: | ---: | ---: | ---: |
| Old Hollywood Grid | 24 → 24 | 10 → 9 | 4 → 4 | 0 → 0 |
| Ben Musashi | 22 → 22 | 7 → 8 | 4 → 5 | 2 → 3 |
| Strongbox | 23 → 26 | 6 → 6 | 5 → 6 | 3 → 3 |
| Red Herrings | 25 → 24 | 5 → 5 | 4 → 5 | 1 → 1 |
| Ash 2X3ZB9CY | 43 → 41 | 27 → 23 | 44 → 26 | 6 → 3 |

Arrows compare the original with the second update across all 180 games. Some decks contain several upgrades.

On `server-guard-v1-3db084e0fdd47f67-0`, Ash stopped both Runners by surprise on turn 6. The original Runner tried the same server again on turns 8 and 11. Both times it lost the trace with no bids and left Ash installed. The first update never faced a second trace. The Corp won both games.

There is a cost to trying to remove a defense. On `server-guard-v1-122dc93987823c03-3`, Silhouette exposed Old Hollywood Grid on turn 15. On turn 16 the original Runner drew a card. The first update tried to remove the Grid, but the Corp rezzed Hortum and stopped the run. The original Runner won on points on turn 31. The first update flatlined on turn 23. The Grid never blocked a steal in either game.

On `server-guard-v1-cc3e9b9827cffe88-0`, the first update used Sneakdoor Beta to run Archives for access to HQ on turn 8. It had just seen Ash block access there. With only two credits it lost the trace and could not trash Ash. The second update took a different path before this decision. It used Sneakdoor Beta to trash Ash on turn 7 and a replacement copy on turn 8. It stole Government Takeover on turn 16 to win.

The sole change of winner between the two updates was a loss on `server-guard-v1-b835fc6b47259e9b-1`. Both stole Mandatory Upgrades through Sneakdoor Beta on turn 16. The first update repeated that run twice before playing Emergency Shutdown. The second played Emergency Shutdown, drew a card and played Sure Gamble. The Corp never installed Strongbox or any of the other four upgrades.

## Fresh matchups

The [original Runner](fresh-before.jsonl.gz) won 18 of 30 games. The [Runner with the additional psi changes](fresh-after.jsonl.gz) won 17. One win became a loss. All games finished. Action sequences changed in 11 games. Only five games per version produced a watched effect.

- Ash won every trace, five against the original Runner and seven against the update. The Runner trashed Ash in three and five of those runs, respectively. Only one trace was against a copy known when the run started. The updated Runner trashed it.
- Red Herrings imposed a surcharge on two accesses per version. Strongbox applied once against the original Runner. None of these agendas were stolen. All three original restrictions were from upgrades already trashed. Both updated restrictions were from an installed copy. Ben Musashi and Old Hollywood Grid never affected an agenda access.
- Each version resolved three psi games from Akiko Nisei and one from Caprice Nisei, with identical bids. This panel gives little evidence about the psi changes.

The lost game, `server-guard-v2-005170c9621b36ff-0`, diverged on turn 2. Architect had just installed Eli 1.0 and Executive Boot Camp during a run on R&D. The original Runner repeated the run, letting Architect install Jackson Howard. It stole nothing on this run and won on turn 7. The updated Runner took two credits from Armitage Codebusting. On turn 11 it lost a trace to a previously unknown Ash and trashed it. The Corp won on turn 12. None of the five watched upgrades was in play at the first changed decision.

The smaller sample offers very few chances to test repeated attacks against known defenses. These results do not establish an improvement in overall win rate.

## Reproduce

Run from the repository root with Bun 1.4.4 and Python 3. First inspect the archived results, then replay the fresh matchups.

```sh
dir=game/bench/server-defenses
python3 "$dir/report.py"
python3 "$dir/report.py" fresh

study=$(mktemp -d)
mkdir "$study/fixed" "$study/update"
rev=034ad193d
git archive a8f057268:game '*.ts' '*.mjs' '*.json' | tar -xf - -C "$study/fixed"
git archive "${rev}:game" '*.ts' '*.mjs' '*.json' | tar -xf - -C "$study/update"
git diff 8ba7c2393^ 8ba7c2393 -- game/engine/match.ts game/engine/projection.ts | (cd "$study/fixed" && git apply -p2)
cp -R "$study/fixed" "$study/engine"
git diff a8f057268 "$rev" -- 'game/engine/cards/*/ice*.ts' | (cd "$study/engine" && git apply -p2)
git diff a8f057268 "$rev" -- game/engine/cards/shared/events.ts | (cd "$study/engine" && git apply -p2)
python3 "$dir/registrations.py" fresh > "$study/deals"
for version in fixed update; do
    CORP_GAME="$study/fixed" game/with-bun bun --smol "$dir/play.mjs" "$study/engine" "$study/$version" "$study/deals" > "$study/$version.rows"
done
python3 "$dir/report.py" fresh "$study/fixed.rows" "$study/update.rows"
```

For the 180 development matchups, omit `fresh` from the registration and reporting commands, set `rev=99b5384e6` and omit the diff for `events.ts`. For the first update, instead set `rev=8ba7c2393` and omit the ice diff too. To inspect a single game, append one shuffle seed to the `play.mjs` arguments. Add `--trace` after the seed to print each decision. Records include a digest of both seats' action keys and the Runner's credit pool, clicks and hand size on affected agenda accesses.
