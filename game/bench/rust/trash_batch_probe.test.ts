import assert from 'node:assert/strict'
import test from 'node:test'
import { probe } from './trash_batch_probe.ts'

test('one batch retains the removed upgrade for both receipts, disclosing only public subjects', () => {
  for (const effect of ['chain', 'facedown'] as const) {
    const rows = probe({ effect, last: true }).filter(r => r.type === 'step')
    const first = rows.find(r => r.actions[0]?.trigger === 'trash')!
    const yakov = first.actions.filter(a => a.id === 'yakov_erikovich_avdakov')
    assert.equal(first.side, 'corp')
    assert.deepEqual(yakov.map(a => [a.card, a.triggerSubject]), [
      ['corp.discard.2', effect === 'chain' ? 'corp.discard.1' : undefined],
      ['corp.discard.2', 'corp.discard.2'],
    ])
    assert.equal(rows.at(-1)!.state.corp.credits, first.state.corp.credits + 4)
    assert.equal(first.state.runner.hand.length - rows.at(-1)!.state.runner.hand.length, effect === 'chain' ? 2 : 0)
  }
})

test('Runner orders before the Corp, and only a Hostile outside the blanked root can flatline', () => {
  for (const effect of ['blank', 'lethal'] as const) {
    const rows = probe({ effect, last: true })
    const orders = rows.filter(r => r.type === 'step').filter(r => r.actions[0]?.trigger === 'trash')
    assert.deepEqual(orders.map(r => r.side), effect === 'blank' ? ['runner'] : ['runner', 'corp'])
    assert.deepEqual(orders[0].actions.map(a => a.id), ['solidarity_badge', 'cacophony'])
    assert.ok(orders.every(r => r.view.run?.phase === 'success'))
    const end = rows.at(-1)!
    assert.ok(end.type === 'end')
    assert.equal(end.winner, effect === 'lethal' ? 'corp' : null)
  }
})

test('run-end waits for damage and Steelskin before the remaining trash reaction completes', () => {
  for (const last of [false, true]) {
    const rows = probe({ effect: 'charm', last }).filter(r => r.type === 'step')
    const prompt = rows.find(r => r.view.focus && 'id' in r.view.focus && r.view.focus.id === 'steelskin_scarring')!
    assert.equal(prompt.view.run?.phase, 'run-end')
    assert.equal(prompt.actions[prompt.choice].answer, last)
    const next = rows[prompt.step + 1]
    assert.equal(next.view.run, undefined)
    assert.equal(next.state.runner.hand.length - prompt.state.runner.hand.length, last ? 2 : 0)
  }
})
