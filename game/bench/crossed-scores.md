# Do the scoring changes help against different opponents?

The clearest benefit was against the original Runner on decks rich in ambushes. There the final Corp won seven more games out of 128. Against the updated Runner it won one more. On a separate, broader mix of 256 lists it lost one win against each Runner. **Neither panel establishes a general improvement against the final Runner.**

## Wins on fresh deals

Each cell counts Corp wins. Each row uses the same deck pairs, seeds and rules as the other row on that panel. Workshop is the pilot from the [remote defense study](uncontested-remotes.md). Field is the combined candidate. Original refers to the Hard Runner at `825164f3e`. Both Hard seats know the registered lists.

| Panel | Corp | Original Runner | Workshop Runner | Field Runner |
|---|---|---:|---:|---:|
| Broad, 256 deals | Workshop | 141 | 138 | 139 |
| | Field | 140 | 137 | 138 |
| Ambush, 128 deals | Workshop | 60 | 65 | 63 |
| | Field | 67 | 66 | 64 |

On the broad panel the new Corp gained two wins and lost three against each Runner. The win-rate difference was −0.4 percentage points (95% paired interval −2.7 to +1.8). On the ambush panel it gained nine and lost two against the original Runner (+5.5 points, +0.5 to +11.5), compared with ten gains and nine losses against either updated Runner (+0.8 points, −6.3 to +7.9).

With the final Corp held fixed, the Field Runner gained two wins over the original on the broad panel (+0.8 points, −3.7 to +5.3) and three on the ambush panel (+2.3 points, −5.0 to +9.8). Against Workshop Corp the changes were +2 and −3 wins. Changing the Corp shifted this Runner comparison on the ambush panel by +4.7 points (approximate 95% interval −1.4 to +10.8). Field Runner lost one broad-panel win and gained two ambush-panel wins relative to Workshop Runner against either Corp.

## Which decisions changed?

With Field Runner fixed, the Corp changed at least one action in **20 of 256 broad games and 61 of 128 ambush games**. The following counts check the first plan per game to score a winning agenda behind ice within one or two turns. Installation can change a card's handle, so the test matches the agenda title and may count another copy.

| Check | Broad | Ambush |
|---|---:|---:|
| Games where the Corp chose such a plan | 29 | 11 |
| Named agenda scored by deadline | 23 | 11 |
| Games where the plan was the first action change | 12 | 1 |
| Named agenda scored by deadline in those games | 8 | 1 |

The first action change in one broad game was a draw to find a missing piece. In the 12 broad games where it was a protected scoring plan, one loss became a win and one win became a loss. Following a plan successfully does not tell us that the old choice would have lost.

In `secure-finish-v1-efbd6ac2797588ed6b8f`, the Corp trailed 4–5 on turn nineteen. Workshop played Self-Growth Program and lost SSL Endorsement from HQ on turn twenty. Field took a credit instead, then scored SSL Endorsement in Server 1 on turn twenty-one as planned. In `secure-finish-v1-34575cc59626cec8e869`, both Corps lost Priority Requisition from the remote on turn eighteen. The Runner later stole Project Atlas against Field. Workshop scored that title instead.

In the only broad-panel win lost by Field Runner relative to Workshop against Field Corp, both Runners reached turn five with zero credits and a threat from Vladisibirsk City Grid. Field checked HQ and missed. Workshop banked a credit. On turn six Workshop managed two Dirty Laundry plays and Diesel, ending with eight credits. On turn seven it played Trick Shot, ran HQ and Archives, and took Offworld Office with Deep Dive for an 8–5 win. Field ended turn six with no credits and lost 6–7 on turn fifteen. This illustrates a cost of urgent probes. Later events and decisions also differed.

## Deck selection and limits

The archive-wide engine smoke test had already used the public NetrunnerDB lists. The two panels hold out lists from policy tuning and use new pairings and shuffles. See [the archive preparation](layered-runs.md) and [the prior panel](uncontested-remotes.md). For the ambush panel exclude 48,914 reserved registrations and 174 local fixtures. For the broad panel also reserve the ambush selections. In each panel exclude decks sharing at least 80% of the mean deck size in card copies with a prior, local or selected list on that side. Keep the 55-card maximum, eight-ice and three-breaker minimums and publication years at most one apart.

- Ambush pairs include two or more copies of a single trap and at least three nonpublic agendas requiring four or five advancements. There are 43 Cerebral Overwriter, 43 Urtica Cipher and 42 Project Junebug pairs.
- Broad pairs cover 64 Corp and 33 Runner identities. Use 64 lists per group in priority order. First take the [fast-advance label](strategyTags.ts). Next classify as glacier with at least 16 ice including four costing at least five credits, then rush with at least four agendas costing three or fewer advancements. The fourth group contains other eligible lists.

We kept the comparison totals unopened until the policy revisions were frozen and the final matches complete. An early format check displayed one unchanged result in the broad comparison of Workshop and an intermediate Corp. It did not inform policy changes. Earlier candidates and development matches are reported separately in the companion archive. These mixes of historical lists are deliberately balanced and can favor unusual builds. They do not measure play against people.

## Reproduction

The [matched CSV](crossed-scores.csv.gz) gives the public deck IDs, seed, panel, group and six Corp win indicators per deal. Runner wins are the complements. Use [paired_interval](nrdbHoldout.py) on gains and losses within each panel. For the interaction take the mean difference between the two paired Runner effects and use 1.96 standard errors across deals. Intervals are pointwise and assume independent games. Shared cards and identities can introduce correlation.

Unpack the companion `Corp-data.zip` into an empty directory outside the checkout. It contains the full deck pairs, so no archive download is needed to replay these comparisons. Use Python 3.10+, Git and Bun 1.4.4. The setup reads Git objects at `825164f3e` for the engine and original Runner, then applies the archived pilot patches in separate directories.

```sh
shasum -a 256 -c SHA256SUMS
python3 prepare.py /path/to/netrunner
cd secure
python3 -B expanded.py
python3 -B follow.py
TRACE=secure-finish-v1-78c78146fd14c38b87b2 bun extra.ts Field Field 1
```

The archive README gives the commands for each arm and for rebuilding the observer. With Field Runner fixed, it records the first different Corp action and the first planned secure finish per game. It compares the promised card and deadline with score and steal events. Replay checks cover the original winner, condition, points, turn and decision counts. The ambush records additionally preserve every action key. The observer never supplies hidden outcomes to a pilot.
