import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { invite } from '../../heist/contacts.ts'
import { heistDeal } from '../../heist/setup.ts'
import { nextHeist, planHeist, raid, type Heist } from '../../heist/model.ts'
import { auditCredits } from '../../heist/rules.ts'
import { control } from '../../heist/systems.ts'
import { add, exercise, step } from '../rulings/corpRulingsHelpers.ts'

function fixture() {
  const initial = planHeist('swift', 3, 8)
  const h: Heist = { ...initial, job: 'evidence', first: 'evidence', sites: invite(initial.sites!, 'journalist') }
  const corp = { ...decks['starter-corp'], cards: { offworld_office: 1, palisade: 40 }, format: 'open' }
  const runner = { ...decks['starter-runner'], cards: { sure_gamble: 30 }, format: 'open' }
  const g = new Match('audit', corp, runner, { heist: h, setup: {
    servers: [{ id: 'remote1', root: ['offworld_office'] }],
  } })
  const project = g.servers.find(s => s.id === 'remote1')!.root[0]
  return { g, h, project }
}
const view = (g: Match) => g.project('runner').heist!
function run(g: Match, id: string) {
  const action = g.project('runner').actions.find(a => a.kind === 'run' && a.server === id)
  assert.ok(action, id)
  g.apply('runner', action.key)
  for (let i = 0; !g.winner; i++) {
    assert.ok(i < 80)
    const v = g.project(g.actingSeat)
    if (v.phase === 'action' || v.actions.some(a => a.mode === 'push' || a.mode === 'sell')) return
    const step = v.actions.find(a => a.access === 'steal') ?? v.actions.find(a => a.kind === 'continue') ?? v.actions[0]
    g.apply(v.side, step.key)
  }
}
function choose(g: Match, mode: string) {
  const a = g.project('runner').actions.find(a => a.mode === mode)
  assert.ok(a, mode)
  g.apply('runner', a.key)
}

test('Audit only accepts its original agenda, including after a facedown trip to Archives', () => {
  const { g, project } = fixture()
  const old = project.uid
  assert.equal(view(g).project, 'remote1')
  assert(!JSON.stringify(view(g)).includes(project.id))
  add(g, project.id, 'deck')
  run(g, 'rd')
  assert.equal(view(g).progress, 1)
  assert.equal(view(g).project, 'remote1')
  exercise(g.trash(project))
  assert.notEqual(project.uid, old)
  assert.equal(view(g).project, 'archives')
  run(g, 'hq')
  choose(g, 'push')
  assert.deepEqual(view(g).targets, ['archives'])
  run(g, 'archives')
  choose(g, 'publish')
  assert.equal(g.winner, 'runner')
  assert.equal(view(g).payload, 'publish')
})

test('Audit pays exactly one finale reward and suppresses the normal stolen system', () => {
  for (const mode of ['sell', 'publish'] as const) {
    const { g, h } = fixture()
    run(g, 'remote1')
    assert.equal(view(g).progress, 0)
    run(g, 'hq')
    run(g, 'rd')
    assert.equal(g.winner, undefined)
    choose(g, mode)
    assert.equal(view(g).bonus, true)
    const next = nextHeist({ ...h, bonus: view(g).bonus, payload: view(g).payload }, raid(h)!.loot)
    assert.deepEqual(control(next).runner, [])
    const finale = nextHeist(next)
    const deal = heistDeal(finale, 'audit')
    const start = new Match('audit/hq', deal.corp, deal.runner, { heist: finale, setup: deal.setup })
    assert.equal(start.runner.credits, 7 + (mode === 'sell' ? auditCredits : 0))
    assert.equal(start.corp.badPub, Number(mode === 'publish'))
    assert.equal(finale.caches, 1)
  }
})

test('Scored Audit projects close the bonus without denying an uncommitted safe exit', () => {
  const { g, project } = fixture()
  project.counters.advancement = g.advancement(project)
  exercise(g.score(project))
  assert.equal(view(g).project, 'scored')
  run(g, 'hq')
  run(g, 'rd')
  assert.equal(g.winner, 'runner')
  assert.equal(view(g).bonus, false)
  assert.equal(view(g).payload, undefined)
})

test('Taking the safe exit secures no Audit payout, even after a central agenda steal', () => {
  const { g } = fixture()
  add(g, 'offworld_office', 'deck')
  run(g, 'hq')
  run(g, 'rd')
  choose(g, 'extract')
  assert.equal(view(g).bonus, false)
  assert.equal(view(g).payload, undefined)
  assert.equal(g.winner, 'runner')
})

test('A winning steal automatically publishes only a completed Audit', () => {
  for (const central of [false, true]) {
    const { g } = fixture()
    run(g, 'hq')
    if (central) {
      run(g, 'rd')
      choose(g, 'push')
    }
    g.runner.extraPoints = 5
    run(g, 'remote1')
    assert.equal(g.reason, 'Agenda points')
    assert.equal(view(g).bonus, central)
    assert.equal(view(g).payload, central ? 'publish' : undefined)
  }
})

test('Losing the project after committing forfeits both loot and payout', () => {
  const { g, project } = fixture()
  run(g, 'hq')
  run(g, 'rd')
  choose(g, 'push')
  project.counters.advancement = g.advancement(project)
  while (g.runner.clicks) step(g, 'credit')
  step(g, 'end-turn')
  for (let n = 0; !g.winner; n++) {
    assert.ok(n < 40)
    const v = g.project(g.actingSeat)
    const a = v.actions.find(a => a.kind === 'score') ?? v.actions.find(a => a.kind === 'continue') ?? v.actions[0]
    g.apply(v.side, a.key)
  }
  assert.equal(g.winner, 'corp')
  assert.equal(g.reason, 'Project scored')
  assert.equal(view(g).bonus, false)
  assert.equal(view(g).payload, undefined)
  assert.equal(g.corp.points, 2)
})
