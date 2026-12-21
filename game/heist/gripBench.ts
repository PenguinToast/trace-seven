/** First-raid mulligan experiment. See CHECKS-archive.md for the paired deal design. */
import { choose, type Memory } from '../ai.ts'
import { Match } from '../engine.ts'
import type { View } from '../types.ts'
import { heistLevel, planHeist, type Heist } from './model.ts'
import { pinSpare, runnerFor, sideboardFor } from './kits.ts'
import { fit, plan } from './raidBench.ts'
import { routeChoices } from './routes.ts'
import { heistDeal } from './setup.ts'

const paired = process.argv[2] === '--paired'
const [prefix, amount, offset = '0'] = process.argv.slice(paired ? 3 : 2)
const count = Number(amount), start = Number(offset)
if (!prefix || !Number.isSafeInteger(count) || count <= 0 || !Number.isSafeInteger(start) || start < 0)
  throw Error('Usage: node heist/gripBench.ts [--paired] prefix count [offset]')

if (paired) console.log('i,route,runner,corp,job,signature,pin,loose,redraw,replacement,keepWin,redrawWin,keepPrize,redrawPrize,keepTurns,redrawTurns')
else console.log('i,route,runner,corp,job,pin,mode,took,access,after,draws,credits,winner,bonus,turns,flat')

// Run both legal branches. The pilot recommendation is recorded before either
// outcome is known. Match play uses only the acting seat's projection.
function fork(i: number, route: string, heist: Heist, seed: string) {
  const { corp, runner, setup } = heistDeal(heist, seed)
  function play(kind: 'keep' | 'mulligan') {
    const g = new Match(seed + '/' + heist.job, corp, runner, { heist, setup })
    const v = g.project('runner')
    if (v.phase !== 'mulligan' || g.actingSeat !== 'runner') throw Error('Expected an opening raid')
    const m: Record<'runner' | 'corp', Memory> = { runner: {}, corp: {} }
    const recommendation = choose(v, 2, m.runner)
    const redraw = Number(v.actions.find(a => a.key === recommendation)!.kind === 'mulligan')
    const cards = v.runner.hand.map(c => c.id)
    g.apply('runner', v.actions.find(a => a.kind === kind)!.key)
    const loose = g.project('runner').runner.hand.slice(2).map(c => c.id).join('|')
    for (let n = 0; !g.winner; n++) {
      if (n > 2500) throw Error('Stalled on ' + seed)
      const side = g.actingSeat
      g.apply(side, choose(g.project(side), side === 'runner' ? 2 : heistLevel(heist), m[side]))
    }
    const win = Number(g.winner === 'runner')
    return { cards, redraw, loose, win, prize: Number(win && !!g.project('runner').heist?.bonus), turns: g.turn }
  }
  const keep = play('keep'), again = play('mulligan')
  if (keep.cards.join() !== again.cards.join() || keep.redraw !== again.redraw)
    throw Error('Unmatched starting hands on ' + seed)
  console.log([i, route, heist.runner, heist.corp, heist.job, ...keep.cards.slice(0, 2), keep.loose, keep.redraw,
    again.loose, keep.win, again.win, keep.prize, again.prize, keep.turns, again.turns].join(','))
}

for (let i = start; i < start + count; i++) {
  const { h, seed } = plan(prefix, i, 1)
  const training = { ...planHeist('docklands_pass', 1, 1), runner: h.runner, corp: h.corp }
  if (paired) {
    const intro = fit(training)
    fork(i, 'intro', intro, seed)
    // Same six sideboard cards in both arms. Only which copy is guaranteed changes.
    const fracter = pinSpare(intro, runnerFor(intro).breakers[0])
    const stock = [...fracter]
    const pin = stock.indexOf(sideboardFor(intro)[0])
    if (pin < 1) throw Error('Missing support pin for the matched deck')
    stock[0] = fracter[pin]
    stock[pin] = fracter[0]
    fork(i, 'support', { ...intro, sideboard: stock }, seed)
    fork(i, 'fracter', { ...intro, sideboard: fracter }, seed)
    const first = h.sites![0].job
    fork(i, 'later', fit({ ...h, job: first, first }), seed)
    if (routeChoices(h).some(site => site.job === 'relay'))
      fork(i, 'relay', fit({ ...h, job: 'relay', first: 'relay' }), seed)
    continue
  }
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
          Number(win), Number(win && !!g.project('runner').heist?.bonus), g.turn, Number(g.winCondition === 'flatline')].join(','))
      }
    }
  }
}
