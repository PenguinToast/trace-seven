import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { rank } from '../../ai/policy.ts'
import { closeRun, runBoundary } from '../../ai/runner/boundary.ts'
import { launch, iceReplies } from '../../ai/runner/passage.ts'
import { routeOdds, run } from '../../ai/runner/runs.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

test('Fund the break before promising game point through a guard that can restore the discarded upgrade', () => {
  const g = fixture()
  const agenda = put(g, 'project_atlas', 'new')
  agenda.rememberInstalled()
  rez(g, 'architect', agenda.server)
  put(g, 'mimic')
  add(g, 'manegarm_skunkworks', 'discard').faceup = true
  const list = { architect: 1, project_atlas: 1, manegarm_skunkworks: 2, hedge_fund: 8 }
  g.runner.credits = 1
  g.runner.clicks = 2
  g.runner.extraPoints = g.goal - 2
  g.check()
  const forecast = () => {
    const v = decisionView(g, { side: 'runner', phase: 'action', options: g['clickActions']('runner') })
    const x = context(v, 'hard', {}, list)
    const s = x.server(agenda.server)!
    return { x, s, path: [...iceReplies(launch(x, s)!)][0] }
  }
  const { x, s, path } = forecast()
  assert.equal(path, undefined)
  assert.equal(run(x, s).prize, undefined)
  assert.equal(routeOdds(x, s)?.breach, 0)
  assert.equal(rank(x)?.action.kind, 'credit')
  g.runner.credits++
  g.runner.clicks--
  const funded = forecast()
  assert.equal(funded.path!.budget.credits, 0)
  assert.equal(run(funded.x, funded.s).prize, 2)
  assert.throws(() => play(g.makeRun(s.id), hardPilot(g, 'runner', list)), () => g.winner === 'runner')
})

test('With only one break, prevent the visible Archives install ahead of the blind R&D install', () => {
  const g = fixture()
  rez(g, 'architect')
  add(g, 'manegarm_skunkworks', 'discard').faceup = true
  add(g, 'hedge_fund', 'deck')
  put(g, 'mimic')
  g.runner.credits = 1
  const runner = hardPilot(g, 'runner', { architect: 1, manegarm_skunkworks: 2, hedge_fund: 8 })
  const broken: number[] = []
  play(g.makeRun('hq'), d => {
    const index = runner(d)
    const sub = d.options[index]?.subIndex
    if (sub !== undefined) broken.push(sub)
    return index
  })
  assert.deepEqual(broken, [1])
})

test('Trashing the only access restriction gives the ice an install target on the return trip', () => {
  const g = fixture()
  const agenda = put(g, 'project_atlas', 'new')
  agenda.rememberInstalled()
  const site = agenda.server!
  rez(g, 'crick', site)
  const guard = rez(g, 'ash_2x3zb9cy', site)
  g.runner.credits = 3
  g.runner.clicks = 2
  g.runner.extraPoints = g.goal - 2
  g.check()
  const v = decisionView(g, { side: 'runner', phase: 'action', options: g['clickActions']('runner') })
  const x = context(v, 'hard', {}, { project_atlas: 1, ash_2x3zb9cy: 1, crick: 1, hedge_fund: 8 })
  const [first] = iceReplies(launch(x, x.server(site)!)!)
  assert.ok(first)
  const stripped = runBoundary(first).find(b => b.x.v.corp.discard.some(t => t.id === guard.id))!
  const next = closeRun(stripped)!
  const replies = [...iceReplies(launch(next, next.server(site)!, '', stripped.carry)!)]
  // The card must leave Archives, but Crick need not install here.
  assert.ok(replies.every(p => p && !p.x.v.corp.discard.some(f => f.id === guard.id)))
  assert.ok(replies.some(p => p?.x.server('rd')!.root.some(f => f.seenId === guard.id)))
  assert.ok(replies.some(p => p?.x.server(site)!.root.some(f => f.seenId === guard.id && !f.rezzed)))
  assert.equal(run(next, next.server(site)!).prize, undefined)
})

test('Save a credit when the unbroken guard can reinstall Ash and neither evasion nor trash is affordable', () => {
  const g = fixture()
  const agenda = put(g, 'project_atlas', 'new')
  agenda.rememberInstalled()
  const site = agenda.server!
  rez(g, 'architect', site)
  add(g, 'ash_2x3zb9cy', 'discard').faceup = true
  g.runner.credits = 2
  g.runner.clicks = 1
  g.runner.extraPoints = g.goal - 2
  g.check()
  const list = { project_atlas: 1, architect: 1, ash_2x3zb9cy: 1, hedge_fund: 8 }
  function choice(bank: number) {
    g.corp.credits = bank
    const options = g['clickActions']('runner').filter(a => a.kind === 'credit' || a.kind === 'run' && a.server === site)
    const v = decisionView(g, { side: 'runner', phase: 'action', options })
    return rank(context(v, 'hard', { turn: v.turn, reached: { [site]: true } }, list))?.action.kind
  }
  assert.equal(choice(0), 'run')
  assert.equal(choice(10), 'credit')
})

test('Bank the full price of a returning steal tax. Hidden install alternatives cannot prove that line', () => {
  const g = fixture()
  const agenda = put(g, 'project_atlas', 'new')
  agenda.rememberInstalled()
  const site = agenda.server!
  rez(g, 'architect', site)
  const guard = add(g, 'red_herrings', 'discard')
  guard.faceup = true
  g.runner.credits = 4
  g.runner.clicks = 2
  g.runner.extraPoints = g.goal - 2
  g.check()
  const list = { project_atlas: 1, architect: 1, red_herrings: 1, hedge_fund: 8 }
  function forecast() {
    const v = decisionView(g, { side: 'runner', phase: 'action', options: g['clickActions']('runner') })
    const x = context(v, 'hard', {}, list)
    return { x, answers: [...iceReplies(launch(x, x.server(site)!)!)] }
  }
  const { x, answers } = forecast()
  assert.ok(answers.some(p => p?.x.v.corp.discard.length === 1)) // Optional decline.
  assert.ok(answers.some(p => p?.x.server(site)!.root.length === 2))
  assert.equal(rank(x)?.action.kind, 'credit')
  // Same board, but one unseen card could be an additional lock.
  const unseen = context(x.v, 'hard', {}, { ...list, hedge_fund: 7, ash_2x3zb9cy: 1 })
  assert.deepEqual([...iceReplies(launch(unseen, unseen.server(site)!)!)], [undefined])
  g.runner.credits++
  g.runner.clicks--
  assert.equal(rank(forecast().x)?.action.server, site)
  const runner = hardPilot(g, 'runner', list)
  assert.throws(() => play(g.makeRun(site), d => {
    if (d.side === 'corp') {
      const i = d.options.findIndex(a => a.card === guard.uid || a.server === site || a.mode === site)
      if (i >= 0) return i
    }
    return runner(d)
  }), () => g.winner === 'runner')
  assert.equal(g.runner.credits, 0)
})
