import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { centralDanger, centralExposure, splitDanger } from '../../ai/corp/centralAccess.ts'
import { splitAccess } from '../../ai/corp/splitRuns.ts'
import { installIce } from '../../ai/corp/icePlacement.ts'
import { add, fixture, put, rez } from '../rulings/rigCases.ts'

function board(need = 4) {
  const g = fixture()
  g.active = 'corp'
  g.runner.extraPoints = g.goal - need
  g.check()
  g.corp.deck.length = 0
  for (const zone of ['hand', 'deck'] as const) {
    add(g, 'offworld_office', zone)
    for (let i = 0; i < 3; i++) add(g, 'hedge_fund', zone)
  }
  function view() {
    const v = g.project('corp')
    v.decklist = { hedge_fund: 6, offworld_office: 2 }
    for (const site of v.servers) for (const f of [...site.ice, ...site.root])
      v.decklist[f.id!] = (v.decklist[f.id!] ?? 0) + 1
    return context(v, 'hard', {}, {})
  }
  return { g, view }
}

test('A single R&D access and three HQ runs can win together without knowing either order', () => {
  const { g, view } = board()
  const x = view()
  assert.equal(centralExposure(x, 'hq').win, 0)
  assert.equal(centralExposure(x, 'rd').win, 0)
  assert.equal(centralDanger(x), (1 - 0.75 ** 3) * 0.25)
  g.corp.deck.reverse()
  assert.equal(centralDanger(view()), centralDanger(x))
  assert.equal(centralDanger({ ...x, rd: ['hedge_fund'] }), 0)
  const one = board(2).view()
  assert.equal(splitDanger(one), 1 - 0.75 ** 4)
})

test('Moving an agenda to a fresh remote can expose a winning steal followed by repeated HQ runs', () => {
  const { view } = board()
  const x = view()
  const room = { id: 'new', label: 'New remote', root: [{ uid: 'new', id: 'offworld_office' }], ice: [] }
  const v = { ...x.v, servers: [...x.v.servers, room], corp: { ...x.v.corp, deck: 3 } }
  assert.equal(centralDanger({ ...x, v, roots: room.root }), 1 - 0.75 ** 3)
})

test('One shared stock of power widens both breaches without duplicating counters', () => {
  const { g, view } = board()
  const tool = put(g, 'the_twinning')
  tool.counters.power = 2
  // Best allocation is two counters on R&D, then three ordinary HQ runs.
  assert.equal(splitDanger(view()), (1 - 0.75 ** 3) * 0.75)
  tool.counters.power = 4
  assert.equal(splitDanger(view()), (1 - 0.25 * 0.75 ** 2) * 0.75)
})

test('The Runner has to fund a separate fee on each steal, with one supply of hosted credits', () => {
  const { g, view } = board()
  rez(g, 'magistrate_revontulet', 'new')
  put(g, 'cezve')
  g.runner.credits = 1
  assert.equal(splitDanger(view()), 0)
  g.runner.credits = 2
  assert.equal(splitDanger(view()), 0.25 ** 2)
})

test('The Corp only spends its rez money once and the Runner must pay every break', () => {
  const { g, view } = board()
  put(g, 'maskirovka', 'hq')
  put(g, 'maskirovka', 'rd')
  put(g, 'curupira')
  g.runner.credits = 2
  g.corp.credits = 4
  assert.equal(splitDanger(view()), 0.25 ** 2)
  g.corp.credits = 8
  assert.equal(splitDanger(view()), 0)
})

test('Baker can take either central through Archives with a refreshed stealth credit, only once', () => {
  const { g, view } = board()
  rez(g, 'maskirovka', 'rd')
  rez(g, 'maskirovka', 'hq')
  put(g, 'baker')
  assert.equal(centralExposure(view(), 'hq').hit, 0)
  put(g, 'mantle').counters.credit = 0
  put(g, 'the_twinning')
  const x = view()
  // The redirect charges one power. These are mutually exclusive uses.
  assert.equal(centralExposure(x, 'hq').hit, 0.5)
  assert.equal(centralExposure(x, 'rd').hit, 0.5)
  assert.equal(centralDanger(x), 0)
  add(g, 'maskirovka')
  const y = view()
  y.v.decklist!.maskirovka++
  y.v.phase = 'action'
  const ice = y.v.corp.hand.find(f => f.id === 'maskirovka')!
  const value = (site: string) => installIce(y, y.server(site)!, ice, false).score
  assert.ok(value('archives') > value('hq'))
  assert.ok(value('archives') > value('rd'))
  rez(g, 'maskirovka', 'archives')
  assert.equal(centralExposure(view(), 'hq').hit, 0)
  assert.equal(centralExposure(view(), 'rd').hit, 0)
})

test('A redirect can pair with ordinary runs but cannot borrow Conduit or repeat through Archives', () => {
  for (const guarded of ['hq', 'rd']) {
    const { g, view } = board()
    rez(g, 'maskirovka', guarded)
    put(g, 'baker')
    put(g, 'the_twinning')
    if (guarded === 'rd') put(g, 'conduit').counters.virus = 3
    assert.equal(splitDanger(view()), 0)
    put(g, 'mantle').counters.credit = 0
    // Redirect through Archives once and spend the resulting power.
    // Only an open HQ benefits from repeating the ordinary run.
    const ordinary = guarded === 'rd' ? 1 - 0.75 ** 3 : 0.25
    assert.equal(splitDanger(view()), 0.5 * ordinary)
  }
})

test('Even agenda-free HQ competes with Conduit for clicks. Only the deepest R&D run adds new positions', () => {
  const { g, view } = board()
  g.move(g.corp.hand.find(f => f.id === 'offworld_office')!, 'discard')
  g.move(g.corp.deck.find(f => f.id === 'hedge_fund')!, 'hand')
  put(g, 'conduit')
  assert.deepEqual(splitAccess(view()), [
    { rd: 3, hq: 1 },
    { rd: 2, hq: 4 * (1 - 0.75 ** 2) },
    { rd: 1, hq: 4 * (1 - 0.75 ** 3) },
  ])
})

test('The Twinning can split its counters without counting them again on repeat HQ breaches', () => {
  const { g, view } = board()
  put(g, 'the_twinning').counters.power = 2
  assert.deepEqual(splitAccess(view()), [
    { rd: 3, hq: 4 - 3 * 0.75 ** 2 },
    { rd: 2, hq: 4 - 2 * 0.75 ** 2 },
    { rd: 1, hq: 4 - 0.75 ** 2 },
  ])
})

test('A joint sample must fund both runs and respects a cheaper Archives route', () => {
  const { g, view } = board(2)
  put(g, 'maskirovka', 'hq')
  put(g, 'maskirovka', 'rd')
  put(g, 'curupira')
  g.runner.credits = 2
  g.corp.credits = 4
  assert.deepEqual(splitAccess(view()), [{ hq: 1, rd: 1 }])
  g.corp.credits = 8
  assert.deepEqual(splitAccess(view()), [])
  put(g, 'eru_ayase_pessoa')
  assert.deepEqual(splitAccess(view()), [{ hq: 1, rd: 2 }])
})
