import { examples } from './examples.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { english } from '../../engine/messages.ts'
import { projectStep } from '../../ui/table/logHistory.ts'
import { appendRecap, type RecapEntry } from '../../ui/table/recapEntries.ts'

const samples = examples('recapEntries')

test('A linked payout keeps two prior actions and nets only a verified pool payment', () => {
  let before = samples.view('linked-payout-keeps-two-prior/before')
  let history: RecapEntry[] = []
  for (const i of [0, 1]) {
    const view = samples.view('linked-payout-keeps-two-prior/prior', i)
    const { batch, incoming } = projectStep(before, view, i + 1, 'live')
    history = appendRecap(history, incoming!, batch)
    before = view
  }
  const { incoming, batch } = projectStep(before, samples.view('linked-payout-keeps-two-prior/runner'), 3, 'live')
  const result = appendRecap(history, incoming!, batch)
  assert.deepEqual(result.map(r => r.entry.raw), ['Corp gains 1 credit', 'Corp draws 1 card', 'Corp plays Hedge Fund'])
  const [credit, draw, play] = result
  assert.equal(credit.gained, 1)
  assert.equal(draw.drawn, 1)
  assert.equal(english(play.played!), 'Hedge Fund')
  assert.deepEqual([play.entry.clickCost, play.paid, play.gained, play.net], [1, 5, 9, 4])
  assert.equal(play.payout?.raw, 'Corp gains 9 credits · Hedge Fund')
  assert.equal(history.length, 2)

  const [first, gain] = incoming!
  assert.equal(gain.cause?.kind, 'card')
  const unrelated = { ...gain, cause: { ...gain.cause, playEvent: 'different-play' } }
  assert.equal(appendRecap([], [first, unrelated], batch).length, 2)
  const triggered = { ...gain, action: { ...gain.action!, key: 'separate-activation' } }
  assert.equal(appendRecap([], [first, triggered], batch).length, 2)
  assert.equal(appendRecap([], incoming!, { ...batch, rows: [] }).length, 2)
  const bank = structuredClone(batch)
  bank.rows[0].deltas[0].kind = 'storedCredits'
  const funded = appendRecap([], incoming!, bank)
  assert.equal(funded.length, 1)
  assert.deepEqual([funded[0].paid, funded[0].gained, funded[0].net], [5, 9, undefined])
})

test('An install through a payment choice exposes its server and fee but no private card', () => {
  const before = samples.frame('install-through-payment-choice-exposes/before')
  const pending = samples.frame('install-through-payment-choice-exposes/pending')
  assert.equal(projectStep(before.runner, pending.runner, 1, 'live').incoming, undefined)
  const { incoming, batch } = projectStep(pending.runner, samples.view('install-through-payment-choice-exposes/runner'), 2, 'live')
  const [item] = appendRecap([], incoming!, batch)
  assert.deepEqual([english(item.server!), item.paid, item.entry.clickCost], ['R&D', 1, 1])
  assert.doesNotMatch(JSON.stringify(item), /ping/i)
})

test('Repeated basic draws need consecutive matching click receipts in the same turn', () => {
  const startView = samples.view('repeated-basic-draws-need-consecutive/startView')
  const before = samples.view('repeated-basic-draws-need-consecutive/before')
  const one = projectStep(startView, before, 1, 'live')
  const first = appendRecap([], one.incoming!, one.batch)
  const { incoming, batch } = projectStep(before, samples.view('repeated-basic-draws-need-consecutive/runner'), 2, 'live')
  const both = appendRecap(first, incoming!, batch)
  assert.deepEqual(both.map(r => [r.drawn, r.count, r.entry.clickCost]), [[1, 2, 1]])
  assert.equal(first[0].count, 1)
  const [next] = incoming!
  for (const changed of [{ ...next, clickCost: undefined }, { ...next, at: next.at + 1 }])
    assert.equal(appendRecap(first, [changed], batch).length, 2)
  assert.equal(appendRecap(first, incoming!, { ...batch, turn: batch.turn + 1 }).length, 2)
  assert.deepEqual(appendRecap(first, [], batch), [])
})

test('Identical payouts from two installed copies remain distinct before the free draw', () => {
  const before = samples.view('identical-payouts-from-two-installed/before')
  const { batch, incoming } = projectStep(before, samples.view('identical-payouts-from-two-installed/runner'), 2, 'live')
  const [first, second, draw] = appendRecap([], incoming!, batch)
  assert.equal(first.entry.raw, second.entry.raw)
  assert.notEqual(first.entry.action?.key, second.entry.action?.key)
  assert.deepEqual([first.gained, second.gained, draw.drawn, draw.entry.clickCost], [3, 3, 1, undefined])
})

test('A split full break keeps its whole cost separate from the later refund', () => {
  const startView = samples.view('split-full-break-keeps-its/startView')
  const before = samples.frame('split-full-break-keeps-its/before')
  const run = projectStep(startView, before.corp, 1, 'live')
  const first = appendRecap([], run.incoming!, run.batch)
  assert.equal(english(first[0].server!), 'HQ')
  const after = samples.view('split-full-break-keeps-its/after')
  const { incoming, batch } = projectStep(before.corp, after, 2, 'live')
  const result = appendRecap(first, incoming!, batch)
  assert.deepEqual(result.map(r => r.entry.raw), [
    'Encounter Karunā', 'Bukhgalter fully breaks Karunā · 4₡', 'Runner gains 2 credits · Bukhgalter',
  ])
  assert.deepEqual([result[1].fullBreak, result[1].paid, result[2].gained, result[2].refund], [true, 4, 2, true])
  assert.equal(english(result[0].encounter!), 'Karunā')
  assert.ok(result.every(r => r.net === undefined))
  assert.equal(after.runner.credits, before.corp.runner.credits)
})
