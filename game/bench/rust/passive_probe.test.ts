import assert from 'node:assert/strict'
import test from 'node:test'
import { probe } from './passive_probe.ts'

test('Clearing a tag postpones scoring under the once-per-turn Double discount', () => {
  const tagged = probe(false), cleared = probe(true)
  const split = cleared.findIndex(r => r.type === 'step' && r.actions[r.choice].kind === 'remove-tag')
  assert.ok(split > 0)
  assert.deepEqual(tagged.slice(0, split), cleared.slice(0, split))
  for (const rows of [tagged, cleared]) {
    const steps = rows.filter(r => r.type === 'step')
    const required = rows === tagged ? 3 : 4
    const observedTags = new Set<number>()
    for (const { view, side } of steps) {
      const root = view.servers.find(s => s.id === 'remote2')?.root[0]
      if (!root) continue
      // Actions and board observations use the seat projection. The threshold
      // follows the current number of tags only for the Corp.
      assert.ok('id' in root && 'advancement' in root)
      assert.equal(root.id, side === 'corp' ? 'freedom_of_information' : null)
      assert.equal(root.advancement, side === 'corp' ? 4 - view.runner.tags : undefined)
      if (side === 'corp') observedTags.add(view.runner.tags)
    }
    assert.deepEqual([...observedTags], [0, 1])

    const beforeRez = steps.find(r => r.actions[r.choice].id === 'synchrocyclotron')!
    assert.deepEqual(beforeRez.actions.filter(a => a.id === 'touch_ups').map(a => a.clickCost), [2, 2])
    const doubles = steps.filter(r => r.actions[r.choice].id === 'touch_ups')
    assert.deepEqual(doubles.map(r => r.view.turn), rows === tagged ? [2] : [2, 3])
    for (const r of doubles) {
      const after = steps[r.step + 1]
      assert.equal(after.view.corp.clicks, r.view.corp.clicks - 1)
      assert.equal(after.view.corp.credits, r.view.corp.credits - 2)
    }
    const advance = steps.find(r => r.actions[r.choice].kind === 'advance')!
    assert.equal(advance.view.corp.clicks, 1)
    assert.ok(advance.view.corp.hand.includes('touch_ups') && advance.view.corp.credits >= 2)
    assert.ok(!advance.actions.some(a => a.id === 'touch_ups'))
    const window = steps[advance.step + 1]
    const root = window.view.servers.find(s => s.id === 'remote2')!.root[0]
    assert.ok('counters' in root && 'advancement' in root)
    assert.deepEqual(root.counters, { advancement: 3 })
    assert.equal(root.advancement, required)
    assert.equal(window.actions.some(a => a.kind === 'score'), rows === tagged)
    const score = steps.at(-2)!
    assert.equal(score.actions[score.choice].kind, 'score')
    const end = rows.at(-1)!
    assert.ok(end.type === 'end' && end.truncated)
    assert.deepEqual(end.state.corp.scored, ['freedom_of_information'])
    assert.equal(end.state.corp.points, 2)
  }
})
