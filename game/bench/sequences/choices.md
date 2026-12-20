# Which server should get the last five credits?

We replayed the first decision where the Runners differed in three matches
from the [NetrunnerDB panel](README.md). We chose these examples **after**
seeing the results. Each pair has identical play up to that decision. After
that, players have different options, and a random HQ access can hit a
different card. The eventual winner tells us little about the value of one
decision in isolation.

## Leave HQ for three visible points

On turn six Tao had five credits and one click left during an HQ run.
There were four unknown cards in hand and another unknown ice ahead.
Docklands Pass could give Tao a second HQ access. Across the table, The
Basalt Spire was face up with two advancements. Its two guards were known.

The new Runner jacked out. It spent its last click to run the remote and
paid three to pass Tree Line and two to pass Akhet. It took damage and a
tag, stole all three points and won on turn ten. The old Runner paid four
to finish the HQ run. It also stole an agenda, Divested Trust, worth one
point. It eventually flatlined.

## Leave HQ for a card that might score

On turn thirteen Gabriel and the Corp each needed one point. Gabriel had
five credits and three clicks left on an HQ run. Enigma guarded both HQ and
the remote. The remote had a single facedown, unadvanced card.

What Gabriel knew then matters here. His estimates were close. He put the
chance of finding an agenda at 34% on HQ and 40% on the remote. He also
estimated a 38% chance the remote card could win for the Corp next turn.

The new Runner jacked out, drew twice, spent two credits breaking just the
stop on Enigma and checked the remote. It left the card. The Corp won on
its next turn. The old Runner paid four to break both HQ subroutines, took
one random HQ access, hit Explode-a-palooza and won immediately.

This counts as one full lost game in the paired result. We'd need more than
that lucky access to conclude Gabriel should have stayed on HQ.

## Fund a remote run, then abandon it

On turn nine Kate planned to run Archives twice to earn eight credits from
Temüjin Contract, then contest a facedown card. She ran Archives once. With
the first four credits in hand, she spent the rest of the turn banking
singles.

The search could still see the continuation. We inspected it again with
ten times the work budget. No defense had surprised the Runner. The initial
plan scored 6.41, just above the threshold of six for taking over from the
ordinary pilot. After the first payout, keeping those credits was an option.
Repriced from that balance, the two remaining runs scored 5.40. The ordinary
pilot took over and made no further runs. Neither Runner gained points that
turn. The two games ended twelve turns later with different winners.

This illustrates a remaining limitation of replanning. The first move can
get credit for a later run that falls below the threshold when priced on
its own.

## Replay a turn

Use the stock and candidate game directories from the [reproduction
instructions](README.md). Set `STOCK` and `CANDIDATE` to those directories
and run from the current game directory. Choose a seed suffix and turn.

| Runner | Seed suffix | Turn |
| --- | --- | --- |
| Tao | 5ecf5c85a1b89972e9b2 | 6 |
| Gabriel | d3c7f384af3af29b9084 | 13 |
| Kate | 1100bfbcd946beeade47 | 9 |

```sh
export STOCK CANDIDATE
SEED=5ecf5c85a1b89972e9b2 TURN=6 ./with-bun bun -e '
  import { gunzipSync } from "node:zlib"
  const { STOCK, CANDIDATE, SEED, TURN } = process.env
  const { skirmish, loadPilot } = await import(STOCK + "/bench/skirmish.ts")
  const file = await Bun.file("bench/sequences/deals.jsonl.gz").bytes()
  const deal = gunzipSync(file).toString().trim().split("\n")
    .map(JSON.parse).find(row => row.seed === "multirun-v1-" + SEED)
  const corp = await loadPilot()
  for (const runner of [corp, await loadPilot(CANDIDATE + "/ai.ts")]) {
    const stats = skirmish(deal.seed, deal, { corp, runner }, "hard", false, {
      observe(match, view, pick) {
        if (view.turn === +TURN && view.side === "runner")
          console.log(pick.action.label, pick.sequence?.join(" → ") || "")
      }
    })
    console.log(stats)
  }'
```
