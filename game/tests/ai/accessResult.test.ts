import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { accessResult, trashQuote } from '../../ai/runner/accessResult.ts'
import { closeRun, runBoundary } from '../../ai/runner/boundary.ts'
import { freeAccess } from '../../ai/runner/freeAccess.ts'
import { breachGoal } from '../../ai/runner/breachGoals.ts'
import { finishBreach } from '../../ai/runner/finishBreach.ts'
import { launch } from '../../ai/runner/passage.ts'
import { add, fixture, next, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

function attack(g: ReturnType<typeof fixture>, site: string, list: Record<string, number> = { hedge_fund: 8 }) {
  const x = context(decisionView(g, { phase: 'action', side: 'runner', options: g['clickActions']('runner') }),
    'hard', {}, list)
  return runBoundary(launch(x, x.server(site)!)!).find(b => b.kind === 'access')!
}

test('An unaffordable first trash still satisfies the directive. Encryption Protocol taxes installed cards', () => {
  const g = fixture()
  put(g, 'neutralize_all_threats')
  const team = rez(g, 'reboot_dedicated_response_team', 'new')
  rez(g, 'encryption_protocol', 'new')
  g.runner.credits = 4
  const first = attack(g, team.server!)
  const f = first.x.server(team.server)!.root[0]
  assert.equal(trashQuote(first.x, f, first.budget), undefined)
  const left = accessResult(first, f)!
  assert.equal(left.kind, 'leave')
  assert.equal(left.boundary.x.v.runner.trashableAccess, true)
  assert.equal(trashQuote(first.x, f, { ...first.budget, credits: 5 })?.cost, 5)
  play(g.makeRun(team.server!), next)
  assert.equal(g.project('runner').runner.trashableAccess, true)
  assert.equal(g.runner.credits, 4)
})

test('An observed central asset pays a forced trash once, using restricted credits before ordinary cash', () => {
  for (const forced of [false, true]) {
    const g = fixture()
    add(g, 'private_contracts')
    if (forced) put(g, 'neutralize_all_threats')
    put(g, 'scrubber').counters.credit = 2
    g.runner.credits = 3
    const first = attack(g, 'hq')
    const hit = accessResult(first, { id: 'private_contracts', uid: 'observed' })!
    assert.equal(hit.kind, forced ? 'trash' : 'leave')
    const after = closeRun(hit.boundary)!
    const pilot = hardPilot(g, 'runner', { private_contracts: 1, hedge_fund: 8 })
    play(g.makeRun('hq'), d => d.phase === 'access' ? pilot(d) : next(d))
    assert.equal(after.v.runner.credits, g.runner.credits)
    assert.equal(after.v.corp.discard.length, g.corp.discard.length)
    assert.equal(after.v.rig.find(t => t.id === 'scrubber')!.counters!.credit, forced ? 0 : 2)
    assert.equal(first.x.v.corp.hand.length, 1)
  }
})

test('An asset behind an operation in Archives satisfies Adam’s directive and saves the next steal fee', () => {
  for (const asset of [false, true]) {
    const g = fixture(undefined, 'adam_compulsive_hacker')
    put(g, 'neutralize_all_threats')
    put(g, 'r_d_interface')
    if (asset) add(g, 'pad_campaign', 'discard').faceup = true
    add(g, 'hedge_fund', 'discard').faceup = true
    add(g, 'napd_contract', 'deck')
    add(g, 'private_contracts', 'deck')
    const top = g.corp.deck.slice(0, 2).map(({ uid, id }) => ({ uid, id }))
    g.runner.credits = 5
    const list = { hedge_fund: 9, pad_campaign: Number(asset), napd_contract: 1, private_contracts: 1 }
    const first = attack(g, 'archives', list)
    const goal = breachGoal(first.x, first.x.server('archives')!)!
    const { x } = finishBreach(first, first.x.v.corp.discard, goal)!
    const second = runBoundary(launch(x, x.server('rd')!)!).find(b => b.kind === 'access')!
    const hit = accessResult(second, top[0], 1)!
    const prize = accessResult(hit.boundary, top[1])!
    assert.equal(hit.kind, asset ? 'leave' : 'trash')
    assert.equal(prize.kind, asset ? 'steal' : 'leave')
    const pilot = hardPilot(g, 'runner', list)
    for (const site of ['archives', 'rd'])
      play(g.makeRun(site), d => d.phase === 'access' ? pilot(d) : next(d))
    assert.equal(g.runner.points, prize.points)
    assert.equal(g.runner.credits, prize.boundary.budget.credits)
  }
})

test('An Archives steal skips Fetal access damage, pays its fee and shares a first-steal trigger across the breach', () => {
  const g = fixture('jinteki_personal_evolution')
  add(g, 'fetal_ai', 'discard').faceup = true
  add(g, 'project_atlas', 'discard').faceup = true
  rez(g, 'phat_gioan_baotixita', 'new')
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  g.corp.badPub = 1
  g.runner.credits = 1
  const start = attack(g, 'archives')
  const first = accessResult(start, start.x.v.corp.discard.find(f => f.id === 'fetal_ai')!, 1)!
  assert.equal(first.boundary.budget.hand, 1)
  const second = accessResult(first.boundary, first.boundary.x.v.corp.discard[0])!
  const done = closeRun(second.boundary)!
  assert.equal(done.v.runner.hand.length, 0)
  assert.equal(done.v.runner.credits, 0)
  assert.equal(done.v.runner.points, 4)
  assert.equal(done.v.corp.discard.length, 0)
})

test('A second run can recover points by trashing The Board, but cannot steal twice from Haarpsichord', () => {
  const g = fixture('haarpsichord_studios_entertainment_unleashed')
  const site = rez(g, 'the_board', 'new').server!
  add(g, 'project_atlas', 'discard').faceup = true
  add(g, 'project_atlas', 'discard').faceup = true
  put(g, 'brain_chip')
  const start = attack(g, 'archives')
  const first = accessResult(start, start.x.v.corp.discard[0], 1)!
  assert.equal(first.points, 1)
  const second = accessResult(first.boundary, first.boundary.x.v.corp.discard[0])!
  assert.equal(second.kind, 'leave')
  const x = closeRun(second.boundary)!
  const board = runBoundary(launch(x, x.server(site)!)!).find(b => b.kind === 'access')!
  const trash = accessResult(board, x.server(site)!.root[0])!
  assert.equal(trash.points, 3)
  assert.equal(trash.boundary.x.v.runner.handSize, start.x.v.runner.handSize + 4)
  assert.equal(trash.boundary.x.v.runner.points, 4)
})

test('Access damage with an unknown grip survivor cannot guarantee a follow-up when a trash may draw three', () => {
  const g = fixture()
  add(g, 'ive_had_worse')
  add(g, 'sure_gamble')
  add(g, 'shock', 'discard').faceup = true
  const b = attack(g, 'archives')
  assert.equal(accessResult(b, b.x.v.corp.discard[0]), undefined)
})

test('At match point, inspect a large unknown Archives for free unless a reveal or jack-out changes resources', () => {
  const g = fixture()
  g.runner.extraPoints = g.goal - 1
  g.check()
  put(g, 'corroder')
  for (const id of ['hedge_fund', 'project_atlas', 'sds_drone_deployment', 'hedge_fund', 'project_atlas'])
    add(g, id, 'discard').faceup = false
  function free(extra: Record<string, number> = {}) {
    const menu = { side: 'runner', phase: 'action', options: g['clickActions']('runner') } as const
    const x = context(decisionView(g, menu), 'hard', {},
      { hedge_fund: 10, project_atlas: 2, sds_drone_deployment: 1, ...extra })
    const exits = runBoundary(launch(x, x.server('archives')!)!)
    return freeAccess(exits.find(b => b.kind === 'jack')!, exits.find(b => b.kind === 'access')!)
  }
  assert.equal(free(), true)
  assert.equal(free({ cyberdex_virus_suite: 1 }), false)
  assert.equal(free({ shock: 1 }), false)
  put(g, 'au_revoir')
  assert.equal(free(), false)
})
