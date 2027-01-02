import { examples } from './examples.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import type { Snapshot } from '../../protocol.ts'
import { canBuffer, nextInspection, nextRepeat, repeatLimit, retargeted, spillsIntoAction } from '../../ui/table/repeatAction.ts'
import type { Side } from '../../types.ts'

const samples = examples('repeatAction')

const opening = { payout: 0, advance: 3, weaken: 6 }
function snapshots(scenario: keyof typeof opening, side: Side = 'corp') {
  return (revision: number): Snapshot => {
    const frame = samples.frame('snapshots/frame', opening[scenario] + revision - 1)
    // These recorded boards predate comparison keys. Give the fixture's
    // recurring actions stable, opaque comparisons for the browser test.
    for (const a of frame[side].actions) {
      if (a.kind === 'credit') a.repeatKey = 'C'.repeat(43)
      if (a.kind === 'advance' || a.id === 'leech' || a.id === 'regolith_mining_license')
        a.repeatKey = (a.card ?? '').padEnd(43, 'A')
    }
    return {
      brief: { id: 'table', revision, title: '', side, branch: 0, at: 1, shared: false, share: false, rematch: false },
      view: frame[side], undo: frame.reversible, step: revision, lastDecisionBy: side,
    }
  }
}

test('rapid payouts follow the same copy through changed move keys and stop when it empties', () => {
  const snap = snapshots('payout')
  const first = snap(1)
  const { view } = first
  const [mine, other] = view.servers.flatMap(s => s.root).filter(f => f.id === 'regolith_mining_license')
  const payout = view.actions.find(a => a.card === mine.uid)!
  assert.ok(canBuffer(view, payout))
  assert.ok(canBuffer(view, view.actions.find(a => a.kind === 'credit')!))
  for (const kind of ['rez', 'draw'])
    assert.ok(!canBuffer(view, view.actions.find(a => a.kind === kind)!))
  const second = snap(2)
  assert.equal(nextInspection(first, payout, second)?.counters?.credit, 3)
  for (const changed of [
    { ...second, step: first.step },
    { ...second, brief: { ...second.brief, branch: 1 } },
    { ...second, lastDecisionBy: 'runner' as const },
    { ...second, view: { ...second.view, prompt: 'Choose an ability' } },
  ]) assert.equal(nextInspection(first, payout, changed), undefined)
  const next = nextRepeat(first, payout, second)!
  assert.equal(next.card, mine.uid)
  assert.notEqual(next.key, payout.key)
  for (const changed of [
    { ...second, brief: { ...second.brief, branch: 1 } },
    { ...second, undo: false },
    { ...second, view: { ...second.view, phase: 'choice' } },
    { ...second, view: { ...second.view, actions: [{ ...next, creditCost: 1, repeatKey: 'P'.repeat(43) }] } },
    { ...second, view: { ...second.view, actions: [next, { ...next, key: 'another', secondary: true as const }] } },
  ]) assert.equal(nextRepeat(first, payout, changed), undefined)
  const third = snap(3)
  assert.ok(third.view.actions.some(a => a.card === other.uid))
  assert.equal(nextInspection(second, next, third), undefined) // This copy trashes itself.
  assert.equal(nextRepeat(second, next, third), undefined)
})

test('repeats require one new signed successor regardless of captions or menu order', () => {
  const snap = snapshots('payout')
  const first = snap(1), next = snap(2)
  const credit = first.view.actions.find(a => a.kind === 'credit')!
  const fresh = next.view.actions.find(a => a.kind === 'credit')!
  fresh.label += '.'
  next.view.actions.reverse()
  assert.equal(nextRepeat(first, credit, next), fresh)
  const duplicate = { ...fresh, key: 'another' }
  next.view.actions.unshift(duplicate)
  assert.equal(nextRepeat(first, credit, next), undefined)
  next.view.actions.reverse()
  assert.equal(nextRepeat(first, credit, next), undefined)
  next.view.actions.pop()
  const original = fresh.key
  fresh.key = credit.key
  assert.equal(nextRepeat(first, credit, next), undefined)
  fresh.key = original
  delete fresh.repeatKey
  assert.equal(nextRepeat(first, credit, next), undefined)
  delete credit.repeatKey
  assert.equal(nextRepeat(first, credit, next), undefined)
})

test('rapid advances stop when the card offers Score, even if overadvancement is still legal', () => {
  const snap = snapshots('advance')
  const first = snap(1)
  const card = first.view.servers.flatMap(s => s.root).find(f => f.id === 'offworld_office')!
  const advance = first.view.actions.find(a => a.card === card.uid && a.kind === 'advance')!
  assert.ok(canBuffer(first.view, advance))
  const second = snap(2)
  const next = nextRepeat(first, advance, second)!
  const third = snap(3)
  assert.deepEqual(third.view.actions.filter(a => a.card === card.uid).map(a => a.kind).sort(), ['advance', 'score'])
  assert.equal(nextRepeat(second, next, third), undefined)
})

test('paid repeats can spend counters without clicks but cannot switch to different ice', () => {
  const snap = snapshots('weaken', 'runner')
  const first = snap(1)
  const weaken = first.view.actions.find(a => a.id === 'leech')!
  assert.ok(canBuffer(first.view, weaken))
  assert.equal(repeatLimit(first.view, weaken), 2)
  const second = snap(2)
  const next = nextRepeat(first, weaken, second)!
  assert.equal(nextInspection(first, weaken, second)?.uid, weaken.card)
  assert.equal(repeatLimit(second.view, next), 1)
  const press = { x: 120, y: 70, at: 100, repeat: weaken }
  const follow = { x: 124, y: 72, at: 160 }
  assert.equal(spillsIntoAction(press, { ...follow, repeat: next }), false)
  assert.equal(spillsIntoAction(press, { ...follow, repeat: { ...next, card: 'other' } }), true)
  assert.equal(spillsIntoAction(press, follow), true)
  assert.equal(spillsIntoAction(press, { ...follow, at: 451 }), false)
  assert.equal(spillsIntoAction(press, { ...follow, y: 112 }), false)
  const down = { decision: '1', key: weaken.key, action: weaken }
  const click = { decision: '2', key: next.key, action: next }
  assert.equal(retargeted(down, click, next), false)
  assert.equal(retargeted(down, click), true)
  assert.equal(retargeted({ decision: '1' }, click, next), true)
  assert.equal(retargeted(down, { ...down, key: 'continue' }), true)
  const bound = next.repeatKey
  next.repeatKey = 'X'.repeat(43) // Same ice but another encounter.
  assert.equal(nextRepeat(first, weaken, second), undefined)
  assert.equal(retargeted(down, click, next), true)
  next.repeatKey = bound
  second.view.run!.ice = 'other'
  assert.equal(nextInspection(first, weaken, second), undefined)
  assert.equal(nextRepeat(first, weaken, second), undefined)
})

test('a rapid tap can deselect the same row but cannot pay or target a replacement', () => {
  const first = { x: 80, y: 50, at: 200, sub: 'ice:1' }
  const again = { x: 80, y: 50, at: 260 }
  assert.equal(spillsIntoAction(first, { ...again, sub: 'ice:1' }), false)
  assert.equal(spillsIntoAction(first, { ...again, sub: 'ice:2' }), true)
  assert.equal(spillsIntoAction(first, again), true)
  assert.equal(spillsIntoAction({ ...first, sub: undefined }, again), true)
})

test('rapid passes follow only fresh ordinary decisions in the same run', () => {
  const progress = { kind: 'pass' as const, scope: 'runner/R&D', decision: 'approach' }
  const pass = { x: 170, y: 260, at: 100, progress }
  const tap = { x: 168, y: 264, at: 150 }
  const next = { ...progress, decision: 'move' }
  assert.equal(spillsIntoAction(pass, { ...tap, progress: next }), false)
  assert.equal(spillsIntoAction(pass, { ...tap, progress }), true)
  assert.equal(spillsIntoAction(pass, { ...tap, progress: { ...next, scope: 'runner/HQ' } }), true)
  // A firing warning, combined shortcut, card ability or mandatory
  // answer can replace an ordinary pass, even before the next paint.
  assert.equal(spillsIntoAction(pass, { ...tap, progress: 'explicit' }), true)
  assert.equal(spillsIntoAction(pass, tap), true)
  assert.equal(spillsIntoAction({ ...pass, progress: 'explicit' }, { ...tap, progress: next }), true)
  assert.equal(spillsIntoAction(pass, { ...tap, y: 300 }), false)
  assert.equal(spillsIntoAction(pass, { ...tap, at: 450 }), false)
  // A gesture that started before the new decision cannot authorize it.
  const held = { decision: progress.decision, key: 'a', progress }
  assert.equal(retargeted(held, { ...held }), false)
  assert.equal(retargeted(held, { ...held, progress: 'explicit' }), true)
  assert.equal(retargeted(held, { ...held, decision: next.decision, progress: next }), true)
})

test('repeated Next can reveal another opponent step but cannot pass priority, resume Auto, or play a card', () => {
  const progress = { kind: 'next' as const, scope: 'runner', decision: '1' }
  const first = { x: 170, y: 260, at: 100, progress, bounds: { left: 30, right: 218, top: 238, bottom: 282 } }
  const tap = { x: 169, y: 265, at: 170 }
  const next = { ...progress, decision: '2' }
  assert.equal(spillsIntoAction(first, { ...tap, progress: next }), false)
  assert.equal(spillsIntoAction(first, { ...tap, progress }), true)
  assert.equal(spillsIntoAction(first, { ...tap, progress: { ...next, scope: 'corp' } }), true)
  assert.equal(spillsIntoAction(first, { ...tap, progress: { ...next, kind: 'pass' } }), true)
  assert.equal(spillsIntoAction(first, { ...tap, progress: 'explicit' }), true)
  assert.equal(spillsIntoAction(first, tap), true)
  assert.equal(spillsIntoAction(first, { ...tap, x: 200 }), true)
  assert.equal(spillsIntoAction(first, { ...tap, x: 200, progress: next }), false)
  assert.equal(spillsIntoAction(first, { ...tap, x: 230 }), false)
  const held = { key: 'next', decision: '1', progress }
  assert.equal(retargeted(held, { ...held, decision: '2', progress: next }), true)
  assert.equal(retargeted(held, { decision: '1', key: 'auto', progress: 'explicit' }), true)
})
