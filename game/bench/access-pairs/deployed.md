# Does changing the engine and Corp affect the release Runner?

The [paired study](matches.md) keeps the engine and the Corp fixed to isolate changes to the Runner. To check whether those two components affect the comparison, we ran the same release Runner on each deal twice. One game used the study engine and Hard Corp. The other used the release engine and Hard Corp. The study revision is `970b84768` with the release seat projection. Both games used the same registration, shuffle seed and Hard Skirmish settings.

Before checking the outcomes, we selected 12 deals from each panel in [manifest order](deals.jsonl.gz). For a panel of size `N` we took zero-based rows `floor(j * (N - 1) / 11)` for `j = 0, …, 11`. The 48 original lines, concatenated in panel order, have SHA-256 `59b733cf2c1873541b812f17284fe1ed6bab9405d99b108080775f713c05b80d`.

**All 48 pairs matched** on submitted choices, both event streams and game outcomes. Each column below counts one copy of each pair.

| Panel | Deals | Submitted choices | Corp events | Runner events | Runner wins |
|---|---:|---:|---:|---:|---:|
| Disjoint NetrunnerDB lists | 12 | 4,130 | 4,928 | 4,995 | 8 |
| Additional historical matchups | 12 | 4,000 | 4,899 | 4,964 | 2 |
| Reboot | 12 | 3,300 | 4,897 | 4,983 | 4 |
| Additional Adam shuffles | 12 | 2,554 | 3,776 | 3,854 | 10 |
| **Total** | 48 | 13,984 | 18,500 | 18,796 | 24 |

The comparison includes the seat, turn, phase, key, kind and label of every submitted choice, the ordered JSON events seen by each seat, and the final winner, ending condition, turns, decision count, scores, stack size and tags. We read the transcripts after each decision. The pilots still saw only their own seat and the registered counts. We did not compare latency or every internal engine state. This sample covers gameplay in local skirmishes. It cannot guarantee identical play on the other deals, in restored games or on a production server.

## Repeat the comparison

Prepare `$study/before` and `$study/after` as in the [paired study](matches.md#reproduce), including the shared seat projection. Run this from the repository root on Bun 1.4.4.

```sh
cat > "$study/check.mjs" <<'JS'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { gunzipSync } from 'node:zlib'

const [before, after] = process.argv.slice(2)
const frames = await Promise.all([before, after].map(dir => import(resolve(dir, 'bench/skirmish.ts'))))
const pilots = await Promise.all(frames.map(f => f.loadPilot()))
const manifest = gunzipSync(readFileSync('game/bench/access-pairs/deals.jsonl.gz')).toString()
const panels = Map.groupBy(manifest.trim().split('\n').map(line => JSON.parse(line)), d => d.panel)

function play(d, k) {
  const actions = [], events = { corp: [], runner: [] }
  function observe(match, v, { action }) {
    actions.push([v.side, v.turn, v.phase, action.key, action.kind, action.label])
    for (const side of ['corp', 'runner']) {
      const stream = match.transcript.seats[side], n = stream.eventCount - events[side].length
      assert(n >= 0 && n <= stream.events.length)
      if (n) events[side].push(...JSON.parse(JSON.stringify(stream.events.slice(-n))))
    }
  }
  const players = { corp: pilots[k], runner: pilots[1] }
  const summary = frames[k].skirmish(d.seed, d, players, 'hard', false, { observe })
  return { actions, events, summary }
}

for (const [panel, deals] of panels) {
  let choices = 0, corp = 0, runner = 0, wins = 0
  for (let j = 0; j < 12; j++) {
    const deal = deals[Math.floor(j * (deals.length - 1) / 11)]
    const a = play(deal, 0), b = play(deal, 1)
    assert.deepEqual(a, b, deal.seed)
    choices += a.actions.length
    corp += a.events.corp.length
    runner += a.events.runner.length
    wins += Number(a.summary.winner === 'runner')
  }
  console.log(panel, choices, corp, runner, wins)
}
JS
game/with-bun bun --smol "$study/check.mjs" "$study/before" "$study/after"
```
