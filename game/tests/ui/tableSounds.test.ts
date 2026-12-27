import { examples } from './examples.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { boardEvents } from '../../logEvents.ts'
import type { View } from '../../types.ts'
import { tableSounds } from '../../ui/audio/table.ts'

const samples = examples('tableSounds')
const sounds = (a: View, b: View) => tableSounds(a, b, boardEvents(a, b))

test('Rezzing and derezzing the same ice are audible to both seats without a second payment cue', () => {
  const before = samples.frame('rezzing-and-derezzing-the-same/before')
  const active = samples.frame('rezzing-and-derezzing-the-same/active')
  const after = samples.frame('rezzing-and-derezzing-the-same/after')
  for (const side of ['runner', 'corp'] as const) {
    assert.deepEqual(sounds(before[side], active[side]), [{ cue: 'rez' }])
    assert.deepEqual(sounds(active[side], after[side]), [{ cue: 'derez' }])
  }
})

test('Both seats hear the run outcome once. Only the Runner hears a private R&D access', () => {
  for (const [index, outcome] of ['success', 'jack', 'stop'].entries()) {
    const frames = [samples.frame('both-seats-hear-the-run/frames', index)]
    frames.push(samples.frame('both-seats-hear-the-run/frame', index), samples.frame('both-seats-hear-the-run/frame2', index))
    for (const side of ['runner', 'corp'] as const) {
      const before = frames[0][side], after = frames[1][side]
      // Run initiation was a separate update, before the result and any access.
      const count = before.eventCount! + 1
      const start = { ...before, eventCount: count, events: after.events!.slice(0, count),
        logCount: count, log: after.log.slice(0, count), logMessages: after.logMessages?.slice(0, count) }
      const expected = outcome === 'stop' ? ['run', 'fire', 'stop'] : ['run', outcome]
      const beats = [...sounds(before, start), ...sounds(start, after), ...sounds(after, frames[2][side])]
      if (side === 'runner' && outcome === 'success') expected.push('access')
      assert.deepEqual(beats.map(b => b.cue), expected)
    }
  }
})

test('Seamless Launch sounds the play and two placements, even for the seat that cannot see the agenda', () => {
  const before = samples.frame('seamless-launch-sounds-the-play/before')
  const after = samples.frame('seamless-launch-sounds-the-play/after')
  const beats = sounds(before.corp, after.corp)
  const quietLog = { ...after.corp, logCount: undefined, log: [], logMessages: undefined }
  assert.deepEqual(sounds(before.corp, quietLog), beats)
  assert.deepEqual(sounds(quietLog, before.corp), [])
  assert.deepEqual(sounds(before.runner, after.runner), beats)
  assert.deepEqual(beats.map(b => b.cue), ['play', 'advance'])
  assert.equal(beats[1].count, 2)
})

test('In a lethal batch the damage comes before each player’s own result', () => {
  const before = samples.frame('lethal-batch-the-damage-comes/before')
  for (const [index, side] of (['runner', 'corp'] as const).entries()) {
    const beats = sounds(before[side], samples.view('lethal-batch-the-damage-comes/beats', index))
    assert.deepEqual(beats.map(b => b.cue), ['damage', side === 'corp' ? 'win' : 'loss'])
    assert.ok(beats[1].delay! > 0)
  }
})
