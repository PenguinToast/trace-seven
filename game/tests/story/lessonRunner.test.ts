import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { library } from '../../lists.ts'
import { choose, recommend } from '../../ai.ts'
import { coach, lessonHint } from '../../story/coach.ts'
import { getChapter } from '../../story/index.ts'
import { course } from '../../story/course.ts'
import { firstRun, runnerIntro, runnerTerms } from '../../story/lessonRunner.ts'
import type { Lesson } from '../../story/lessons.ts'

function learn(n: number, lesson: Lesson, onAccess?: (game: Match) => void) {
  const c = getChapter(n)
  const game = new Match(lesson.seed, library[c.enemyDeck], library[c.deck], { mission: c.mission, setup: lesson.setup })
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
      if (lesson === runnerIntro && action.kind === 'play') {
        assert.equal(action.id, 'palisade')
        assert.equal(v.servers.find(s => s.id === action.server)!.ice.length, 0)
        if (action.server === 'archives') {
          assert.equal(v.turn, 2)
          assert.equal(v.corp.discard[0].id, 'superconducting_hub')
        }
      }
    } else {
      assert.ok(step.title && step.text)
      if (lesson === runnerIntro && action.kind === 'draw') {
        assert.ok(!v.runner.hand.some(f => f.id === 'cleaver'))
        assert.match(coach(v)!, /Draw.*Cleaver/, 'After the failed run, find the breaker before running HQ again')
        assert.equal(lessonHint(v, recommend(v))?.action.key, action.key)
        assert.equal(lessonHint({ ...v, decklist: {} }), undefined, 'Do not search a substituted deck without Cleaver')
      }
      if (lesson === runnerIntro && action.id === 'cleaver' && action.kind === 'play') {
        const defense = v.servers.find(s => s.id === 'hq')!.ice[0]
        assert.equal(defense.id, 'palisade', 'The failed probe revealed the defense')
        assert.equal(v.run, undefined)
        assert.equal(v.runner.points, 0)
        assert.equal(v.runner.clicks, 2, 'Spent a click to probe HQ and another to draw Cleaver')
        assert.deepEqual(v.mission?.progress, [0], 'No breach until the breaker gets the Runner past the ice')
      }
      // The free-play coach must recognize real installation options from hand.
      if (action.kind === 'play' && ['cleaver', 'unity', 'conduit'].includes(action.id!))
        assert.ok(
          coach(v)
            ?.toLowerCase()
            .includes('install ' + action.id),
        )
    }
    game.apply(v.side, action.key)
    if (lesson === runnerIntro && v.side === 'runner' && action.kind === 'draw')
      assert.ok(game.project('runner').runner.hand.some(f => f.id === 'cleaver'), 'The guided draw puts Cleaver in hand')
  }
  return game
}

test('One unguarded HQ run earns the first points without playing a card or spending credits', () => {
  const { setup } = course.find(e => e.key === 'firstRun')!
  assert.ok(setup && setup !== 'starter')
  const game = new Match(firstRun.seed, library[setup.enemyDeck], library[setup.deck], setup.mission)
  for (const step of firstRun.steps) {
    const v = game.project(game.actingSeat)
    const action = step.pick(v)
    assert.ok(action, step.title)
    assert.equal(v.winner, undefined, 'Reaching HQ alone does not finish the lesson')
    if (action.kind === 'run') {
      assert.equal(action.server, 'hq')
      assert.equal(v.servers.find(s => s.id === 'hq')!.ice.length, 0)
    }
    game.apply(v.side, action.key)
  }
  const v = game.project('runner')
  assert.equal(v.winner, 'runner')
  assert.equal(v.reason, 'Mission complete')
  assert.equal(v.runner.scored[0].id, 'offworld_office')
  assert.equal(v.runner.points, 2)
  assert.equal(v.runner.credits, 5)
  assert.equal(v.runner.clicks, 3)
  assert.equal(v.rig.length, 0)
})

test('Palisade stops the first run before Cleaver breaks a barrier at each central to steal two agendas', () => {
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
  assert.equal(v.runner.credits, 0)
  assert.equal(v.corp.credits, 2)
  assert.deepEqual(v.mission?.progress, [2])
})

test('The R&D lesson leaves a full turn to fund a second visit and run with Conduit', () => {
  const accesses = [0, 0, 0]
  const g = learn(2, runnerTerms, game => {
    assert.equal(game.run?.source, undefined)
    accesses[game.turn - 1]++
  })
  const v = g.project('runner')
  assert.equal(v.winner, undefined)
  assert.equal(v.decision, 'runner')
  assert.equal(v.phase, 'action')
  assert.equal(v.turn, 2)
  assert.equal(v.runner.clicks, 4)
  assert.equal(v.runner.credits, 0)
  assert.match(coach(v)!, /4 clicks.*2 credits/)
  assert.equal(v.rig.find((f) => f.id === 'conduit')?.counters?.virus, 1)
  assert.equal(g.run, undefined)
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
    if (run && d.runner.credits === 1) assert.match(coach(d)!, /Gain 1 credit/)
    if (run && d.runner.credits >= 2 && !d.mission?.progress[1]) assert.match(coach(d)!, /Conduit/)
    const a =
      (d.mission?.progress[1] ? by('credit') : undefined) ??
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

test('Running with an empty Conduit and declining its counter still lets the Runner follow hints to a second breach', () => {
  const c = getChapter(2)
  const game = new Match(runnerTerms.seed, library[c.enemyDeck], library[c.deck], { mission: c.mission })
  let firstAccesses = 0
  for (const step of runnerTerms.steps) {
    const v = game.project(game.actingSeat)
    if (v.phase === 'access') {
      assert.equal(v.runSource?.id, 'conduit')
      firstAccesses++
    }
    const { alternatives } = step
    const action = alternatives ? v.actions.find(a => alternatives(a, v)) : step.pick(v)
    assert.ok(action)
    game.apply(v.side, action.key)
  }
  assert.equal(firstAccesses, 1)
  assert.equal(game.turn, 2)
  let accessed = 0
  for (let i = 0; i < 20; i++) {
    const v = game.project(game.actingSeat)
    const hint = lessonHint(v, recommend(v))
    assert.ok(hint)
    if (v.phase === 'access') accessed++
    if (v.phase === 'action' && v.mission?.progress[1]) {
      assert.equal(accessed, 1)
      assert.equal(hint.action.kind, 'credit')
      return
    }
    if (v.phase === 'action' && v.runner.credits === 2) {
      assert.equal(hint.action.kind, 'run')
      assert.equal(hint.action.server, 'rd')
    }
    game.apply(v.side, hint.action.key)
  }
  assert.fail('Hints did not lead to the second breach')
})
