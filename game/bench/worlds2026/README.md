# Worlds 2026 self-play

The [top-cut video review](top-cut.md) connects decisions in rounds six and seven and both grand finals games to changes in Hard Skirmish. It includes a comparison against the previous pilot on the same deals.

Each matchup asks two questions. How well does Hard play this list, and how well does the other side respond to it? To isolate a change, keep the opposing pilot fixed and repeat the deal with the same starting decks and shuffle. Later draws can diverge as decisions change. The policies use card behavior and the two registered decklists. They never get a pilot name, tournament placement, hidden hand or shuffled order.

The results below describe the original Worlds release (`92a13086`). The [Magdalene follow-up](magdalene.md) checks identity use, hosted programs and the different R&D plans against both versions of the Corp. The [Deep Dive study](deep-dive.md) replays missed opportunities and checks how the Runner survives successful runs.

The [psi study](psi.md) tests whether an opponent can predict the bid. The [follow-up](psi-losses.md) replays losses to uniform bidding and checks variation at each Skirmish difficulty.

The [turn planning study](planning.md) replays losses against people, checks remembered cards and compares both pilots on every published pairing, including pairings between the cut and Swiss pools.

## Field

The [official top 16](https://tournaments.nullsignal.games/tournaments/5132/standings) supplied 32 registrations. [The cut](cut.json) maps every placing to the [playable decks](../../data/worlds.json). They account for 1,519 cards excluding identities. All lists passed Standard validation. Three Corporation registrations share Crunchums’s list. Peter M and London share a Runner list. Counting each distinct deck once gives 14 Corps, 15 Runners and 210 matchups.

[Always Be Running](https://alwaysberunning.net/tournaments/5464/2026-world-championship) linked 142 public registrations. The 26 also published by cut players matched the official lists after normalizing printings. From the other 116, removing four repeats of cut lists and one further duplicate left [53 Corps and 58 Runners](swiss.json). These 111 lists are offline opponents only. For example, the key `nrdb97272` refers to [decklist 97272](https://netrunnerdb.com/en/decklist/97272). The comparison covers published lists and can differ from the full Swiss field.

## Results on new deals

The pilots were frozen before these comparisons. The cut used 30 deals per pairing. The separate Swiss pool used two deals for each of 3,074 pairings. Each row changes just the named seat against the same previous opponent. Flips count losses turned into wins and wins turned into losses. The last column gives percentage points and approximate paired 95% intervals over these deals.

| Lists | New pilot | Deals | Previous wins | New wins | Flips gained / lost | Change in points |
|---|---|---:|---:|---:|---:|---:|
| Top cut | Corp | 6,300 | 3,516 (55.8%) | 3,667 (58.2%) | 315 / 164 | +2.40 (+1.72 to +3.08) |
| Top cut | Runner | 6,300 | 2,784 (44.2%) | 2,941 (46.7%) | 909 / 752 | +2.49 (+1.23 to +3.76) |
| Swiss | Corp | 6,148 | 3,261 (53.0%) | 3,335 (54.2%) | 169 / 95 | +1.20 (+0.69 to +1.72) |
| Swiss | Runner | 6,148 | 2,887 (47.0%) | 3,014 (49.0%) | 832 / 705 | +2.07 (+0.82 to +3.31) |

With **both** new pilots on the cut deals, the Corp won 3,507 games, compared with 3,516 when both were on the previous policy. Testing the seats one at a time reveals gains the overall split hides.

The results are uneven. The Corp improved against 13 of the 15 Runner lists. The Runner improved against 10 of 14 Corp lists. Peter M’s Precision Design went from 135 to 225 wins out of 450, with R&D exhaustion losses dropping from 106 to 43. Across the five Magdalene decks the Runner went from 599 to 718 wins out of 2,100. Whiteblade111 improved from 80 to 111 out of 420 but still struggled. The jxue16 Runner lost 21 wins in this batch. Across the four top-cut seed sets used for development and confirmation, it finished tied at 723 wins each in 1,330 deals.

As a check outside Worlds, another 17 Corp and 13 Runner presets played 12 deals per pairing, then repeated with three legal playsets changed in each deck. On the 2,652 stock deals, the Corp stayed at 1,538 wins and the Runner went from 1,114 to 1,138. On 2,652 altered deals, the Corp went from 1,626 to 1,628 and the Runner from 1,026 to 1,045. These smaller changes are consistent with no effect.

These are outcomes against simulated opponents. They measure the effects of changing the pilot against a fixed opponent, with no estimate of win rate against tournament players. Several lists have the same identity or share many cards. The Swiss pool was excluded from model fitting, though earlier deals on it informed policy development. Individual list differences have fewer observations than the totals.

## What changed the decisions

- **Precision Design** kept recovering Flood the Market before it could use it. In `wc26-cut-paired/worlds26-11-corp/nrdb98898/1` the Corp recovered the operation on turn seven, discarded it, then recovered it again on turn eight. Its sparse ice triggered a central-defense rule even when occupied remotes powered its scoring plan. The new Corp keeps the operation, recovers missing ice and lets productive remotes compete after urgent central checks. Across 225 matched games with this list, Flood discards fell from 499 to 30, plays rose from 226 to 302 and R&D exhaustion losses fell from 51 to 28. Corp wins rose from 67 to 115. Winning steals from remotes rose from 21 to 30, a cost of committing earlier.
- **Magdalene** routinely spent clicks for credits with Coalescence in the grip, played Ritual with too few clicks left and missed installs at cleanup. In 1,050 development games the first pass on draw, economy and discard timing reduced basic credit clicks with Coalescence in hand from 4,605 to 740. Ritual plays drawing at most one card fell from 617 to zero. Installs taken from the identity’s offer rose from 558 to 2,309. A later test kept a payoff such as Deep Dive in hand. Across 2,016 fresh games on the four cut lists with that card this gained 45 wins. On 1,908 Swiss games it gained eight, within sampling noise. Raising the priority of all three runs lost 14 wins in 1,680 development games, so run priorities stayed unchanged.
- **Counterplay** matters even with strong central ice. In `wc26-cut-paired/nrdb99046/worlds26-10-runner/3` Eru Ayase-Pessoa came down on turn four. The Runner used Archives on turns five, six and seven to get around the ice on R&D. The Corp now checks whether a tag lets it remove a live alternate route. In 1,050 targeted deals, this change alone gained 56 wins. Proactively icing Archives instead gained 12. The Runner also checks whether a successful run enables a tag followed by lethal damage, including whether the Corp has the clicks and credits left when it actually offers the tag.

## Estimating agendas

One small [Runner estimate](../../ai/remoteBelief.ts) predicts whether a facedown remote has an agenda. The open-list version adds the Runner’s credits and five counts or shares derived from the registered Corp list and visible cards. All other modes retain the board-only model. The simulator consults the actual root only for the training label. It records the first action window of each Runner turn and skips known agendas.

The collection contained 13,860 games, with 141,346 observations for fitting and 29,494 for validation. Whole deals with repetition index modulo five equal to three went to validation. The Swiss lists were excluded from both steps. On 63,391 separate Swiss observations across 6,148 games, the previous model’s mean squared probability error was 0.07276. Refitting its 18 inputs on the same new examples reached 0.05870. The six extra inputs lowered this to 0.05147. That measures prediction quality. The win comparisons above measure play.

## Corp lists

Each row covers 450 deals. The second column gives wins by the previous Corp. The third uses the new Corp against the previous Runner. The last column gives wins by the new Runner against the previous Corp. Changes in parentheses compare each seat to its own earlier result.

| Registered by | Previous Corp | New Corp piloting | New Runner facing this deck |
|---|---:|---:|---:|
| Crunchums, Janktivist, cableCarnage | 303 | 303 (+0) | 175 (+28) |
| AugustusCaesar | 243 | 252 (+9) | 221 (+14) |
| Whiteblade111 | 255 | 255 (+0) | 193 (-2) |
| jxue16 | 298 | 293 (-5) | 137 (-15) |
| davz131 | 236 | 236 (+0) | 213 (-1) |
| laura_42 | 274 | 289 (+15) | 199 (+23) |
| Ebrey | 297 | 308 (+11) | 179 (+26) |
| sebastiank | 242 | 243 (+1) | 213 (+5) |
| Peter M | 135 | 225 (+90) | 338 (+23) |
| London | 300 | 302 (+2) | 161 (+11) |
| nervousnightjar | 206 | 212 (+6) | 238 (-6) |
| Lia | 243 | 252 (+9) | 216 (+9) |
| Evendur | 232 | 245 (+13) | 235 (+17) |
| OF15-15 | 252 | 252 (+0) | 223 (+25) |

## Runner lists

Each row covers 420 deals. The second column gives wins by the previous Runner. The third uses the new Runner against the previous Corp. The last column gives wins by the new Corp against the previous Runner. Changes in parentheses compare each seat to its own earlier result.

| Registered by | Previous Runner | New Runner piloting | New Corp facing this deck |
|---|---:|---:|---:|
| Crunchums | 247 | 247 (+0) | 167 (-6) |
| AugustusCaesar | 253 | 253 (+0) | 189 (+22) |
| Whiteblade111 | 80 | 111 (+31) | 344 (+4) |
| Janktivist | 172 | 181 (+9) | 252 (+4) |
| jxue16 | 241 | 220 (-21) | 205 (+26) |
| davz131 | 134 | 153 (+19) | 298 (+12) |
| laura_42 | 142 | 165 (+23) | 289 (+11) |
| Ebrey | 225 | 237 (+12) | 227 (+32) |
| sebastiank | 141 | 175 (+34) | 289 (+10) |
| cableCarnage | 228 | 232 (+4) | 196 (+4) |
| Peter M, London | 102 | 114 (+12) | 328 (+10) |
| nervousnightjar | 224 | 219 (-5) | 214 (+18) |
| Lia | 210 | 211 (+1) | 212 (+2) |
| Evendur | 237 | 259 (+22) | 188 (+5) |
| OF15-15 | 148 | 164 (+16) | 269 (-3) |

## Registered pairs

| Place | Swiss | Official decklists | Corp | Runner |
|---:|---:|---|---|---|
| 1 | 6 | [Crunchums](https://tournaments.nullsignal.games/tournaments/5132/players/60436/view_decks?back_to=standings) | Haas-Bioroid: Precision Design | MuslihaT: Multifarious Marketeer |
| 2 | 15 | [AugustusCaesar](https://tournaments.nullsignal.games/tournaments/5132/players/60410/view_decks?back_to=standings) | AU Co.: The Gold Standard in Clones | Virtual Intelligence, P.I.: “You Can Call Me Vic” |
| 3 | 13 | [Whiteblade111](https://tournaments.nullsignal.games/tournaments/5132/players/60459/view_decks?back_to=standings) | NBN: Reality Plus | Magdalene Keino-Chemutai: Cryptarchitect |
| 4 | 14 | [Janktivist](https://tournaments.nullsignal.games/tournaments/5132/players/60331/view_decks?back_to=standings) | Haas-Bioroid: Precision Design | René “Loup” Arcemont: Party Animal |
| 5 | 1 | [jxue16](https://tournaments.nullsignal.games/tournaments/5132/players/60426/view_decks?back_to=standings) | NBN: Reality Plus | Sebastião Souza Pessoa: Activist Organizer |
| 6 | 5 | [davz131](https://tournaments.nullsignal.games/tournaments/5132/players/60389/view_decks?back_to=standings) | Nuvem SA: Law of the Land | Magdalene Keino-Chemutai: Cryptarchitect |
| 7 | 9 | [laura_42](https://tournaments.nullsignal.games/tournaments/5132/players/60387/view_decks?back_to=standings) | LEO Construction: Labor Solutions | Magdalene Keino-Chemutai: Cryptarchitect |
| 8 | 10 | [Ebrey](https://tournaments.nullsignal.games/tournaments/5132/players/60438/view_decks?back_to=standings) | Ob Superheavy Logistics: Extract. Export. Excel. | Sebastião Souza Pessoa: Activist Organizer |
| 9 | 2 | [sebastiank](https://tournaments.nullsignal.games/tournaments/5132/players/60348/view_decks?back_to=standings) | Haas-Bioroid: Precision Design | Magdalene Keino-Chemutai: Cryptarchitect |
| 10 | 3 | [cableCarnage](https://tournaments.nullsignal.games/tournaments/5132/players/60296/view_decks?back_to=standings) | Haas-Bioroid: Precision Design | Sebastião Souza Pessoa: Activist Organizer |
| 11 | 4 | [Peter M](https://tournaments.nullsignal.games/tournaments/5132/players/60424/view_decks?back_to=standings) | Haas-Bioroid: Precision Design | Magdalene Keino-Chemutai: Cryptarchitect |
| 12 | 8 | [London](https://tournaments.nullsignal.games/tournaments/5132/players/60399/view_decks?back_to=standings) | NBN: Reality Plus | Magdalene Keino-Chemutai: Cryptarchitect |
| 13 | 7 | [nervousnightjar](https://tournaments.nullsignal.games/tournaments/5132/players/60435/view_decks?back_to=standings) | Nebula Talent Management: Making Stars | Sebastião Souza Pessoa: Activist Organizer |
| 14 | 11 | [Lia](https://tournaments.nullsignal.games/tournaments/5132/players/60396/view_decks?back_to=standings) | Ob Superheavy Logistics: Extract. Export. Excel. | Virtual Intelligence, P.I.: “You Can Call Me Vic” |
| 15 | 12 | [Evendur](https://tournaments.nullsignal.games/tournaments/5132/players/60232/view_decks?back_to=standings) | Ob Superheavy Logistics: Extract. Export. Excel. | MuslihaT: Multifarious Marketeer |
| 16 | 16 | [OF15-15](https://tournaments.nullsignal.games/tournaments/5132/players/60345/view_decks?back_to=standings) | AU Co.: The Gold Standard in Clones | Mercury: Chrome Libertador |

## Reproduce the comparisons

Run from `game/` with its normal dependencies. Freeze the previous Hard pilots while keeping both seats on the current rules engine. The first policy in each pair controls the Corp. `SPLIT=train` uses the cut, `SPLIT=test` uses the separate Swiss pool, and `SPLIT=all` crosses both. A full run can take several minutes.

```sh
work=$(mktemp -d)
git -C .. archive c869ece3 game ':!game/public' | tar -xf - -C "$work"
export BASELINE="$work/game/ai.ts" WORLDS_2026=1
SPLIT=train CORP_REVIEW=1 ./with-bun bun league.ts evaluate wc26-final 30 \
    baseline,baseline new,baseline baseline,new new,new > "$work/cut.jsonl"
SPLIT=test CORP_REVIEW=1 ./with-bun bun league.ts evaluate wc26-final-swiss 2 \
    baseline,baseline new,baseline baseline,new > "$work/swiss.jsonl"
python3 bench/summarize.py "$work/cut.jsonl" baseline,baseline > "$work/cut-results.json"
python3 bench/summarize.py "$work/swiss.jsonl" baseline,baseline > "$work/swiss-results.json"
```

The summary reports Corp wins overall and wins from the named side for individual decks. Subtract Corp wins from deals for the overall Runner result. Compare `new,baseline` to the reference for the Corp and `baseline,new` for the Runner. For a single replay, the seed is the prefix, Corp key, Runner key and zero-based repetition separated by slashes.

```sh
SPLIT=train CORP=worlds26-11-corp RUNNER=nrdb98898 \
    TRACE=wc26-cut-paired/worlds26-11-corp/nrdb98898/1 \
    ./with-bun bun league.ts evaluate wc26-cut-paired 2 baseline,baseline new,baseline
```

### Optional refit

This step needs CPU PyTorch 2.11.0. Gameplay and policy comparisons work without Python training. Keep shard order fixed when concatenating the three batches. The mixed batch rotates two older policies and the frozen Hard policy. The last batch swaps three legal playsets per side. The trainer rejects Worlds records stamped with the test or combined split.

```sh
batch() {
    i=0
    while [ "$i" -lt "$3" ]; do
        SPLIT=train SHARDS=$3 SHARD=$i ./with-bun bun league.ts collect "$1" "$2" "$4" || return 1
        i=$((i + 1))
    done
}
batch wc26-hard 30 3 baseline,baseline > "$work/fit.jsonl"
batch wc26-varied 18 2 baseline-mix,baseline-mix >> "$work/fit.jsonl"
PERTURB=both batch wc26-swaps 18 2 baseline,baseline >> "$work/fit.jsonl"
python3 bench/train.py "$work/fit.jsonl" "$work/open.json"
cmp data/openBelief.json "$work/open.json"
SPLIT=test ./with-bun bun league.ts collect wc26-check-swiss 2 baseline,baseline \
    | ./with-bun bun bench/measure.ts > "$work/predictions.json"
```

Pass `--board-only` to the trainer to refit the original input set on those deals. For other CPU counts, use `SHARD` and `SHARDS` to partition evaluation repetitions. Always compare the same complete set of seeds.
