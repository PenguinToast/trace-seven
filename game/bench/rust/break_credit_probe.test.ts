import assert from 'node:assert/strict'
import test from 'node:test'
import { probe } from './break_credit_probe.ts'

test('Boomerang commits all targets before the first weak break pays and GameNET collects', () => {
  for (const bank of [false, true]) {
    const single = probe(bank, false), double = probe(bank, true)
    // Identical shuffles, policy inputs and choices up to the Done option.
    assert.deepEqual(single.slice(0, -3), double.slice(0, -3))
    for (const rows of [single, double]) {
      const [start, first, second, after, end] = rows.slice(-5)
      assert.ok(start.type === 'step' && first.type === 'step' && second.type === 'step' &&
        after.type === 'step' && end.type === 'end' && end.truncated)
      assert.equal(start.actions[start.choice].id, 'boomerang')
      assert.equal(first.actions[first.choice].subIndex, 0)
      assert.equal(second.actions[second.choice].mode === 'done', rows === single)
      assert.deepEqual(first.view.runner.discard, ['boomerang'])
      assert.equal(second.view.runner.credits, Number(bank))
      assert.equal(second.view.corp.credits, start.view.corp.credits)
      assert.equal(after.phase, 'encounter-ice')
      assert.ok(after.tensor?.length)
      // The Runner gets one credit first. Each printed subroutine broken
      // causes a separate loss, and only a positive loss pays GameNET.
      const paid = Math.min(rows === single ? 1 : 2, 1 + Number(bank))
      assert.equal(after.view.corp.credits, start.view.corp.credits + paid)
      assert.equal(after.view.runner.credits, 1 + Number(bank) - paid)
    }
  }
})
