import assert from 'node:assert/strict'
import test from 'node:test'
import { decide, type Memory } from '../../ai.ts'
import { boundaryAnswer, rememberIntent } from '../../ai/intent.ts'
import { observeDecision } from '../../ai/memory.ts'
import { closeRun, dominatesJack, runBoundary } from '../../ai/runner/boundary.ts'
import { launch } from '../../ai/runner/passage.ts'
import { scored } from '../rulings/corpRulingsHelpers.ts'
import { add, fixture, next, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

function attack(g: ReturnType<typeof fixture>, site = 'hq', via = '') {
  const v = decisionView(g, { side: 'runner', phase: 'action', options: g['clickActions']('runner') })
  const x = observeDecision(v, 'hard', {}, { hedge_fund: 8 })
  return launch(x, x.server(site)!, via)!
}

test('A voluntary jack earns Au Revoir and risks Ancestral Imager. A forced stop does neither', () => {
  const g = fixture()
  put(g, 'au_revoir')
  scored(g, 'ancestral_imager')
  const p = attack(g)
  const jack = runBoundary(p).find(b => b.kind === 'jack')!
  assert.equal(closeRun(jack), undefined)
  const [stop] = runBoundary({ ...p, phase: 'stopped' })
  const after = closeRun(stop)!
  assert.equal(after.v.runner.credits, g.runner.credits)
  assert.equal(after.m.runs?.hq, 1)
  assert.ok(!after.m.reached?.hq)
  add(g, 'sure_gamble')
  const survive = closeRun(runBoundary(attack(g)).find(b => b.kind === 'jack')!)!
  assert.equal(survive.v.runner.credits, g.runner.credits + 1)
  assert.equal(survive.v.runner.hand.length, 0)
})

test('First HQ success gives permanent income and unlocks a remote. Temporary funds expire', () => {
  const g = fixture(undefined, 'gabriel_santiago_consummate_professional')
  put(g, 'desperado')
  const virus = put(g, 'datasucker')
  const site = put(g, 'project_atlas', 'new').server!
  rez(g, 'off_the_grid', site)
  g.corp.badPub = 3
  const p = attack(g)
  const reached = runBoundary(p).find(b => b.kind === 'access')!
  assert.equal(reached.budget.runCredits, 3)
  const after = closeRun(reached)!
  assert.equal(after.v.runner.credits, g.runner.credits + 3)
  assert.equal(after.face(virus.uid)?.counters?.virus, 1)
  assert.equal(after.m.reached?.hq, true)
  assert.equal(after.server(site)?.root.length, 1)
  const again = launch(after, after.server('hq')!, '', reached.carry)!
  assert.equal(again.budget.runCredits, 3)
  const second = closeRun(runBoundary(again).find(b => b.kind === 'access')!)!
  assert.equal(second.v.runner.credits, g.runner.credits + 4)
  assert.equal(second.face(virus.uid)?.counters?.virus, 2)
  assert.equal(p.x.server(site)?.root.length, 2)
})

test('Optional approach defenses cannot promise either a successful access or a forced stop', () => {
  const g = fixture()
  rez(g, 'anoetic_void')
  add(g, 'hedge_fund')
  assert.ok(runBoundary(attack(g)).some(b => b.kind === 'access'))
  add(g, 'hedge_fund')
  assert.deepEqual(runBoundary(attack(g)).map(b => b.kind), ['jack'])
  g.corp.credits = 1
  assert.ok(runBoundary(attack(g)).some(b => b.kind === 'access'))
})

test('The planned approach toll and subsequent choice to keep the HQ breach survive to their real prompts', () => {
  const g = fixture()
  const toll = rez(g, 'manegarm_skunkworks')
  const event = add(g, 'account_siphon')
  add(g, 'hedge_fund')
  const memory: Memory = {}
  let answers = 0
  play(g.play(event), d => {
    if (d.side !== 'runner') return next(d)
    const v = decisionView(g, d)
    const x = observeDecision(v, 'hard', memory, { hedge_fund: 8 })
    if (d.phase === 'movement') {
      const options = runBoundary(launch(x, x.server('hq')!)!)
      const plan = options.find(b => b.kind === 'access' && b.choices?.[0].mode === 'click')!
      const reward = options.find(b => b.kind === 'reward' && b.choices?.[0].mode === 'pay')!
      assert.equal(closeRun(reward)?.v.runner.credits, g.runner.credits - 5 + 10)
      assert.deepEqual(plan.choices, [{ source: toll.uid, mode: 'click' }, { source: event.uid, mode: 'breach' }])
      rememberIntent(x, { action: v.actions[next(d)], score: 1, reason: '', boundaryChoices: plan.choices }, memory)
      return next(d)
    }
    if (v.actions.some(a => boundaryAnswer(x, a))) {
      answers++
      const stale = { ...x, v: { ...v, runSource: { ...v.runSource!, uid: 'different-copy' } } }
      assert.ok(v.actions.every(a => boundaryAnswer(stale, a) === undefined))
    }
    return v.actions.indexOf(decide(v, 'hard', memory, { hedge_fund: 8 }).action)
  })
  assert.equal(answers, 2)
  assert.equal(memory.boundary, undefined)
  assert.equal(g.runner.tags, 0)
  assert.equal(g.runner.clicks, 2)
})

test('A failed test leaves the marked server ready. Only the next success replaces access', () => {
  const g = fixture()
  const f = put(g, 'security_testing')
  f.marks['test:hq'] = g.serial
  let p = attack(g)
  const again = (kind: 'jack' | 'reward') => {
    const b = runBoundary(p).find(b => b.kind === kind)!
    const x = closeRun(b)!
    p = launch(x, x.server('hq')!, '', b.carry)!
  }
  again('jack')
  assert.ok(!runBoundary(p).some(b => b.kind === 'access'))
  again('reward')
  assert.equal(p.x.v.runner.credits, g.runner.credits + 2)
  assert.ok(runBoundary(p).some(b => b.kind === 'access'))
})

test('A first central can release the current payout. Futureproofing funds only later breakers', () => {
  const g = fixture(), current = add(g, 'reboot_on_the_trail')
  play(g.play(current))
  current.counters.credit = 2
  const event = add(g, 'reboot_futureproofing')
  const p = attack(g, 'hq', event.id)
  const access = runBoundary(p).find(b => b.kind === 'access')!
  assert.equal(access.budget.credits, p.budget.credits + 3)
  const after = closeRun(access)!
  assert.equal(after.v.runner.other.find(f => f.uid === current.uid)?.id, 'reboot_moment_of_truth')
  const next = launch(after, after.server('archives')!, '', access.carry)!
  assert.equal(next.carry.breakerBank, 7)
  assert.equal(next.budget.credits, access.budget.credits)
  assert.equal(next.budget.runCredits, 0)
})

test('Finish a profitable run only when the advantage over jacking survives possible access costs', () => {
  const g = fixture()
  put(g, 'au_revoir')
  add(g, 'dirty_laundry')
  add(g, 'sure_gamble')
  const options = runBoundary(attack(g, 'rd', 'dirty_laundry'))
  const jack = options.find(b => b.kind === 'jack')!
  const access = options.find(b => b.kind === 'access')!
  const b = access.budget
  assert.ok(dominatesJack(jack, access, { ...b, credits: b.credits - 3 }))
  assert.ok(!dominatesJack(jack, access, { ...b, credits: b.credits - 4 }))
  assert.ok(!dominatesJack(jack, access, { ...b, hand: b.hand - 1 }))
  assert.ok(!dominatesJack(jack, access, { ...b, clicks: b.clicks - 1 }))
})
