import assert from 'node:assert/strict'
import test from 'node:test'
import { english } from '../../engine/messages.ts'
import { projectStep } from '../../ui/table/logHistory.ts'
import { appendRecap, type RecapEntry } from '../../ui/table/recapEntries.ts'
import { add, fixture, install, live, start, step } from '../rulings/corpRulingsHelpers.ts'

test('A linked payout keeps two prior actions and nets only a verified pool payment', () => {
  const g = fixture(true)
  const hedge = add(g, 'hedge_fund')
  start(g)
  let before = g.project('runner')
  let history: RecapEntry[] = []
  for (const action of ['credit', 'draw']) {
    step(g, action)
    const view = g.project('runner')
    const { batch, incoming } = projectStep(before, view, 1, 'live')
    history = appendRecap(history, incoming!, batch)
    before = view
  }
  step(g, 'play', hedge)
  const { incoming, batch } = projectStep(before, g.project('runner'), 3, 'live')
  const result = appendRecap(history, incoming!, batch)
  assert.deepEqual(result.map(r => r.entry.raw), ['corp gains 1 credit', 'corp draws 1 card', 'corp plays Hedge Fund'])
  const [credit, draw, play] = result
  assert.equal(credit.gained, 1)
  assert.equal(draw.drawn, 1)
  assert.equal(english(play.played!), 'Hedge Fund')
  assert.deepEqual([play.entry.clickCost, play.paid, play.gained, play.net], [1, 5, 9, 4])
  assert.equal(play.payout?.raw, 'corp gains 9 credits · Hedge Fund')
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
  const g = fixture(true)
  install(g, 'whitespace', 'rd')
  const card = add(g, 'ping')
  start(g)
  const before = g.frame()
  g.apply('corp', before.corp.actions.find(a => a.card === card.uid && a.server === 'rd')!.key)
  const pending = g.frame()
  assert.equal(projectStep(before.runner, pending.runner, 1, 'live').incoming, undefined)
  g.apply('corp', pending.corp.actions.find(a => a.mode === 'decline')!.key)
  const { incoming, batch } = projectStep(pending.runner, g.project('runner'), 2, 'live')
  const [item] = appendRecap([], incoming!, batch)
  assert.deepEqual([english(item.server!), item.paid, item.entry.clickCost], ['R&D', 1, 1])
  assert.doesNotMatch(JSON.stringify(item), /ping/i)
})

test('Repeated basic draws need consecutive matching click receipts in the same turn', () => {
  const g = fixture()
  start(g)
  const startView = g.project('runner')
  step(g, 'draw')
  const before = g.project('runner')
  const one = projectStep(startView, before, 1, 'live')
  const first = appendRecap([], one.incoming!, one.batch)
  step(g, 'draw')
  const { incoming, batch } = projectStep(before, g.project('runner'), 2, 'live')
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
  const g = fixture(true)
  live(g, 'nico_campaign')
  live(g, 'nico_campaign')
  step(g, 'keep')
  const before = g.project('runner')
  step(g, 'keep')
  const { batch, incoming } = projectStep(before, g.project('runner'), 2, 'live')
  const [first, second, draw] = appendRecap([], incoming!, batch)
  assert.equal(first.entry.raw, second.entry.raw)
  assert.notEqual(first.entry.action?.key, second.entry.action?.key)
  assert.deepEqual([first.gained, second.gained, draw.drawn, draw.entry.clickCost], [3, 3, 1, undefined])
})

test('A split full break keeps its whole cost separate from the later refund', () => {
  const g = fixture(true)
  g.active = 'runner'
  live(g, 'karuna', 'hq')
  install(g, 'bukhgalter')
  install(g, 'cezve')
  start(g)
  const startView = g.project('corp')
  g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
  const before = g.frame()
  const run = projectStep(startView, before.corp, 1, 'live')
  const first = appendRecap([], run.incoming!, run.batch)
  assert.equal(english(first[0].server!), 'HQ')
  g.apply('runner', before.runner.actions.find(a => a.dynamic === 'auto-pump-and-break')!.key)
  const after = g.project('corp')
  const { incoming, batch } = projectStep(before.corp, after, 2, 'live')
  const result = appendRecap(first, incoming!, batch)
  assert.deepEqual(result.map(r => r.entry.raw), [
    'Encounter Karunā', 'Bukhgalter fully breaks Karunā · 4₡', 'runner gains 2 credits · Bukhgalter',
  ])
  assert.deepEqual([result[1].fullBreak, result[1].paid, result[2].gained, result[2].refund], [true, 4, 2, true])
  assert.equal(english(result[0].encounter!), 'Karunā')
  assert.ok(result.every(r => r.net === undefined))
  assert.equal(after.runner.credits, before.corp.runner.credits)
})
