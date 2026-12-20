import assert from 'node:assert/strict'
import test from 'node:test'
import { decide, type Memory } from '../../ai.ts'
import { observeDecision, rememberAction } from '../../ai/memory.ts'
import { run } from '../../ai/runner/runs.ts'
import { repeatsStop } from '../../ai/runner/retries.ts'
import * as L from '../../engine/logMessages.ts'
import { skip } from '../../ai/shared.ts'
import { add, fixture, mock, next, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

function menu(g: ReturnType<typeof fixture>) {
  return decisionView(g, { side: 'runner', phase: 'action', options: g['basics']('runner') })
}

test('A toll unknown to the planner cannot lure the Runner back with the same bank next turn', () => {
  const g = fixture()
  // No AI hint for this effect. The only evidence is the outcome of the run.
  const gate = rez(g, mock('cayambe_grid', {
    when: { approachServer: (g, p) => g.run?.server === p.server && g.runner.credits < 9 },
    on: { approachServer: function* (g) { g.gain('runner', -2); g.endRun() } },
  }))
  add(g, 'hedge_fund')
  for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
  g.runner.credits = 8
  const memory: Memory = {}
  function act(m: Memory) {
    const v = menu(g)
    v.actions = v.actions.filter(a => a.kind === 'credit' || a.kind === 'run' && a.server === 'hq')
    return decide(v, 'hard', m).action
  }
  assert.equal(act(memory).kind, 'run')
  play(g.makeRun('hq'))
  assert.equal(g.runner.credits, 6)
  // No intervening decision. Captions can roll off before the Runner
  // next chooses a route, without obscuring the actual stop.
  for (let i = 0; i < 24; i++) {
    g.log(L.runner(L.msg('Pass priority')), 'runner')
    g.transcript.endStep()
  }
  assert.equal(act(memory).kind, 'credit')
  g.turn++
  g.runner.credits = 8
  const saved = JSON.parse(JSON.stringify(memory)) as Memory
  assert.equal(act(saved).kind, 'credit')
  assert.equal(act({}).kind, 'run')
  // An unrelated successful breach doesn't erase the failed approach.
  const x = observeDecision(menu(g), 'hard', saved)
  assert.notEqual(run(x, x.server('rd')!), skip)
  assert.notEqual(run(x, x.server('hq')!, 'overclock'), skip)
  // Taking extra tags cannot make a losing approach worth repeating.
  const tagged = { ...x, v: { ...x.v, runner: { ...x.v.runner, tags: 1 } } }
  assert.equal(repeatsStop(tagged, x.server('hq')!, ''), true)
  rememberAction(x, x.v.actions.find(a => a.kind === 'run' && a.server === 'rd')!, saved)
  play(g.makeRun('rd'))
  assert.equal(act(saved).kind, 'credit')
  g.runner.credits++
  assert.equal(act(saved).kind, 'run')
  play(g.makeRun('hq'))
  assert.ok(g.project('runner').centralRuns?.includes('hq'))
  // A more expensive success doesn't validate the old, cheaper plan.
  g.turn++
  g.flags = {}
  g.runner.credits = 8
  assert.equal(act(saved).kind, 'credit')
  put(g, 'buzzsaw')
  assert.equal(act(structuredClone(saved)).kind, 'run')
  g.move(gate, 'discard')
  assert.equal(act(saved).kind, 'run')
})

test('After running out of money at ice, extra clicks reopen a route that accepts click breaks', () => {
  for (const id of ['palisade', 'bran_1_0']) {
    const g = fixture()
    rez(g, id)
    add(g, 'hedge_fund')
    g.runner.credits = 0
    g.runner.clicks = 1
    const memory: Memory = {}
    const x = observeDecision(menu(g), 'medium', memory)
    rememberAction(x, x.v.actions.find(a => a.kind === 'run' && a.server === 'hq')!, memory)
    g.runner.clicks--
    play(g.makeRun('hq'))
    observeDecision(menu(g), 'medium', memory)
    assert.equal(memory.stoppedRuns?.length, 1)
    g.turn++
    g.runner.clicks = 4
    const retry = observeDecision(menu(g), 'medium', memory)
    assert.equal(repeatsStop(retry, retry.server('hq')!, ''), id === 'palisade')
  }
})

test('Losing a psi game does not teach the Runner to avoid a viable server', () => {
  const g = fixture()
  rez(g, 'letheia_nisei')
  const memory: Memory = {}
  const x = observeDecision(menu(g), 'hard', memory)
  rememberAction(x, x.v.actions.find(a => a.kind === 'run' && a.server === 'hq')!, memory)
  let bid = 0
  play(g.makeRun('hq'), d => d.psiBid ? bid++ : next(d))
  assert.equal(bid, 2)
  observeDecision(menu(g), 'hard', memory)
  assert.equal(memory.stoppedRuns, undefined)
})

test('Automatic Archives success spends Security Testing but can leave hidden points or another payout', () => {
  const g = fixture()
  put(g, 'security_testing').marks['test:archives'] = g.serial
  put(g, 'desperado')
  add(g, 'project_atlas', 'discard')
  const memory: Memory = {}
  const quote = (via = '') => {
    const x = observeDecision(menu(g), 'hard', memory)
    return run(x, x.server('archives')!, via)
  }

  const x = observeDecision(menu(g), 'hard', memory)
  rememberAction(x, x.v.actions.find(a => a.kind === 'run' && a.server === 'archives')!, memory)
  // No intervening pilot decision. Security Testing replaced the breach.
  play(g.makeRun('archives'))
  assert.ok(menu(g).corp.discard.some(f => !f.id))
  assert.notEqual(quote(), skip)
  assert.equal(memory.reached?.archives, true)
  assert.equal(memory.runs?.archives, 1)

  play(g.makeRun('archives'))
  assert.equal(g.runner.points, 2)
  assert.equal(quote(), skip)
  add(g, 'dirty_laundry')
  assert.notEqual(quote('dirty_laundry'), skip)
  const contract = put(g, 'temujin_contract', undefined, d => d.options.findIndex(o => o.label === 'Archives'))
  memory.marks = { [contract.uid]: 'archives' }
  assert.notEqual(quote(), skip)
})
