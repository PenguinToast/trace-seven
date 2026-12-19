import assert from 'node:assert/strict'
import test from 'node:test'
import { english } from '../../engine/messages.ts'
import { packBoard, playbackWriter, restorePlayback } from '../../engine/playback.ts'
import { playedMove } from '../../engine/playbackMove.ts'
import { quotedPayment } from '../../ui/table/breakPayment.ts'
import { summarizeChanges } from '../../ui/table/changeSummary.ts'
import type { View } from '../../types.ts'
import { replayBreak } from '../../ui/table/replayBreak.ts'
import { fixture, install, live, start, step } from '../rulings/corpRulingsHelpers.ts'

function encounter(ice: string, id: string, counter?: 'virus' | 'power') {
  const g = fixture()
  g.active = 'runner'
  live(g, ice, 'hq')
  const p = install(g, id)
  if (counter) p.counters[counter] = 3
  if (id === 'matryoshka') g.host(p, install(g, id))
  start(g)
  const run = (server: string) => g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === server)!.key)
  run('archives')
  step(g, 'continue')
  run('hq')
  return g
}

function recorded(g: ReturnType<typeof encounter>, subs?: number[]) {
  const before = g.project('runner')
  const a = before.actions.find(a => subs ? a.breakQuote && (!a.breakQuote.exact || a.breakQuote.exact === subs.length) :
    a.dynamic === 'auto-pump-and-break')!
  const plan = subs && { breakPlan: { ice: before.run!.ice!, subs } }
  const w = playbackWriter({ version: 'prior', perspective: 'runner', branch: 0 })
  w.append({ kind: 'opening' }, () => packBoard(before))
  const fact = playedMove(before, a.key, plan)
  g.apply('runner', a.key, plan)
  w.append(fact, () => packBoard(g.project('runner')))
  const { views, moves } = restorePlayback(w.tape)
  const move = moves![1]
  assert(move.kind === 'break')
  return { move, before: views[0], after: views[1], quote: quotedPayment(a, subs?.length ?? 0) }
}

test('A saved Marjanah shortcut separates strength from the discounted break using its actual debits', () => {
  const { before, after, move, quote } = recorded(encounter('palisade', 'marjanah'))
  assert.equal(move.credits, 2)
  const receipt = replayBreak(move, before, after).receipt
  assert(receipt && 'payment' in receipt)
  assert.deepEqual(receipt.payment, { boost: 1, breaks: 1 })
  assert.deepEqual(receipt.payment, quote)
  // An older tape, an interrupted payment, or a quote for a different
  // copy or set of subroutines can't establish that cost breakdown.
  assert.equal(replayBreak(move, before, { ...after, resources: undefined }).receipt, undefined)
  assert.equal(replayBreak(move, before, { ...after, events: after.events!.slice(0, -1) }).receipt, undefined)
  assert.equal(replayBreak({ ...move, credits: 3 }, before, after).receipt, undefined)
  assert.equal(replayBreak({ ...move, breaker: { id: 'marjanah', uid: 'other' } }, before, after).receipt, undefined)
  assert.equal(replayBreak({ ...move, subroutines: [1] }, before, after).receipt, undefined)
  assert.doesNotMatch(english(replayBreak({ ...move, breaker: { hidden: true } }, before, after).message), /Marjanah/)
  assert.equal(replayBreak(move, after, after).receipt, undefined)
})

test('Break payments follow the same event through replay and motion, even without a caption', () => {
  const silent = (view: View): View => ({
    ...view, log: [], logCount: undefined, logMessages: undefined,
    events: view.events!.map(e => ({ ...e, at: 0, offset: undefined })),
    resources: view.resources?.map(d => ({ ...d, owner: undefined, fundingAt: undefined })),
    boardReceipts: view.boardReceipts?.map(d => ({ ...d, at: 0 })),
  })
  for (const { before, after, move } of [
    recorded(encounter('palisade', 'marjanah')),
    recorded(encounter('karuna', 'revolver', 'power'), [0, 1]),
  ]) {
    const receipt = replayBreak(move, before, after).receipt
    assert(receipt && 'payment' in receipt)
    assert.deepEqual(replayBreak(move, silent(before), silent(after)).receipt, receipt)
    const costs = (a: View, b: View) => summarizeChanges(a, b).rows.flatMap(r => r.activations?.map(a => a.cost) ?? [])
    if (move.breaker && 'id' in move.breaker && move.breaker.id === 'marjanah')
      assert.deepEqual(costs(silent(before), silent(after)), [1, 1])
    // A matching caption cannot override an explicit link to a different effect.
    const wrong: View = { ...after, resources: after.resources!.map(d => ({
      ...d, cause: { kind: 'event', event: 1 },
    })) }
    assert.equal(replayBreak(move, before, wrong).receipt, undefined)
  }
})

test('Matryoshka reports only a copy that actually flipped on the same host', () => {
  const { move, before, after } = recorded(encounter('whitespace', 'matryoshka'), [0, 1])
  assert.match(english(replayBreak(move, before, after).message), /2₡ · flip one copy/)
  assert.doesNotMatch(english(replayBreak(move, before, { ...after, rig: before.rig }).message), /flip/)
})

test('Selective breaks keep the selected rows and distinguish counters for strength from counters for breaking', () => {
  const hantu = recorded(encounter('karuna', 'hantu', 'virus'), [1])
  const a = replayBreak(hantu.move, hantu.before, hantu.after)
  assert(a.receipt && 'payment' in a.receipt)
  assert.equal(a.receipt.indices, '#2')
  assert.deepEqual(a.receipt.payment, { boost: { type: 'virus', count: 1 }, breaks: 1 })
  assert.deepEqual(a.receipt.payment, hantu.quote)
  assert.equal(replayBreak({ ...hantu.move, counterBoost: { type: 'virus', count: 2 } }, hantu.before, hantu.after).receipt, undefined)
  const revolver = recorded(encounter('karuna', 'revolver', 'power'), [0, 1])
  const b = replayBreak(revolver.move, revolver.before, revolver.after)
  assert(b.receipt && 'payment' in b.receipt)
  assert.deepEqual(b.receipt.payment, { boost: 2, breaks: { type: 'power', count: 2 } })
  assert.deepEqual(b.receipt.payment, revolver.quote)
  assert.equal(replayBreak(revolver.move, revolver.before, { ...revolver.after, boardReceipts: [] }).receipt, undefined)
})

test('Selected-row recordings recover a trash or extra counter cost from the same breaker', () => {
  const g = encounter('pharos', 'lobisomem', 'power')
  for (let i = 0; i < 2; i++) g.apply('runner', g.project('runner').actions.find(a => a.dynamic === 'pump')!.key)
  const a = recorded(g, [1, 2])
  assert.match(english(replayBreak(a.move, a.before, a.after).message), /2₡ · 1 power counter/)
  const b = recorded(encounter('pharos', 'boomerang'), [1, 2])
  assert.match(english(replayBreak(b.move, b.before, b.after).message), /#2–3 · Trash$/)
})
