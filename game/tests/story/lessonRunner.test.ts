import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { library } from '../../lists.ts'
import { choose } from '../../ai.ts'
import { coach } from '../../story/coach.ts'
import { getChapter } from '../../story/index.ts'
import { runnerIntro, runnerTerms } from '../../story/lessonRunner.ts'
import type { Lesson } from '../../story/lessons.ts'

function learn(n: number, lesson: Lesson) {
  const c = getChapter(n)
  const game = new Match(lesson.seed, library[c.enemyDeck], library[c.deck], c.mission)
  for (const [i, step] of lesson.steps.entries()) {
    assert.ok(!game.winner)
    const v = game.project(game.project('runner').decision)
    // Guided play must still work when menu text and ordering change.
    const actions = v.actions.map(a => ({ ...a, label: '' })).reverse()
    const action = step.pick({ ...v, prompt: undefined, actions })
    assert.ok(action, `Missing guided action on step ${i} in ${v.phase}`)
    if (v.side === 'corp') {
      assert.equal(step.title, undefined)
      assert.equal(step.text, undefined)
    } else {
      assert.ok(step.title && step.text)
      // The free-play coach must recognize real installation options from hand.
      if (action.kind === 'play' && ['cleaver', 'unity', 'conduit'].includes(action.id!))
        assert.ok(
          coach(v, n)
            ?.toLowerCase()
            .includes('install ' + action.id),
        )
    }
    game.apply(v.side, action.key)
  }
  return game
}

test('The first guided run steals a real agenda, breaks Palisade and wins on the receipt', () => {
  const g = learn(1, runnerIntro)
  const v = g.project('runner')
  assert.equal(v.winner, 'runner')
  assert.equal(v.reason, 'Mission complete')
  assert.equal(v.runner.scored[0].id, 'offworld_office')
  assert.equal(v.runner.credits, 5)
  assert.deepEqual(v.mission?.progress, [2])
})

test('The R&D lesson hands over a playable second run and the coach budgets for the third', () => {
  const g = learn(2, runnerTerms)
  const v = g.project('runner')
  assert.equal(v.winner, undefined)
  assert.equal(v.phase, 'action')
  assert.equal(v.runner.clicks, 1)
  assert.equal(v.runner.credits, 2)
  assert.equal(v.rig.find((f) => f.id === 'conduit')?.counters?.virus, 1)
  assert.ok(v.log.includes('Runner runs R&D · Conduit'))
  assert.ok(v.log.includes('Conduit · +1 virus counter (1 total)'))
  assert.deepEqual(v.mission?.progress, [1, 0])
  const accesses = [0, 0]
  const memory = {}
  for (let i = 0; i < 60 && !g.winner; i++) {
    const d = g.project(g.project('runner').decision)
    if (d.side === 'corp') {
      g.apply('corp', choose(d, 'easy', memory))
      continue
    }
    if (d.phase === 'access') accesses[d.turn - 2]++
    const by = (kind: string) => d.actions.find((a) => a.kind === kind)
    const run = d.actions.find((a) => a.id === 'conduit' && a.kind === 'ability')
    if (run && d.runner.credits < 2) assert.match(coach(d, 2)!, /Gain 1 credit/)
    const a =
      by('dynamic-ability') ??
      by('continue') ??
      (d.runner.credits < 2 ? by('credit') : run) ??
      by('end-turn') ??
      d.actions.find((t) => t.answer === true) ??
      d.actions[0]
    g.apply('runner', a.key)
  }
  assert.deepEqual(accesses, [2, 3])
  assert.equal(g.turn, 3)
  assert.equal(g.reason, 'Mission complete')
  assert.equal(g.runner.scored[0].id, 'offworld_office')
})
