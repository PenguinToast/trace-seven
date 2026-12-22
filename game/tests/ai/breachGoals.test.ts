import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { launch } from '../../ai/runner/passage.ts'
import { runBoundary } from '../../ai/runner/boundary.ts'
import { finishBreach } from '../../ai/runner/finishBreach.ts'
import { breachGoal, knownBoard } from '../../ai/runner/breachGoals.ts'
import { add, fixture, put, rez } from '../rulings/rigCases.ts'

const access = { credits: 0, hand: 2, clicks: 0, runCredits: 0, afterRun: 4 }

test('Removing a score-area penalty can win when an exposed two-point agenda cannot', () => {
  for (const board of ['the_board', 'reboot_the_board']) {
    const g = fixture()
    const tax = rez(g, board, 'new')
    g.addToScore(add(g, 'project_atlas'), 'runner')
    const target = put(g, 'project_atlas', 'new')
    target.faceup = true
    g.runner.extraPoints = g.goal - 3
    g.check()
    const x = context(g.project('runner'), 'hard', {}, { project_atlas: 2, [board]: 1, hedge_fund: 8 })
    assert.equal(x.v.runner.goal - x.v.runner.points, 2)
    const run = (id: string, credits: number) => breachGoal(x, x.server(id)!)!.evaluate(x, { ...access, credits })
    assert.equal(run(target.server!, 10).win, 0)
    assert.equal(run(tax.server!, 10).win, 1)
    assert.equal(run(tax.server!, 0).win, 0)
  }
})

test('Points from trashing the revealed R&D top or the only card in HQ still require payment', () => {
  for (const id of ['hq', 'rd']) {
    const g = fixture()
    const prize = 'chairman_hiro'
    add(g, prize, id === 'hq' ? 'hand' : 'deck')
    g.runner.extraPoints = g.goal - 2
    g.check()
    const x = context(g.project('runner'), 'hard', {}, { [prize]: 1, hedge_fund: 8 })
    if (id === 'hq') x.opponent!.held = [prize]
    else x.rd = [prize]
    const goal = breachGoal(x, x.server(id)!)!
    assert.equal(goal.evaluate(x, access).win, 0)
    assert.equal(goal.evaluate(x, { ...access, credits: 10 }).win, 1)
    if (id === 'hq') {
      x.v.corp.deck--
      x.v.corp.hand.push({ uid: 'unknown' })
      const partial = breachGoal(x, x.server(id)!)!
      assert.ok(partial.evaluate(x, { ...access, credits: 10 }).win < 1)
    }
  }
})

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
  const v = g.project('runner')
  const x = context(v, 'hard', {}, { hedge_fund: 8, bellona: 1, project_junebug: 1 })
  const publicView = knownBoard(x)
  assert.equal(publicView.opponent!.possible('bellona'), 0)
  assert.equal(breachGoal(x, x.server(a.server!)!)!.agenda, 1)
  assert.equal(breachGoal(x, x.server('rd')!)!.agenda, 0)
  assert.equal(v.servers.find(s => s.id === a.server)!.root[0].id, undefined)
})

test('Alternative R&D reveals exclude exactly that copy from the next HQ access', () => {
  const g = fixture()
  add(g, 'offworld_office', 'deck')
  add(g, 'project_atlas', 'hand')
  const x = context(g.project('runner'), 'hard', {}, { hedge_fund: 8, offworld_office: 1, project_atlas: 1 })
  const hq = (rd?: string[]) => breachGoal({ ...x, rd }, x.server('hq')!)!
  const prizes = (goal: ReturnType<typeof hq>) => new Set([...goal.samples(access)].map(o => o!.cards[0].id))
  const blind = hq(), office = hq(['offworld_office']), atlas = hq(['project_atlas'])
  assert.deepEqual(prizes(office), new Set(['project_atlas', 'hedge_fund']))
  assert.deepEqual(prizes(atlas), new Set(['offworld_office', 'hedge_fund']))
  assert.deepEqual(prizes(blind), new Set(['offworld_office', 'project_atlas', 'hedge_fund']))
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

test('Only the branch that actually steals carries those points and payments to the next run', () => {
  const g = fixture('weyland_consortium_building_a_better_world')
  for (let i = 0; i < 2; i++) add(g, 'sure_gamble')
  add(g, 'hedge_fund', 'deck')
  add(g, 'fetal_ai', 'deck')
  put(g, 'neutralize_all_threats')
  g.runner.credits = 6
  g.corp.badPub = 1
  const x = context(g.project('runner'), 'hard', {}, { hedge_fund: 9, fetal_ai: 1 })
  const s = x.server('rd')!, goal = breachGoal(x, s)!
  const b = runBoundary(launch(x, s)!).find(t => t.kind === 'access')!
  const after = Array.from(goal.samples(b.budget), sample => {
    const result = finishBreach(b, sample!.cards, goal)!
    const r = result.x.v.runner
    return [sample!.cards[0].id, [r.points, r.credits, r.hand.length]]
  })
  assert.deepEqual(Object.fromEntries(after), { fetal_ai: [2, 5, 0], hedge_fund: [0, 6, 2] })
})

test('A known winning collection in Archives needs one shared budget', () => {
  const g = fixture()
  for (let i = 0; i < 2; i++) add(g, 'bellona', 'discard').faceup = true
  g.runner.extraPoints = g.goal - 4
  g.check()
  const v = g.project('runner')
  const x = context(v, 'hard', {}, { hedge_fund: 8, bellona: 2 })
  const goal = breachGoal(x, x.server('archives')!)!
  assert.equal(goal.evaluate(x, { ...access, runCredits: 5 }).win, 0)
  assert.equal(goal.evaluate(x, { ...access, runCredits: 5, credits: 5 }).win, 1)
})

test('Already stolen points can enable retaliation after a second breach', () => {
  const g = fixture()
  put(g, 'send_a_message', 'new').faceup = true
  const list = { send_a_message: 2, measured_response: 1 }
  const x = context(g.project('runner'), 'hard', {}, list)
  const goal = breachGoal(x, x.v.servers.at(-1)!)!
  const b = { credits: 0, hand: 3, clicks: 0, runCredits: 8, afterRun: 0 }
  assert.ok(goal.evaluate(x, b).value > 0)
  const ahead = { ...x, v: { ...x.v, runner: { ...x.v.runner, points: 2 } } }
  const later = breachGoal(ahead, ahead.v.servers.at(-1)!)!
  assert.equal(later.evaluate(ahead, b).value, 0)
  assert.ok(later.evaluate(ahead, { ...b, afterRun: 8 }).value > 0)
  const recovery = later.evaluate(ahead, { ...b, clicks: 2 })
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

test('A blind central access earns the winning payoff only on the chance of hitting', () => {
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
  assert.equal(blind.value, seen.value * blind.win)
  assert.equal(blind.receipts.find(t => !t.win)!.value, 0)
})
