# Would the Corp put the winning agenda here?

Suppose the Runner can draw, pay through a server and keep enough cards in grip to survive the worst affordable trap. If the same actions also steal every plausible agenda, **the Runner can check without guessing**. Putting a trap there might still cost the Runner time and money. How much is that worth if it takes the Corp an entire turn and leaves HQ open?

We discarded a prototype that occasionally put a real agenda in such a server to make the trap believable. It gave up games in which the Corp could wait and build a server the Runner couldn't break.

## How Hard chooses now

For an agenda bluff, the [Corp](../ai/corp/decoy.ts) tries a plausible remaining agenda in the trap's place. It uses the same evaluation that chooses where to install a real one. Would the Corp prefer another remote? With that many visible counters and the tools the Runner can see, would it already have scored?

Sometimes an ambush can pass for an income asset if left unadvanced. Sometimes the Corp can use the counters even if the Runner ignores it. The [Runner tests](../tests/ai/counterThreat.test.ts) cover when paying to trash a card can still prevent a score after its ambush ability has fired.

The Corp also searches for a better use of the turn. It can [fund the rez before installing](../tests/ai/secureFinish.test.ts), or draw for a card that completes a score. The [scoring search](../tests/ai/distinctScore.test.ts) tracks which actions have already been taken so it can find sequences that earn a conditional extra click.

These estimates have limits. The bluff check substitutes up to four affordable designs for one hidden ice layer. The search for a safer score tries at most twelve first clicks. Neither pilot exhaustively searches Runner replies, particularly those that recover cards from the heap over multiple runs.

## Does changing the Corp undo the Runner's gains?

The [earlier tests](uncontested-remotes.md) kept the Corp fixed. A Runner that learned to read its tells might lose that advantage against a different opponent. We [crossed both Corps with three Runner versions](crossed-scores.md) on new NetrunnerDB decks.

Against the updated Corp, the latest Runner gained two wins over the original in 256 broad matchups and three in 128 trap matchups. Both intervals include a loss. The largest Corp gain was seven wins on trap decks against the original Runner. Against either newer Runner the gain on those decks was one win.

## Which losses still looked avoidable?

With both latest pilots playing, the Runner lost **202 of 384 games**.

| How the Corp won | Games |
|---|---:|
| Scored after Runner skipped a legal run on that remote | 118 |
| Scored despite a Runner attack on that remote | 21 |
| Installed from HQ and scored in one turn | 27 |
| Run restriction prevented a final-turn check as played | 2 |
| Flatlined the Runner | 34 |

We replayed the **118 skipped runs**. All those servers had ice within the prior two turns, but only 13 already housed the winning agenda under the same card handle. Saving early would usually require anticipating a score while the server was still empty or housed something else.

| When we changed play | Games where a tested line stole that agenda | Games where a tested line won |
|---|---:|---:|
| Forced a run there at the first legal opportunity on the final Runner turn | 8 | 3 |
| Also allowed setup on that turn | 9 | 4 |
| Also allowed preparation one or two turns earlier | 17 | 10 |

The rows are cumulative. A steal and a win can come from different branches. The forced run uses hindsight to pick the server. Setup and preparation use only the Runner's view to choose both site and actions. Each branch changes one turn, then both pilots resume normal play.

Of the eight additional steals after earlier preparation, five happened at the original server, on the original contest turn, behind the same physical ice. Three were central accesses. In one recovered game an unsuccessful run made the Corp rez its last two credits away. It couldn't score on schedule and the Runner eventually won.

Both missed runs and missed preparation still cost games. Even choosing the best tested reply *after seeing the outcome* recovered only ten of these losses. We don't know how often the same choices would cost the Runner a game it was already winning.

To reproduce the loss counts, use the residual and endings directories in the [companion archive](crossed-scores.md#reproduction). The archive preserves the tested pilots on a fixed engine. In the live Corp, the check for an effect preventing a Corp win now reads the effect from the card definition. It returned the same result for all 2,653 designs checked.
