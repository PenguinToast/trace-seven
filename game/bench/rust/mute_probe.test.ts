import assert from 'node:assert/strict'
import test from 'node:test'
import { probe } from './mute_probe.ts'

test('Klevetnik suspends paid and click abilities through the following Corp turn', () => {
  for (const id of ['no_free_lunch', 'the_artist']) {
    const steps = probe(id).filter(r => r.type === 'step')
    const mute = steps.find(r => r.side === 'corp' && r.actions[r.choice].kind === 'select' && r.actions[r.choice].id === id)!
    assert.equal(steps[mute.step + 1].view.runner.credits, mute.view.runner.credits + 2)
    const modes = (rows: typeof steps) => rows.flatMap(r =>
      r.actions.filter(a => a.kind === 'ability' && a.id === id).map(a => a.abilityMode))
    const expected = id === 'the_artist' ? ['gain', 'install'] : ['gain']
    assert.deepEqual([...new Set(modes(steps.slice(0, mute.step)))], expected)
    const resume = steps.find(r => r.view.turn === 2 && r.view.active === 'runner')!
    const blank = steps.slice(mute.step + 1, resume.step)
    assert.ok(blank.some(r => r.side === 'runner' && r.view.active === 'corp'))
    assert.deepEqual(modes(blank), [])
    assert.deepEqual([...new Set(modes(steps.slice(resume.step)))], expected)
  }
})

test('The Corp discard preview ignores a muted action-end listener only until it recovers', () => {
  const previews = probe('cacophony').filter(r => r.type === 'step')
    .filter(r => r.side === 'corp' && r.actions[r.choice].kind === 'end-turn' && r.view.turn >= 2)
  assert.deepEqual(previews.map(r => r.view.corp.hand.length - r.view.corp.handSize), [1, 1])
  assert.deepEqual(previews.map(r => r.actions[r.choice].discardCount), [1, undefined])
})
