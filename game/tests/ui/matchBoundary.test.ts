import assert from 'node:assert/strict'
import test from 'node:test'
import { planHeist, nextHeist, starterSignature } from '../../heist/model.ts'
import { campaignId } from '../../protocol.ts'
import { boundaryStyle } from '../../ui/table/boundaryPolicy.ts'

test('A lost raid can continue the heist, but a flatline or concession goes directly to the finale', () => {
  const first = planHeist(starterSignature, 1, 1, 'warehouse')
  const second = nextHeist(first)
  const third = nextHeist(second)
  const finale = nextHeist(third)
  for (const heist of [first, second, third]) {
    assert.equal(boundaryStyle({ heist }, 'opening'), 'handshake')
    assert.equal(boundaryStyle({ heist, winner: 'runner', reason: 'Job complete' }, 'result'), 'handshake')
    assert.equal(boundaryStyle({ heist, winner: 'corp', reason: 'Agenda points' }, 'result'), 'handshake')
    for (const reason of ['Flatline', 'Concession']) {
      assert.equal(boundaryStyle({ heist, winner: 'corp', reason }, 'result'), 'crosscut')
    }
  }
  assert.equal(finale.job, 'hq')
  assert.equal(boundaryStyle({ heist: finale }, 'opening'), 'crosscut')
  assert.equal(boundaryStyle({ heist: finale, winner: 'runner', reason: 'Agenda points' }, 'result'), 'crosscut')
})

test('Full-game campaign chapters still use story results. Lessons and puzzles keep their own flow', () => {
  const chapter = { chapter: 4, campaign: campaignId }
  for (const moment of ['opening', 'result'] as const) {
    assert.equal(boundaryStyle(chapter, moment), 'crosscut')
    assert.equal(boundaryStyle({ ...chapter, runId: 'lessons' }, moment), undefined)
    assert.equal(boundaryStyle({ puzzle: 'run' }, moment), undefined)
  }
  assert.equal(boundaryStyle({}, 'opening'), 'crosscut')
  assert.equal(boundaryStyle({}, 'result'), 'handshake')
  // A legacy story has no matching artwork and must never show the safehouse.
  assert.equal(boundaryStyle({ chapter: 4, campaign: 'retired' }, 'result'), 'handshake')
})
