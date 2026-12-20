import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { rank } from '../../ai/policy.ts'
import { add, fixture, next, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'
import type { Memory } from '../../ai.ts'

test('With the right rig, reserve cash for the entire scoring server before the agenda arrives', () => {
  const g = fixture('weyland_consortium_building_a_better_world')
  const wall = rez(g, 'wall_of_static', 'new')
  rez(g, 'wall_of_static', wall.server!)
  put(g, 'corroder')
  rez(g, 'enigma', 'rd')
  for (let i = 0; i < 4; i++) add(g, 'surfer')
  g.runner.clicks = 1
  g.runner.credits = 7
  g.check()
  const choose = (fee: boolean) => {
    const v = decisionView(g, { side: 'runner', phase: 'action', options: g['clickActions']('runner') })
    return rank(context(v, 'hard', {}, {
      wall_of_static: 2, enigma: 1, [fee ? 'napd_contract' : 'project_atlas']: 3,
    }))!
  }
  const reserve = choose(true)
  assert.equal(reserve.action.kind, 'credit')
  assert.equal(reserve.coverage?.bank, 8)
  assert.equal(reserve.coverage?.turn, 1)
  assert.equal(choose(false).coverage, undefined)
  put(g, 'daily_casts').counters.credit = 2
  assert.equal(choose(true).coverage, undefined)
})

test('Dig for complementary breakers to open a fort. One alone does not enable the breach', () => {
  const g = fixture('weyland_consortium_building_a_better_world')
  const wall = rez(g, 'wall_of_static', 'new')
  rez(g, 'enigma', wall.server!)
  for (let i = 0; i < 4; i++) add(g, 'surfer')
  g.runner.deck.length = 0
  for (const id of ['corroder', 'gordian_blade', 'surfer', 'surfer']) add(g, id, 'deck')
  g.runner.clicks = 1
  g.runner.credits = 9
  g.check()
  function choose() {
    const v = decisionView(g, { side: 'runner', phase: 'action', options: g['clickActions']('runner') })
    v.decklist = { surfer: 6, corroder: 1, gordian_blade: 1 }
    return rank(context(v, 'hard', {}, { wall_of_static: 1, enigma: 1, project_atlas: 3 }))!
  }
  const dig = choose()
  assert.equal(dig.action.kind, 'draw')
  assert.equal(dig.coverage?.turn, 2)
  assert.equal(dig.coverage?.tools.length, 2)
  assert.equal(dig.coverage?.reach, 1)
  g.runner.deck.reverse()
  assert.deepEqual(choose(), dig)
})

test('An impending loss makes a costly central breach worthwhile if a separate winning agenda is possible', () => {
  const g = fixture('weyland_consortium_building_a_better_world')
  const a = put(g, 'project_atlas', 'new')
  a.counters.advancement = 1
  rez(g, 'enigma', a.server!)
  rez(g, 'enigma', 'hq')
  rez(g, 'wall_of_static', 'rd')
  rez(g, 'wall_of_static', 'rd')
  put(g, 'corroder')
  g.corp.deck.length = 0
  g.corp.hand.length = 0
  for (let i = 0; i < 8; i++) add(g, 'hedge_fund', 'deck')
  for (let i = 0; i < 4; i++) add(g, 'surfer')
  g.corp.extraPoints = g.runner.extraPoints = g.goal - 2
  g.corp.credits = 4
  g.runner.credits = 4
  add(g, 'sure_gamble')
  g.runner.clicks = 1
  g.check()
  function choose(copies: number) {
    const v = decisionView(g, { side: 'runner', phase: 'action', options: g['clickActions']('runner') })
    const x = context(v, 'hard', {}, { enigma: 2, wall_of_static: 2, project_atlas: copies, hedge_fund: 9 - copies })
    return rank(x)!
  }
  assert.notEqual(choose(1).action.server, 'rd')
  assert.equal(choose(2).action.server, 'rd')
})

test('The same site objective can guide a subtype declaration instead of a server declaration', () => {
  const g = fixture('weyland_consortium_building_a_better_world')
  const prize = put(g, 'project_atlas', 'new')
  prize.counters.advancement = 1
  rez(g, 'ice_wall', 'hq')
  rez(g, 'ice_wall', 'rd')
  rez(g, 'enigma', prize.server!)
  g.corp.extraPoints = g.goal - 2
  g.corp.credits = 7
  g.runner.credits = 8
  g.runner.clicks = 2
  const tool = add(g, 'chameleon')
  g.check()
  const memory: Memory = {}
  const pilot = hardPilot(g, 'runner', { enigma: 1, ice_wall: 2, project_atlas: 2 }, memory)
  const act = () => {
    const options = g['clickActions']('runner')
    const chosen = pilot({ side: 'runner', phase: 'action', options })
    play(options[chosen].exec!(), d => d.side === 'runner' ? pilot(d) : next(d))
  }
  act()
  assert.equal(tool.zone, 'installed')
  assert.equal(memory.intent, undefined)
  act()
  assert.ok(g.runner.scored.includes(prize))
})

test('An ambush possibility need not concede a likely deciding agenda, but a nonwinning steal changes the choice', () => {
  const g = fixture('weyland_consortium_building_a_better_world')
  const card = put(g, 'project_atlas', 'new')
  card.counters.advancement = 2
  for (let i = 0; i < 3; i++) add(g, 'surfer')
  g.corp.extraPoints = g.goal - 2
  g.runner.credits = 4
  g.runner.clicks = 1
  function choose(need: number) {
    g.runner.extraPoints = g.goal - need
    g.check()
    const v = decisionView(g, { side: 'runner', phase: 'action', options: g['clickActions']('runner') })
    const x = context(v, 'hard', {}, { project_atlas: 3, project_junebug: 1 })
    return rank(x)!.action.server
  }
  assert.equal(choose(2), card.server!)
  assert.notEqual(choose(3), card.server!)
})
