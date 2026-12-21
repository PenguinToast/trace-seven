# When should the Runner jack out and run again?

The offline experiment started by asking whether a second pass could put a
card back in grip. It supplied both the idea of a repeat visit and a model of
the two effects that made it work. The live Runner priced the run up to access.
Jacking out there looked like paying for the ice and getting nothing.

The Hard Skirmish Runner now asks **what can I still steal with the clicks,
cards and credits I'll have after this run?** It asks the same question if the
Corp declines to rez, pays for the rez but declines a paid effect, or saves
some of its money on a trace. The answer can be a different server in each case.

This helped the Runner get to its intended server more often. **We haven't
measured a win-rate gain.** When we [replayed the same turns with shorter
lookahead](sequences/follow-through.md), the longer search gained two
steals at its target and gave up two steals elsewhere. One remaining
strategic weakness in this version was deciding when the access in front
of it was worth finishing. The [follow-up study](access-exits/README.md)
tests that choice directly.

## When the first pass leaves you a card short

We revisited a proposed defense from a local replay. Both sides can win from
here. One unknown ice protects an advanced card that could be a winning agenda
or a lethal ambush. The Runner's first choice is the same across those hidden
positions. It uses Simulchip to replace Euler with Pichação hosted on that ice,
draws its last card and runs.

If Anemone rezzes and deals two net damage, trap access would now kill the
Runner. Passing the ice gives a click. The Runner jacks out, runs again and
recovers Pichação to grip as it passes. Anemone is already rezzed, so the card
stays in grip to absorb the trap's damage. If the Corp declines the rez **or
just declines the damage**, the Runner checks on the first pass.

Ordinary live menus drove every choice. Across twelve variants of the defense
the Runner stole all 24 winning agendas and survived all twelve traps. A
separate synthetic check varied the grip, stack, clicks, advancement, available
program and what the Runner knew about the ice. This includes defenses that
deal damage on *every* pass, where another trip costs the very card the
Runner hoped to recover.

In 186 positions it was possible to check safely regardless of what was
hidden. The live Runner solved all 186. Changing only how far it could look
ahead, to one visit, reduced that to 150. In another 246 positions no policy
could guarantee a safe check. Both versions flatlined or skipped the run
equally often in those positions. We used this grid during development. For an engine-backed
test you can run without the replay, see [runSequence.test.ts](../tests/ai/runSequence.test.ts).

## When rezzing closes HQ and opens the remote

The Runner has two clicks, five credits and Corroder. It has seen a Bellona in
each server. Either would win, but the Runner must arrive with five credits
left to steal. The Corp has six credits and two exposed, unrezzed defenses.
The Runner starts Account Siphon.

| Corp reply | What the live Runner does |
| --- | --- |
| Declines to rez Bastion on HQ | Declines the payout, pays five to steal from HQ and wins with a click left. |
| Pays four to rez Bastion | Pays three to break it. Takes the payout, draining the Corp's last two credits and going from two to six. Runs the remote, where the Corp can no longer afford Quandary, and pays five to win there. |

The old Runner and the new planner capped at one visit miss both wins. Start
the Corp one credit poorer and the payout after rez leaves the Runner one short.
The planner drops the line. It then misses the optional win against a Corp that
would have declined. Of eleven cross-server challenges, this two-click
position was the only one where the pilots differed in wins. All three could
already turn a costly R&D rez into a Diversion of Funds and a remote steal.

## Giving the planner a new effect

Describe **what changes and when** in the card's public
[effect metadata](../engine/cardHints.ts). Damage on rez and damage on pass
have separate timings. A counter on a physical card, a boost lasting until
the end of a run and a once-per-turn ability have different lifetimes.
If an effect has a new timing or payment rule, teach the projection how it
resolves at that point. Test the resulting balance against actual play,
including a declined payment and a later visit. A new combination of modeled
effects needs no entry of its own.

For example, a successful central run can place a virus counter. A fracter
can spend a virus counter from any installed card. The search can put these
together and run an empty central twice to pay for breaks on the remote.
Testing these lines exposed a bug where two breakers could both promise to
spend the same counter. After correcting the shared balance, the Runner
won eight of eight reachable steals in the funding tests, up from two with
the old pilot and three with just one visit of lookahead. None of the pilots
won in the seven cases with insufficient resources.

The [search](../ai/replySearch.ts) can choose a move when it has a continuation
for every modeled reply. The [Runner](../ai/runner/runSequence.ts) supplies
legal first moves, possible observations and access values. Face-down ice
comes from the opposing list with publicly accounted-for copies removed.
A declined rez leaves those possibilities open on the next visit. Draws can
absorb damage. They contribute no specific unseen breaker to a guaranteed line.

The Runner reconsiders at movement, after paying for a run event, and when
actions become available again. It remembers which resources it wanted and
where the line could end. This helps it find the continuation within budget.
It also tries to remove an entire visit before committing to the first move.

## Limits and match results

The search considers up to three visits in the current turn, with more work
reserved for likely steals or imminent scores. The encounter estimate picks
how to pay through a layer. It can miss a better allocation of counters or
an install or effect whose cost it can't model. If a reply is still unanswered
when the budget runs out, the line remains unproved. The strategic pilot can
still take a calculated risk on an unknown access.

**One remote it still misses** came from a Chaos Theory development game.
The root was unrevealed and unadvanced. Even so, the Runner already gave it
a 55% chance of winning the game next turn. Four clicks and nine credits
were enough to contest it. We replayed two credit actions, installed Femme
on Dinosaurus marking the previously seen Chimera, and started the run. The
pilot then spent one to bypass Chimera and one to break only the stop on
Caduceus. It let the Corp gain money and stole Atlas.
That denied the score against every rez choice. The Runner still flatlined
later in the branches where the Corp rezzed.

Before committing to the install, the Runner missed Dinosaurus's strength
boost. Even after seeing the boost, it budgeted to break both subroutines.
Increasing search work tenfold still sent it to R&D. For this loss, a better
encounter estimate would let it see an affordable run it already knows how
to execute.

**Would more thinking time help?** We gave the same search ten times its
usual work budget on 957 identical seat decisions from 36 development games.
It changed five first moves. In one game it reached and trashed a dangerous
asset, leaving just one credit instead of nine. None of the five changes
earned points that turn. The larger budget still relied on the same card and
encounter estimates.

On those same menus the new planner took a median 0.86 ms of decision-thread
CPU, up from 0.35 ms for the old pilot. The 95th percentile rose from 2.6 ms
to 5.3 ms. These are the medians of three trials after the match batches
finished, interleaving pilots on an Apple Silicon Mac running Bun. During a
batch the 95th percentiles were higher for both pilots, at 3.6 and 8.0 ms.
These times exclude building the seat view, other threads and the UI.

[The paired deck study](sequences/README.md) measures how often this matters
outside of the constructed positions. It includes a comparison where the
maximum number of visits is the only difference between pilots.
