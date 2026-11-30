# Heist timing and Corp pressure · edition 10

The question was whether a Runner who invests in a rig can still win when an early attack would be faster. A global clock removes the option to buy time by stealing the Corp’s next score. Here, ordinary jobs end when the Corp reaches four points. The Runner can interrupt that plan. Relay advertises a two-turn sprint. Committing to a bonus normally buys only the remainder of this turn and the next. Headquarters uses the normal race to seven.

## Manual decisions

I chose runs, card plays, gear and exit decisions from the Runner's projected view. The harness took the only legal move when there was just one, and the Corp used its ordinary pilot. Two trials started with selected signature kits on later maps to exercise setup decks, skipping the collection unlocks. Two comparisons continued the previously recorded Zahya finales. These are examples of decisions and outcomes. Four scenarios cannot establish a new-player win rate.

| Deal | What changed on the board | Final result |
|---|---|---|
| `canopy` · Padma / Jeitinho vs Jinteki | Installed Verbal Plasticity, Daily Casts and an optimizer, then Unity. First Lab breach on turn 3. On turn 5, installed Pressure Spike and scouted HQ for the plan, stealing two points, then completed R&D on the last click. Pushed for Voltage with 1 credit. The Corp added Saisentan over Ballista before my next turn. I failed the push, kept both reports and took cash in Warehouse. | **Lost 6–8, turn 12.** Scored Jeitinho on turn 1 and shifted toward agenda points when the early central accesses paid off. R&D acquired three layers. While I tried HQ for the last point, the Corp scored Send a Message behind four ice. The old finale would have ended 6–5 on turn 9. |
| `cinder` · Esâ / Chisel vs HB | Daily Casts and Marrow, then a Clean Getaway through Bumi using clicks. Took cash in Warehouse on turn 4. Chisel reduced Scatter Field into cheap Buzzsaw range at the Lab. Took cash again on turn 3. | **Won 7–2, turn 6.** Devil Charm plus Chisel removed Drafter, opening R&D for Conduit. Switched to HQ when the Corp rebuilt. A turn-5 Warehouse exit on the first prototype became turn 4 when the revised Corp built a scoring remote. |
| `cobalt.2` · Zahya vs Jinteki rush | Same decisions through the end of turn 9 at 6–4. The Corp tied on turn 10. Let two damage through Boto to afford an HQ access. Preparing another run with Boomerang took too long. | **Lost 6–8, turn 12.** Corp scored the winning agenda. |
| `paper.1` · Zahya vs Jinteki Clinic | On the first prototype, the original turn-9 board (6–2) led to a 7–4 win from Server 11 on turn 15. After the scoring change the Corp's choices diverged. Replayed the common prefix and made new decisions starting on turn 9. Checked two remotes with Overclock and returned to unguarded HQ. | **Won 7–2, turn 13.** Docklands Pass found Let Them Dream. Clinic had over 100 credits late, so its conversion of cash to scoring pressure still deserves attention. |

The `paper.1` prototype discarded a mistaken command to boost a decoder against a known sentry, before revealing new information. The final branch diverged earlier. In `canopy` the last-click push was legal but risky. Waiting for income before the last Lab breach or taking cash would have been reasonable alternatives. An older turn cutoff would have prevented the scouting decision entirely.

## Can the Corp win when ignored?

This diagnostic isolates the opponent. The Runner takes credits, passes and resolves mandatory choices. It never runs. That is a stall check, with **no inference about human difficulty**. Jobs start directly with the attempt-one kit. The same seed is used across the four Corp factions and all three job types, so these boards are paired.

| Version | Deals | Corp scores | Flatline | Corp deck-out | Median finish |
|---|---:|---:|---:|---:|---:|
| Agenda race, original pilot | 144 | 107 | 3 | 34 | 7 |
| Also allow a fresh scoring server when an income asset occupies the guarded remote | 144 | 137 | 3 | 4 | 7 |
| Also reserve a protected lane for agendas in horizontal decks | 144 | 141 | 3 | 0 | 7 |
| Same rules, fresh seeds | 480 | 470 | 10 | 0 | 6 |

All four remaining stalls in the second trial were Clinic. Reserving a remote fixed those cases. The 480 fresh boards finished between the early rushes and turn 17. By turn 4, 7 of 160 Warehouses, 6 of 160 Labs and 37 of 160 Evidence rooms had ended. Evidence starts with an installed agenda. It remains the faster choice even without a printed timer. Ordinary wins by scoring or deck-out still count.

In an additional 48 isolated Headquarters games (two missed jobs, Makler and Sang Kancil), the same passive check ended with 41 Corp scores, 7 flatlines and zero deck-outs. Median finish was turn 10. No rule hands the Corp extra points for time spent.

### Reproduce the stall check

Run from the game directory with Node's TypeScript support. To repeat the first sample, use `pace-` and 12 seeds. For the finale check use `pace-`, 12 seeds and `['hq']` for jobs. Older variants used the same deals and different Corp placement decisions.

```js
import { Match } from './engine.ts'
import { choose } from './ai.ts'
import { planHeist, nextHeist, heistLevel } from './heist/model.ts'
import { heistDeal } from './heist/setup.ts'

const results = []
for (const corp of ['hb', 'nbn', 'weyland', 'jinteki']) {
  for (const job of ['warehouse', 'lab', 'evidence']) {
    for (let i = 0; i < 40; i++) {
      const seed = 'fresh-pressure-' + i
      const first = planHeist('docklands_pass', 1, 1)
      const h = job === 'hq'
        ? { ...nextHeist(nextHeist(first)), corp, gear: ['makler', 'sang_kancil'] }
        : { ...planHeist('docklands_pass', 1, 1, job), corp, job }
      const d = heistDeal(h, seed)
      const g = new Match(seed + '/' + job, d.corp, d.runner, { heist: h, setup: d.setup })
      const mem = {}
      for (let n = 0; n < 1300 && !g.winner; n++) {
        const side = g.actingSeat
        const v = g.project(side)
        const key = side === 'corp'
          ? choose(v, heistLevel(h), mem)
          : (v.actions.find(a => ['credit', 'continue', 'end-turn'].includes(a.kind)) ?? v.actions[0]).key
        g.apply(side, key)
      }
      if (!g.winner) throw Error('Stalled on ' + seed)
      results.push({ seed, corp, job, reason: g.reason, turn: g.turn })
    }
  }
}
const turns = results.map(r => r.turn).sort((a, b) => a - b)
const grouped = Object.groupBy(results, r => r.reason)
console.log(Object.fromEntries(Object.entries(grouped).map(([k, rows]) => [k, rows.length])))
console.log('median', turns[Math.ceil(turns.length / 2) - 1])
```
