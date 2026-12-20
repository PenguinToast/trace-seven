import assert from 'node:assert/strict'
import test from 'node:test'
import { InvalidPick } from '../../engine/groupPick.ts'
import { english } from '../../engine/messages.ts'
import { playedMove } from '../../engine/playbackMove.ts'
import { boardMoveKey } from '../../protocol.ts'
import { puzzleOptions } from '../../puzzles/moves.ts'
import { parseMove } from '../../server/boardMove.ts'
import { extraCaption } from '../../server/decisionCaptions.ts'
import { Invalid } from '../../server/validation.ts'
import { agenda, fixture, start, step } from '../rulings/corpRulingsHelpers.ts'

test('Only a current split offer accepts a reversal, paired with its key on the wire', () => {
  const g = fixture(true)
  start(g)
  const plan = { reverseGroups: true } as const
  const previous = g.project('corp').actions[0].key
  assert.throws(() => g.apply('corp', previous, plan), InvalidPick)
  const p = agenda(g, 'reboot_psychomagnetic_pulse')
  step(g, 'credit')
  step(g, 'score', p)
  const view = g.project('corp')
  assert.equal(g.project('runner').splitEffects, undefined)
  assert.equal(g.project('spectator').splitEffects, undefined)
  assert.equal(g.project('omni').splitEffects, undefined)
  const key = view.actions[0].key
  const request = { key: boardMoveKey(key, plan), ...plan }
  const parsed = parseMove('corp', request)
  assert.deepEqual(parsed, { key, plan })
  for (const invalid of [
    { key, ...plan }, { key: request.key }, { ...request, reverseGroups: false },
    { ...request, trashInstalled: [] }, { ...request, pickKeys: [key] },
    { ...request, key: boardMoveKey('concede', plan) },
  ]) assert.throws(() => parseMove('corp', invalid), Invalid)
  assert.throws(() => g.apply('runner', key, plan), InvalidPick)
  assert.throws(() => g.apply('corp', previous, plan), InvalidPick)
  assert.throws(() => g.apply('corp', key, { ...plan, pickKeys: [key] }), InvalidPick)

  // The editor must not change existing puzzle references or publish a bit mask as an amount.
  const old = g.project('corp')
  delete old.splitEffects
  for (const action of old.actions) delete action.splitMask
  assert.deepEqual(puzzleOptions(view).map(o => o.move), puzzleOptions(old).map(o => o.move))
  const playback = playedMove(view, key, plan)
  assert.deepEqual(playback, playedMove(old, key))
  g.apply('corp', parsed.key, parsed.plan)
  for (const viewer of ['corp', 'spectator', 'omni'] as const) {
    const waiting = g.project(viewer)
    assert.equal(waiting.splitEffects, undefined)
    assert.equal(waiting.splitGroupA, undefined)
    assert.ok(waiting.actions.every(a => a.splitMask === undefined))
  }
  const runner = g.project('runner')
  assert.equal(english(extraCaption(playback, view, key, plan)!),
    runner.actions.map(a => a.label).join(' · '))
  const answer = runner.actions[1].key
  assert.equal(extraCaption(playedMove(runner, answer), runner, answer, {}), undefined)
})
