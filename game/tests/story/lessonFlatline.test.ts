import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { library } from '../../lists.ts'
import { getChapter } from '../../story/index.ts'
import { corpFlatline } from '../../story/lessonFlatline.ts'

function play(grip: 3 | 4, draw = false, strikeNow = false) {
  const chapter = getChapter(7)
  const g = new Match(corpFlatline.seed, library[chapter.deck], library[chapter.enemyDeck])

  for (const step of corpFlatline.steps) {
    const v = g.project(g.actingSeat)
    assert.ok(!v.winner)
    const actions = v.actions.map(a => ({ ...a, label: '' })).reverse()
    const expected = step.pick({ ...v, prompt: undefined, actions })
    assert.ok(expected, 'Missing guided action during ' + v.phase)
    assert.equal(!!step.title, v.side === 'corp')

    const alternate = (draw && expected.mode === 'gain') || (strikeNow && expected.kind === 'trash-resource')
    // Taking a basic credit instead of playing Sure Gamble saves one card.
    const saveCard = grip === 4 && expected.id === 'sure_gamble'
    const a = alternate ? actions.find(a => step.alternatives?.(a, v))
      : saveCard ? actions.find(a => a.kind === 'credit') : expected
    assert.ok(a)
    g.apply(v.side, a.key)
    const after = g.project('corp')
    if (a.kind === 'rez') {
      assert.equal(after.runner.clicks, 0)
      assert.equal(after.runner.tags, 1)
      assert.equal(after.runner.hand.length, grip)
      assert.ok(after.runner.hand.every(f => !f.id))
    } else if (a.kind === 'trash-resource') {
      assert.equal(after.corp.clicks, v.corp.clicks - 1)
      assert.equal(after.corp.credits, v.corp.credits - 2)
      assert.equal(after.runner.tags, 1, 'Trashing a resource does not consume the tag')
      assert.ok(after.runner.discard.some(f => f.id === 'telework_contract'))
      assert.ok(!after.rig.some(f => f.id === 'telework_contract'))
    } else if (a.id === 'end_of_the_line') {
      assert.equal(after.corp.credits, v.corp.credits - 3)
      assert.equal(after.runner.tags, 0, 'End of the Line removes a tag as a cost')
      if (after.winner) break
    }
  }
  return g.project('corp')
}

test('The Corp lesson trashes an installed resource and flatlines a three-card grip', () => {
  const v = play(3)
  assert.equal(v.winner, 'corp')
  assert.equal(v.winCondition, 'flatline')
  assert.equal(v.reason, 'Flatline')
  assert.deepEqual(v.flatline, {
    kind: 'damage', source: 'end_of_the_line', type: 'meat', amount: 4, grip: 3, tags: 0,
  })
})

test('Either Reality Plus reward funds the attack, with or without trashing the resource', () => {
  for (const draw of [false, true]) {
    for (const strikeNow of [false, true]) {
      const v = play(3, draw, strikeNow)
      assert.equal(v.winCondition, 'flatline')
      assert.equal(v.corp.credits, (draw ? 7 : 9) - 3 - (strikeNow ? 0 : 2))
      assert.equal(v.rig.some(f => f.id === 'telework_contract'), strikeNow)
    }
  }
})

test('Keeping a fourth card lets the Runner survive the same attack with an empty grip', () => {
  const v = play(4)
  assert.equal(v.runner.hand.length, 0)
  assert.ok(!v.winner)
  assert.ok(!v.flatline)
})
