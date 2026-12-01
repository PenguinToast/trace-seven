/** First-raid mulligan experiment. See CHECKS.md for the paired deal design. */
import { choose, type Memory } from '../ai.ts'
import { Match } from '../engine.ts'
import type { View } from '../types.ts'
import { heistLevel, planHeist } from './model.ts'
import { pinSpare, runnerFor, sideboardFor } from './kits.ts'
import { fit, plan } from './raidBench.ts'
import { heistDeal } from './setup.ts'

const [prefix, amount, offset = '0'] = process.argv.slice(2)
const count = Number(amount), start = Number(offset)
if (!prefix || !Number.isSafeInteger(count) || count <= 0 || !Number.isSafeInteger(start) || start < 0)
  throw Error('Usage: node heist/gripBench.ts prefix count [offset]')

console.log('i,route,runner,corp,job,pin,mode,took,access,after,draws,credits,winner,bonus,turns,flat')
for (let i = start; i < start + count; i++) {
  const { h, seed } = plan(prefix, i, 1)
  const training = { ...planHeist('docklands_pass', 1, 1), runner: h.runner, corp: h.corp }
  for (const [route, map] of [['intro', training], ['later', h]] as const) {
    const job = map.sites![0].job
    const base = fit({ ...map, first: job, job })
    const [wall, gate] = runnerFor(base).breakers
    const target = job === 'lab' ? gate : wall
    // Access is a proxy for drawing the selected breaker or a tutor. Some
    // servers can be breached without either, especially on a blind Relay.
    const access = (v: View) => Number(v.runner.hand.some(c => c.id === target || c.id === 'mutual_favor'))
    for (const [pin, sideboard] of [['stock', sideboardFor(base)], ['route', pinSpare(base, target)]] as const) {
      const heist = { ...base, sideboard }
      const { corp, runner, setup } = heistDeal(heist, seed)
      for (const mode of ['pilot', 'keep', 'redraw'] as const) {
        const g = new Match(seed + '/' + job, corp, runner, { heist, setup })
        const m: Record<'runner' | 'corp', Memory> = { corp: {}, runner: {} }
        const before = access(g.project('runner'))
        let after = before, took = 0, draws = 0, credits = 0
        for (let step = 0; !g.winner; step++) {
          if (step > 2500) throw Error('Stalled on ' + seed)
          const side = g.actingSeat, v = g.project(side)
          let key = choose(v, side === 'runner' ? 2 : heistLevel(heist), m[side])
          const opening = side === 'runner' && v.phase === 'mulligan'
          if (opening && mode !== 'pilot') {
            const kind = mode === 'keep' ? 'keep' : 'mulligan'
            key = v.actions.find(a => a.kind === kind)!.key
          }
          const a = v.actions.find(a => a.key === key)!
          if (side === 'runner' && a.kind === 'draw') draws++
          if (side === 'runner' && a.kind === 'credit') credits++
          g.apply(side, key)
          if (opening) {
            took = Number(a.kind === 'mulligan')
            after = access(g.project('runner'))
          }
        }
        const win = g.winner === 'runner'
        console.log([i, route, heist.runner, heist.corp, job, pin, mode, took, before, after, draws, credits,
          Number(win), Number(win && !!g.project('runner').heist?.bonus), g.turn, Number(g.reason === 'Flatline')].join(','))
      }
    }
  }
}
