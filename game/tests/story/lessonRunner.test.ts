import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { library } from '../../lists.ts'
import { choose } from '../../ai.ts'
import { coach } from '../../story/coach.ts'
import { getChapter } from '../../story/index.ts'
import { runnerIntro, runnerTerms } from '../../story/lessonRunner.ts'
import type { Lesson } from '../../story/lessons.ts'

function learn(n: number, lesson: Lesson, onAccess?: (game: Match) => void) {
  const c = getChapter(n)
  const game = new Match(lesson.seed, library[c.enemyDeck], library[c.deck], c.mission)
  for (const [i, step] of lesson.steps.entries()) {
    assert.ok(!game.winner)
    const v = game.project(game.project('runner').decision)
    if (v.phase === 'access') onAccess?.(game)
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
          coach(v)
            ?.toLowerCase()
            .includes('install ' + action.id),
        )
    }
    game.apply(v.side, action.key)
  }
  return game
}

test('The first lesson steals one agenda from HQ and breaks Palisade to steal the discard', () => {
  const totals: number[] = []
  const g = learn(1, runnerIntro, game => {
    const { runner } = game.project('runner')
    totals.push(runner.points)
  })
  assert.deepEqual(totals, [0, 2], 'The learner adds the second agenda to a score of 2')
  const v = g.project('runner')
  assert.equal(v.winner, 'runner')
  assert.equal(v.reason, 'Mission complete')
  assert.deepEqual(v.runner.scored.map(f => f.id), ['offworld_office', 'superconducting_hub'])
  assert.equal(v.runner.points, 3)
  // Neither side gets the 7-credit scoring bonus when Offworld Office is stolen.
  assert.equal(v.runner.credits, 5)
  assert.equal(v.corp.credits, 5)
  assert.deepEqual(v.mission?.progress, [2])
})

test('The R&D lesson earns a counter with a basic run, then hands over during a Conduit run', () => {
  const accesses = [0, 0, 0]
  const g = learn(2, runnerTerms, game => {
    assert.equal(game.run?.source, undefined)
    accesses[game.turn - 1]++
  })
  const v = g.project('runner')
  assert.equal(v.winner, undefined)
  assert.equal(v.phase, 'encounter-ice')
  assert.equal(v.runner.clicks, 0)
  assert.equal(v.runner.credits, 2)
  assert.equal(v.rig.find((f) => f.id === 'conduit')?.counters?.virus, 1)
  assert.equal(g.run?.source?.id, 'conduit')
  assert.deepEqual(v.mission?.progress, [1, 0])
  const memory = {}
  for (let i = 0; i < 60 && !g.winner; i++) {
    const d = g.project(g.project('runner').decision)
    if (d.side === 'corp') {
      g.apply('corp', choose(d, 'easy', memory))
      continue
    }
    if (d.phase === 'access') accesses[d.turn - 1]++
    const by = (kind: string) => d.actions.find((a) => a.kind === kind)
    const run = d.actions.find((a) => a.id === 'conduit' && a.kind === 'ability')
    if (run && d.runner.credits < 2) assert.match(coach(d)!, /Gain 1 credit/)
    const a =
      by('dynamic-ability') ??
      by('continue') ??
      (d.runner.credits < 2 ? by('credit') : run) ??
      by('end-turn') ??
      d.actions.find((t) => t.answer === true) ??
      d.actions[0]
    g.apply('runner', a.key)
  }
  assert.deepEqual(accesses, [1, 2, 3])
  assert.equal(g.turn, 3)
  assert.equal(g.reason, 'Mission complete')
  assert.equal(g.runner.scored[0].id, 'offworld_office')
})
