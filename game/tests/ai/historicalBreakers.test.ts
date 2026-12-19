import assert from 'node:assert/strict'
import test from 'node:test'
import { breakPool, spend } from '../../ai/breakDiscounts.ts'
import { context } from '../../ai/context.ts'
import { serverDefense } from '../../ai/corp/defense.ts'
import { openIce, planBreak, removeIce } from '../../ai/encounters.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { hardPilot } from './pilot.ts'

test('Both seats price an encounter install and combined pump/break from the heap', () => {
  for (const [breaker, ice, cost] of [
    ['paperclip', 'curtain_wall', 13],
    ['mkultra', 'archer', 14],
    ['black_orchestra', 'enigma', 6],
  ] as const) {
    const g = fixture()
    rez(g, ice)
    const agenda = add(g, 'offworld_office')
    const program = add(g, breaker, 'discard')
    program.faceup = true
    const c = context(g.project('corp'), 'hard', {}, {})
    assert.equal(serverDefense(c, c.server('hq')!, 0).stop, false)
    const r = context(g.project('runner'), 'hard', {}, {})
    const hq = r.server('hq')!
    assert.equal(openIce(r, hq.ice[0], hq, 3, cost)?.cost, cost)
    g.runner.credits = cost
    play(g.makeRun('hq'), hardPilot(g, 'runner', {}))
    assert.equal(program.zone, 'installed')
    assert.ok(g.runner.scored.includes(agenda))
    assert.equal(g.runner.credits, 0)
  }
})

test('Breaker declarations answer a visible stop and both seats respect their limits', () => {
  for (const id of ['atman', 'chameleon', 'cyber_cypher']) {
    const g = fixture()
    rez(g, 'enigma', 'rd')
    put(g, id, undefined, hardPilot(g, 'runner', {}))
    // A lower-strength wall still defeats Atman. A second copy of
    // Enigma only defeats the program locked to a particular server.
    rez(g, id === 'cyber_cypher' ? 'enigma' : 'ice_wall')
    for (const side of ['corp', 'runner'] as const) {
      const x = context(g.project(side), 'hard', {}, {})
      const hq = x.server('hq')!, rd = x.server('rd')!
      assert.equal(planBreak(x, rd.ice[0], rd).cost, 2)
      assert.equal(planBreak(x, hq.ice[0], hq).cost, Infinity)
    }
  }
})

test('Two layers cannot spend the same grip or last breaker counter twice', () => {
  for (const id of ['faust', 'cerberus_lady_h1']) {
    const g = fixture()
    rez(g, 'wall_of_static')
    rez(g, 'wall_of_static')
    const b = put(g, id)
    if (id === 'faust') {
      add(g, 'sure_gamble')
      add(g, 'sure_gamble')
    } else b.counters.power = 1
    const x = context(g.project('runner'), 'hard', {}, {})
    const s = x.server('hq')!, pool = breakPool(x)
    const outer = planBreak(x, s.ice[1], s, '', pool)
    assert.equal(outer.cost, 0)
    spend(pool, outer.used, outer.grip)
    assert.equal(planBreak(x, s.ice[0], s, '', pool).cost, Infinity)
    const c = context(g.project('corp'), 'hard', {}, {})
    assert.ok(serverDefense(c, c.server('hq')!, 0).stop)
  }
})

test('A Parasite at zero strength cannot remove Architect or trap the next priority window', () => {
  const g = fixture()
  const ice = rez(g, 'architect')
  const parasite = put(g, 'parasite')
  parasite.counters.virus = 4
  const x = context(g.project('runner'), 'hard', {}, {})
  const hq = x.server('hq')!
  assert.equal(removeIce(x, hq.ice[0], hq, 0), undefined)
  put(g, 'mimic')
  const agenda = add(g, 'offworld_office')
  play(g.makeRun('hq'), hardPilot(g, 'runner', {}))
  assert.ok(g.runner.scored.includes(agenda))
  assert.ok(ice.rezzed && parasite.host === ice)
})
