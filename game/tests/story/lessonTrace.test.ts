import test from 'node:test'
import assert from 'node:assert/strict'
import { validate } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { library } from '../../lists.ts'
import { getChapter } from '../../story/index.ts'
import { runnerTrace, traceOpponent } from '../../story/lessonTrace.ts'

test('The HQ lesson spends the run credit on Ping and clears both tags before the turn ends', () => {
  const chapter = getChapter(3)
  const enemy = traceOpponent(library[chapter.enemyDeck])
  assert.deepEqual(validate(enemy), [])
  const g = new Match(runnerTrace.seed, enemy, library[chapter.deck], chapter.mission)
  const tagChanges: number[] = []

  for (const step of runnerTrace.steps) {
    const v = g.project(g.actingSeat)
    assert.ok(!v.winner)
    const actions = v.actions.map(a => ({ ...a, label: '' })).reverse()
    const move = step.pick({ ...v, prompt: undefined, actions })
    assert.ok(move, 'Missing guided action during ' + v.phase)
    assert.equal(!!step.title, v.side === 'runner')

    g.apply(v.side, move.key)
    const after = g.project('runner')
    if (after.runner.tags !== v.runner.tags) tagChanges.push(after.runner.tags!)
    if (move.kind === 'run') {
      assert.equal(after.corp.badPub, 1)
      assert.equal(after.run?.credits, 1)
      assert.equal(after.runner.credits, 5)
    } else if (move.kind === 'dynamic-ability') {
      assert.equal(after.run?.credits, 0)
      assert.equal(after.runner.credits, 4)
      assert.equal(after.runner.tags, 1, 'Breaking Ping does not undo its on-rez tag')
    } else if (move.access === 'steal') {
      assert.equal(after.runner.scored[0].id, 'tomorrows_headline')
      assert.equal(after.runner.tags, 2)
      assert.equal(after.runner.clicks, 2)
    } else if (move.kind === 'remove-tag') {
      assert.equal(after.runner.clicks, v.runner.clicks - 1)
      assert.equal(after.runner.credits, v.runner.credits - 2)
    }
  }

  const result = g.project('runner')
  assert.deepEqual(tagChanges, [1, 2, 1, 0])
  assert.deepEqual(result.mission?.progress, [2, 1, 0])
  assert.equal(result.runner.credits, 1)
  assert.equal(result.winner, 'runner')
  assert.equal(result.reason, 'Mission complete')
})
