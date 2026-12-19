import { eventNumber } from '../../engine/eventWindow.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { Match } from '../../engine.ts'
import { puzzleDecks, puzzleSeed } from '../../puzzles/setup.ts'
import { sample } from '../../puzzles/starters.ts'
import * as L from '../../engine/logMessages.ts'
import { step } from '../rulings/corpRulingsHelpers.ts'
import { reopen } from './restore.ts'

function open(p: ReturnType<typeof sample>) {
  const { corp, runner } = puzzleDecks(p)
  return new Match(puzzleSeed(p), corp, runner, undefined, p, true)
}

test('Marrow’s bonuses and core damage each belong to their own entry even after a private caption', () => {
  const p = sample('runner', x => x)
  p.runner.hand = ['marrow', 'sure_gamble', 'mayfly']
  p.rig = []
  const game = open(p)
  game.log(L.runner(L.card(game.runner.hand[0])), 'runner')
  step(game, 'play', game.runner.hand[0])
  for (const g of [game, reopen(game)]) {
    assert.notEqual(g.project('corp').logCount, g.project('runner').logCount)
    for (const seat of ['corp', 'runner', 'omni', 'spectator'] as const) {
      const view = g.project(seat)
      const { events, statChanges } = view
      const install = { kind: 'event', event: eventNumber(view, events!.find(e => e.kind === 'install')!) }
      const hit = events!.find(e => e.kind === 'damage')!
      assert.equal(hit.action?.id, 'marrow')
      const damage = { kind: 'event', event: eventNumber(view, hit) }
      assert.deepEqual(statChanges!.filter(c => c.stat === 'handSize'), [
        { side: 'runner', stat: 'handSize', from: 5, to: 8, cause: install },
        { side: 'runner', stat: 'handSize', from: 8, to: 7, cause: damage, action: hit.action },
      ])
      assert.deepEqual(statChanges!.find(c => c.stat === 'maxMemory'),
        { side: 'runner', stat: 'maxMemory', from: 4, to: 5, cause: install })
    }
  }
})

test('completing Hackerspace’s hosted pair attributes the hand limit to the host', () => {
  const p = sample('runner', x => x)
  p.runner.credits = 0
  p.runner.hand = ['avgustina_ivanovskaya']
  p.rig = [{ id: 'hackerspace', hosted: ['mystic_maemi'] }]
  const g = open(p)
  const host = g.rig[0]
  step(g, 'play', g.runner.hand[0])
  assert.deepEqual(g.project('runner').statChanges!.find(c => c.stat === 'handSize'), {
    side: 'runner', stat: 'handSize', from: 5, to: 7,
    cause: { kind: 'card', id: host.id, uid: host.uid },
  })
})

test('score and forfeit record the current value of the exact copy, separately from later points and goal changes', () => {
  const p = sample('corp', x => x)
  p.corp.identity = 'issuaq_adaptics_sustaining_diversity'
  p.corp.scored = ['megaprix_qualifier']
  p.servers = [
    { id: 'remote1', root: [{ id: 'megaprix_qualifier', counters: { advancement: 4 } }] },
    { id: 'remote2', root: [{ id: 'plutus', rezzed: false }] },
  ]
  const game = open(p)
  step(game, 'score')
  const before = game.project('corp')
  const award = before.events!.find(e => e.kind === 'score')
  assert.ok(award?.kind === 'score' && award.points === 1)
  assert.ok(!before.statChanges!.some(c => c.stat === 'points'))
  for (const g of [game, reopen(game)]) {
    const scored = g.corp.scored[1]
    step(g, 'choice')
    const { statChanges } = g.project('runner')
    const bonus = statChanges!.find(c => c.stat === 'points')!
    const goal = statChanges!.find(c => c.stat === 'goal')!
    assert.deepEqual([bonus.from, bonus.to, goal.from, goal.to], [2, 3, 7, 6])
    assert.deepEqual(bonus.cause, { kind: 'card', id: scored.id, uid: scored.uid })
    assert.deepEqual(goal.cause, { kind: 'card', id: g.corp.identity.id, uid: g.corp.identity.uid })
    step(g, 'rez')
    step(g, 'select', scored)
    const after = g.project('runner')
    const forfeit = after.events!.find(e => e.kind === 'forfeit')!
    assert.equal(forfeit.uid, scored.uid)
    assert.equal(forfeit.points, -2)
    assert.ok(!after.statChanges!.some(c => c.stat === 'points'))
    assert.equal(after.corp.points, 1)
  }
})
