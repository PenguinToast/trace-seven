import assert from 'node:assert/strict'
import test from 'node:test'
import { breakPool, spend } from '../../ai/breakDiscounts.ts'
import { context } from '../../ai/context.ts'
import { serverDefense } from '../../ai/corp/defense.ts'
import { openIce, planBreak, removeIce } from '../../ai/encounters.ts'
import { add, fixture, next, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'
import { rank } from '../../ai/policy.ts'

test('The runner spends its last credit to survive Chrysalis on access', () => {
  const g = fixture()
  put(g, 'mimic')
  add(g, 'chrysalis', 'deck')
  g.runner.credits = 1
  play(g.makeRun('rd'), hardPilot(g, 'runner'))
  assert.equal(g.winner, undefined)
  assert.equal(g.runner.credits, 0)
  assert.ok(g.project('runner').events?.some(e => e.kind === 'run' && e.break?.ice.id === 'chrysalis'))
})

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

test('A decoder installed for a threatened remote stays on that server despite unrezzed ice', () => {
  const g = fixture('weyland_consortium_building_a_better_world')
  const prize = put(g, 'project_atlas', 'new')
  prize.counters.advancement = 1
  put(g, 'enigma', prize.server!)
  put(g, 'quandary', prize.server!)
  g.corp.extraPoints = g.goal - 2
  g.corp.credits = 7
  g.runner.credits = 7
  g.runner.clicks = 2
  const decoder = add(g, 'cyber_cypher')
  g.check()
  const runner = hardPilot(g, 'runner', { enigma: 3, quandary: 3, project_atlas: 3 })
  const act = () => {
    const options = g['clickActions']('runner')
    const chosen = runner({ side: 'runner', phase: 'action', options })
    play(options[chosen].exec!(), d => {
      if (d.side === 'runner') return runner(d)
      const rez = d.options.findIndex(t => t.kind === 'rez')
      return rez < 0 ? next(d) : rez
    })
  }
  act()
  assert.equal(decoder.zone, 'installed')
  act()
  assert.ok(g.runner.scored.includes(prize))
})

test('A declaration follows the resolving copy and the legal targets even after the menu changes', () => {
  const g = fixture()
  const prize = put(g, 'project_atlas', 'new')
  rez(g, 'enigma', 'rd')
  const first = add(g, 'cyber_cypher'), other = add(g, 'cyber_cypher')
  const v = decisionView(g, { side: 'runner', phase: 'choice', focus: first, options: [] })
  const memory = { intent: { source: first.uid, server: prize.server! } }
  v.actions = [prize.server!, 'rd'].map(mode => ({ kind: 'choice', mode, key: mode, label: '' }))
  const choose = () => rank(context(v, 'hard', memory, {}))!.action.mode
  assert.equal(choose(), prize.server)
  v.actions.reverse()
  assert.equal(choose(), prize.server)
  v.focus = v.runner.hand.find(t => t.uid === other.uid)!
  assert.equal(choose(), 'rd')
  v.focus = v.runner.hand.find(t => t.uid === first.uid)!
  v.actions.pop()
  assert.equal(choose(), 'rd')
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
