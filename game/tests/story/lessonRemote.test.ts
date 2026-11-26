import test from 'node:test'
import assert from 'node:assert/strict'
import { choose, recommend, type Memory } from '../../ai.ts'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { runnerGame } from '../../story/lessonRemote.ts'

test('The full Runner lesson leaves two clicks for a safe, affordable attack on a concealed agenda', () => {
  const game = new Match(runnerGame.seed, decks['starter-corp'], decks['starter-runner'])
  const memory: Memory = {}
  const decide = () => game.project(game.project('runner').decision)
  for (const [i, step] of runnerGame.steps.entries()) {
    const v = decide()
    const action = step.pick(v)
    assert.ok(action, 'Missing step ' + i + ' at ' + v.phase)
    if (v.side === 'runner') assert.ok(step.text && step.title)
    else assert.equal(step.text, undefined)
    if (v.phase === 'access') {
      assert.equal(v.runner.clicks, 0)
      assert.equal(v.runner.credits, 3)
      assert.equal(v.focus?.id, 'nico_campaign')
      const renamed = { ...v, prompt: '', actions: v.actions.map(a => ({ ...a, label: '' })) }
      assert.equal(step.pick(renamed)?.key, action.key)
      assert.equal(recommend(renamed)?.action.key, action.key)
    }
    game.apply(v.side, action.key)
  }
  const v = decide()
  assert.equal(v.turn, 2)
  assert.equal(v.side, 'runner')
  assert.equal(v.mission, undefined)
  assert.equal(v.winner, undefined)
  assert.equal(v.runner.hand.length, 2)
  assert.equal(v.runner.credits, 3)
  assert.equal(v.runner.clicks, 2)
  const s = v.servers.find((t) => t.id === 'remote1')!
  assert.equal(s.root[0].id, undefined)
  assert.equal(s.root[0].counters?.advancement, 1)
  assert.equal(s.ice[0].id, 'palisade')
  assert.equal(v.servers.find((t) => t.id === 'rd')!.ice.length, 0)
  assert.ok(v.corp.discard.some((f) => f.id === 'nico_campaign'))
  for (const kind of ['draw', 'run', 'dynamic-ability', 'continue', 'choice']) {
    let here = decide()
    if (here.side === 'corp') {
      game.apply(here.side, choose(here, 'easy', memory))
      here = decide()
    }
    const a = here.actions.find(
      (t) =>
        t.kind === kind &&
        (kind !== 'run' || t.server === s.id) &&
        (kind !== 'choice' || t.label.startsWith('Steal')),
    )
    assert.ok(a, 'Missing ' + kind)
    game.apply('runner', a.key)
  }
  const after = game.project('runner')
  assert.equal(after.runner.hand.length, 3)
  assert.equal(after.runner.credits, 0)
  assert.equal(after.runner.points, 2)
  assert.equal(after.runner.goal, 6)
  assert.equal(after.winner, undefined)
})
