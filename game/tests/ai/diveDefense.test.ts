import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { centralDanger, centralExposure } from '../../ai/corp/centralAccess.ts'
import { installIce } from '../../ai/corp/icePlacement.ts'
import { deepDive } from '../../ai/corp/splitRuns.ts'
import { add, fixture, put, rez } from '../rulings/rigCases.ts'

function board() {
  const g = fixture()
  g.active = 'corp'
  g.runner.extraPoints = g.goal - 4
  g.check()
  add(g, 'deep_dive')
  add(g, 'offworld_office', 'deck')
  add(g, 'offworld_office', 'deck')
  function view(known = true) {
    const v = g.project('corp')
    v.phase = 'action'
    v.decklist = { hedge_fund: 8, offworld_office: 2 }
    for (const f of [...v.corp.hand, ...v.servers.flatMap(s => s.ice)])
      v.decklist[f.id!] = (v.decklist[f.id!] ?? 0) + 1
    const x = context(v, 'hard', {}, { deep_dive: 1, sure_gamble: 8 })
    if (known) x.opponent!.held = ['deep_dive']
    return x
  }
  return { g, view }
}

test('Deep Dive chooses only one of eight unless a fifth click survives the three central runs', () => {
  const { g, view } = board()
  assert.equal(centralExposure(view(), 'rd').win, 0)
  put(g, 'hannah_wheels_pilintra')
  // Both two-pointers in the eight-card window, with no second count
  // for the original breach. Hidden locations do not change the estimate.
  const both = 28 / 45
  assert.equal(centralExposure(view(), 'rd').win, both)
  g.corp.deck.reverse()
  assert.equal(centralDanger(view()), both)
  assert.ok(Math.abs(centralDanger(view(false)) - both / 9) < 1e-10)
  assert.equal(centralDanger({ ...view(), rd: ['offworld_office'] }), 7 / 9)
  g.runner.credits = 1
  assert.equal(centralDanger(view()), 0)
  assert.ok(deepDive(view())!.hit > 0) // Take a credit instead of the second pick.
})

test('Empty Archives can be the cheapest place to stop a combined HQ steal and Deep Dive', () => {
  const { g, view } = board()
  rez(g, 'n_pot', 'hq')
  rez(g, 'n_pot', 'rd')
  const ice = add(g, 'palisade')
  add(g, 'offworld_office')
  g.corp.credits = 3
  g.corp.clicks = 1
  const x = view()
  assert.equal(centralExposure(x, 'rd').win, 0)
  assert.ok(centralDanger(x) > 0.4)
  const priority = (site: string) => installIce(x, x.server(site)!, x.face(ice.uid)!, false).score
  assert.ok(priority('archives') > Math.max(priority('hq'), priority('rd')))
  rez(g, 'palisade', 'archives')
  assert.equal(deepDive(view()), undefined)
})
