import { labeled, msg } from '../../engine/messages.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { add, exercise, fixture, live } from '../rulings/corpRulingsHelpers.ts'
import { registry } from '../../registry.ts'
import { createRun } from '../../engine/state.ts'
import { responseKey } from '../../engine/priority.ts'
import { restoreReaction } from '../../engine/reactions.ts'
import { ruleIndex } from '../../engine/ruleIndex.ts'

test('a restored Saisentan bonus cannot trigger itself or suppress a different copy', () => {
  const g = fixture()
  const first = live(g, 'saisentan', 'hq')
  const second = live(g, 'saisentan', 'rd')
  g.runner.hand = []
  for (let i = 0; i < 6; i++) add(g, 'sure_gamble')
  const run = g.run = createRun('hq', { ice: first, phase: 'encounter-ice', boosts: { addedSub: 1 } })
  exercise(registry.saisentan.encounter!(g, first))
  restoreReaction({
    owner: { mechanic: 'trigger' }, state: { g, event: 'trash', owner: 'corp', ordered: false },
    control: { g, side: 'corp', source: { card: first } },
  })
  assert.equal(g.resolving!.activeCard, first)
  exercise(g.controlled('corp', () => registry.saisentan.on!.trash(g, first), first))
  assert.equal(g.runner.hand.length, 5)
  run.ice = second
  exercise(registry.saisentan.encounter!(g, second))
  // The second copy must be the source of the gained subroutine.
  const gained = ruleIndex().subroutine(['project_kusanagi', 'net'])
  assert.ok(gained)
  exercise(g.fireSub(second, gained))
  assert.equal(g.runner.hand.length, 3)
})

test('a remembered priority pass follows ability targets and ignores rewording and menu order', () => {
  const g = fixture()
  const pass = (label: string, target: string, reverse = false) => {
    const options = [
      { kind: 'ability', card: 'ability-source', target, ...labeled(msg(label)) },
      { kind: 'ability', card: 'other-source', ...labeled(msg('Charge')) },
    ]
    return responseKey(g, 'runner', reverse ? options.reverse() : options)
  }
  assert.equal(pass('Break', 'ice1'), pass('Break this subroutine', 'ice1', true))
  assert.notEqual(pass('Break', 'ice1'), pass('Break', 'ice2'))
})
