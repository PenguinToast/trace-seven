import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { breachGoal, knownRoots } from '../../ai/runner/breachGoals.ts'
import { add, fixture, put, rez } from '../rulings/rigCases.ts'

const access = { credits: 0, hand: 2, clicks: 0, runCredits: 0, afterRun: 4 }

test('Access damage and payments precede a winning steal. Personal Evolution comes too late', () => {
  const g = fixture('jinteki_personal_evolution')
  const prize = put(g, 'fetal_ai', 'new')
  prize.faceup = true
  rez(g, 'strongbox', prize.server)
  g.runner.extraPoints = g.goal - 1
  g.check()
  const x = context(g.project('runner'), 'hard', {}, { fetal_ai: 1, strongbox: 1, hedge_fund: 8 })
  const goal = breachGoal(x, x.server(prize.server!)!)!
  const paid = { ...access, clicks: 1, runCredits: 2 }
  assert.equal(goal.evaluate(x, paid).win, 1)
  assert.equal(goal.evaluate(x, { ...paid, clicks: 0 }).win, 0)
  assert.equal(goal.evaluate(x, { ...paid, runCredits: 1 }).win, 0)
  assert.equal(goal.evaluate(x, { ...paid, hand: 1 }).fatal, 1)
})

test('A hypothetical reveal cannot replace the initial remote read or hide a possible ambush', () => {
  const g = fixture()
  const prize = put(g, 'bellona', 'new')
  prize.counters.advancement = 2
  put(g, 'ice_wall', prize.server)
  add(g, 'project_junebug', 'deck')
  g.runner.extraPoints = g.goal - 1
  g.check()
  const list = { bellona: 1, project_junebug: 1, ice_wall: 1, hedge_fund: 8 }
  const x = context(g.project('runner'), 'hard', {}, list)
  const goal = breachGoal(x, x.server(prize.server!)!)!
  const paid = { ...access, credits: 5 }
  const first = goal.evaluate(x, paid)
  assert.equal(goal.buffer, 4)
  assert.ok(first.win > 0 && first.win < 1)
  assert.equal(first.safe, false)
  assert.equal(goal.evaluate(x, { ...paid, hand: 4 }).safe, true)
  assert.equal(goal.evaluate(x, { ...paid, credits: 4 }).win, 0)
  prize.faceup = true
  const after = context(g.project('runner'), 'hard', {}, list)
  assert.deepEqual(goal.evaluate(after, paid), first)
})

test('Empty Archives permits continuation. An unresolved psi contest does not promise a win', () => {
  const g = fixture()
  g.runner.extraPoints = g.goal - 1
  g.check()
  const list = { the_future_perfect: 1, hedge_fund: 8 }
  const evaluate = () => {
    const x = context(g.project('runner'), 'hard', {}, list)
    return breachGoal(x, x.server('archives')!)!.evaluate(x, access)
  }
  assert.equal(evaluate().continue, true)
  add(g, 'the_future_perfect', 'discard').faceup = true
  assert.equal(evaluate().win, 0)
  assert.equal(evaluate().continue, false)
  g.corp.credits = 0
  assert.equal(evaluate().win, 1)
})

test('A previously exposed agenda stays in its remote, outside the hidden central inventory', () => {
  const g = fixture()
  const a = put(g, 'bellona', 'new')
  a.marks.runnerSeen = 1
  const x = context(g.project('runner'), 'hard', {}, { hedge_fund: 8, bellona: 1, project_junebug: 1 })
  const publicView = knownRoots(x)
  assert.equal(publicView.opponent!.possible('bellona'), 0)
  assert.equal(breachGoal(x, x.server(a.server!)!)!.agenda, 1)
  assert.equal(breachGoal(x, x.server('rd')!)!.agenda, 0)
  assert.equal(x.server(a.server!)!.root[0].id, undefined)
})

test('A discarded operation can be a safe stepping stone only once identified', () => {
  const g = fixture()
  const f = add(g, 'hedge_fund', 'discard')
  add(g, 'bellona', 'deck')
  const evaluate = () => {
    const x = context(g.project('runner'), 'hard', {}, { hedge_fund: 9, bellona: 1 })
    return breachGoal(x, x.server('archives')!)!.evaluate(x, { ...access, credits: 5 })
  }
  assert.equal(evaluate().value, 0)
  assert.equal(evaluate().continue, false)
  f.faceup = true
  assert.equal(evaluate().continue, true)
})

test('Continuing past a blind central reserves steal payments and damage but never borrows the possible points', () => {
  const g = fixture('weyland_consortium_building_a_better_world')
  add(g, 'hedge_fund', 'deck')
  const budget = { ...access, credits: 6, clicks: 2, runCredits: 1 }
  const next = (agenda: string) => {
    const x = context(g.project('runner'), 'hard', {}, { hedge_fund: 9, [agenda]: 1 })
    return breachGoal(x, x.server('rd')!)!.evaluate(x, budget).through
  }
  // Either card may be on top. A temporary credit helps to pay, but
  // the unseen Fetal cannot contribute points to a later winning line.
  assert.deepEqual(next('fetal_ai'), { ...budget, hand: 0, runCredits: 0, credits: 5 })
  assert.equal(next('hyperloop_extension'), undefined)
  put(g, 'neutralize_all_threats')
  assert.equal(next('fetal_ai'), undefined)
})

test('A known winning collection in Archives needs one shared budget', () => {
  const g = fixture()
  for (let i = 0; i < 2; i++) add(g, 'bellona', 'discard').faceup = true
  g.runner.extraPoints = g.goal - 4
  g.check()
  const x = context(g.project('runner'), 'hard', {}, { hedge_fund: 8, bellona: 2 })
  const goal = breachGoal(x, x.server('archives')!)!
  assert.equal(goal.evaluate(x, { ...access, runCredits: 5 }).win, 0)
  assert.equal(goal.evaluate(x, { ...access, runCredits: 5, credits: 5 }).win, 1)
})

test('A possible earlier steal can enable retaliation but cannot supply the winning points', () => {
  const g = fixture()
  put(g, 'send_a_message', 'new').faceup = true
  const list = { send_a_message: 2, measured_response: 1 }
  const x = context(g.project('runner'), 'hard', {}, list)
  const goal = breachGoal(x, x.v.servers.at(-1)!)!
  const b = { credits: 0, hand: 3, clicks: 0, runCredits: 8, afterRun: 0 }
  assert.ok(goal.evaluate(x, b).value > 0)
  assert.equal(goal.evaluate(x, b, true).value, 0)
  assert.ok(goal.evaluate(x, { ...b, afterRun: 8 }, true).value > 0)
  const recovery = goal.evaluate(x, { ...b, clicks: 2 }, true)
  assert.ok(recovery.value > 0)
  assert.equal(recovery.win, 0)
})

test('Two compulsory steals turn on retaliation together and both consume grip before the reply', () => {
  for (const site of ['archives', 'hq']) {
    const g = fixture('jinteki_personal_evolution')
    const ids = ['project_vitruvius', 'project_vitruvius']
    for (const id of ids) {
      if (site === 'archives') add(g, id, 'discard').faceup = true
      else add(g, id)
    }
    const list = { hedge_fund: 8, project_vitruvius: 2, measured_response: 1 }
    const x = context(g.project('runner'), 'hard', {}, list)
    if (site === 'hq') x.opponent!.held = ids
    const goal = breachGoal(x, x.server(site)!, site === 'hq' ? 'legwork' : '')!
    const b = { ...access, hand: 5, afterRun: 0 }
    assert.equal(goal.evaluate(x, b).value, 0)
    assert.ok(goal.evaluate(x, { ...b, afterRun: 8 }).value > 0)
  }
})

test('An optional steal cost can be declined but cannot consume cards needed for the remaining accesses', () => {
  const g = fixture()
  const agenda = put(g, 'send_a_message', 'new')
  agenda.faceup = true
  rez(g, 'angelique_garza_correa', agenda.server)
  rez(g, 'daniela_jorge_inacio', agenda.server)
  const list = { send_a_message: 1, angelique_garza_correa: 1, daniela_jorge_inacio: 1 }
  const x = context(g.project('runner'), 'hard', {}, list)
  const goal = breachGoal(x, x.server(agenda.server!)!)!
  assert.equal(goal.evaluate(x, { ...access, hand: 1 }).safe, false)
  const decline = goal.evaluate(x, access)
  assert.ok(decline.safe)
  assert.equal(decline.steal, 0)
  assert.equal(goal.evaluate(x, { ...access, hand: 4 }).steal, 1)
})

test('Revealed R&D points justify a higher investment than the same blind central access', () => {
  const g = fixture()
  add(g, 'offworld_office', 'deck')
  g.runner.extraPoints = g.goal - 1
  g.check()
  const x = context(g.project('runner'), 'hard', {}, { hedge_fund: 8, offworld_office: 1 })
  const site = x.server('rd')!, revealed = { ...x, rd: ['offworld_office'] }
  const blind = breachGoal(x, site)!.evaluate(x, access)
  const seen = breachGoal(revealed, site)!.evaluate(revealed, access)
  assert.ok(blind.win > 0 && blind.win < 1)
  assert.equal(seen.win, 1)
  assert.ok(blind.value < seen.value * blind.win)
})
