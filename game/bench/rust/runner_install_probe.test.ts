import assert from 'node:assert/strict'
import test from 'node:test'
import { validate } from '../../catalog.ts'
import { canPair } from '../../lists.ts'
import { probe, scenarios } from './runner_install_probe.ts'

type Step = Extract<ReturnType<typeof probe>['rows'][number], { type: 'step' }>
const picked = (s: Step) => s.actions[s.choice]
const testing = (s: Step) => (s.view.rig as { id: string; counters?: { power?: number } }[])
  .find(f => f.id === 'environmental_testing')

function exercise(plan: typeof scenarios[number], tensors = false) {
  const { rows, stats } = probe(plan, tensors)
  const header = rows[0], end = rows.at(-1)!
  assert.ok(header.type === 'game' && canPair(header.corp, header.runner))
  for (const deck of [header.corp, header.runner]) {
    assert.equal(deck.format, 'standard')
    assert.deepEqual(validate(deck), [])
  }
  const steps = rows.filter(row => row.type === 'step')
  assert.ok(end.type === 'end' && end.truncated && !end.winner && end.step === steps.length)
  if (tensors) {
    assert.equal(header.tensorProfile, 'manual-compact-5')
    assert.ok(steps.every(s => s.tensor?.length))
  }
  const start = steps[stats.activations[0]], last = steps[stats.movement]
  assert.deepEqual(stats.activations.map(i => picked(steps[i]).id), plan.heap
    ? ['simulchip', 'self_modifying_code'] : ['self_modifying_code'])
  const paid = steps.slice(start.step, stats.broken)
  assert.ok(paid.every(s => s.view.run?.phase === 'encounter-ice'))
  assert.deepEqual(paid.map(picked).filter(a => a.kind === 'select').map(a => [a.pickPurpose, a.id]), [
    ...(plan.heap ? [['trash', 'self_modifying_code'], ['install', 'self_modifying_code']] : []),
    ['install', 'tremolo'],
  ])
  assert.equal(picked(steps[stats.broken]).dynamic, 'auto-pump-and-break')
  assert.equal(last.view.run?.phase, 'movement')
  assert.equal(last.view.runner.hand.length - start.view.runner.hand.length, Number(plan.draw === 'yes'))
  assert.equal(paid.filter(s => picked(s).answer !== undefined).length, Number(!!plan.draw))
  return { stats, start, last, steps }
}

test('Both install orders resolve LilyPAD exactly once and spend the fourth counter at the chosen time', () => {
  const openings = new Map<string, number[]>()
  for (const plan of scenarios.filter(p => p.first)) {
    const { stats, steps, last } = exercise(plan, !openings.size)
    const prefix = steps.slice(0, stats.order).map(s => s.choice)
    if (openings.has(plan.name)) assert.deepEqual(prefix, openings.get(plan.name))
    else openings.set(plan.name, prefix)
    const order = steps[stats.order], draw = steps[stats.drawStep]
    assert.equal(testing(order)?.counters?.power, 3)
    assert.equal(picked(order).trigger, 'install')
    assert.equal(picked(order).id, plan.first === 'lilypad' ? 'lilypad' : 'environmental_testing')
    assert.equal(picked(draw).answer, plan.draw === 'yes')
    assert.equal(draw.view.runner.credits - order.view.runner.credits, plan.first === 'environment' ? 9 : 0)
    assert.equal(testing(last), undefined)
    assert.equal(last.view.runner.credits, 9)
  }
  assert.equal(openings.size, 2)
})

test('Isolated listeners distinguish a three-counter install from the second paid program earning the payout', () => {
  for (const plan of scenarios.filter(p => !p.first)) {
    const { stats, start, last } = exercise(plan)
    assert.equal(stats.order, -1)
    assert.equal(start.view.runner.credits, 8)
    assert.equal(last.view.runner.credits, plan.heap && plan.environment ? 9 : 0)
    assert.equal(testing(last)?.counters?.power, !plan.heap && plan.environment ? 3 : undefined)
  }
})
