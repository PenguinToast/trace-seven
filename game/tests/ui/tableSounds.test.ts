import assert from 'node:assert/strict'
import test from 'node:test'
import { derez } from '../../engine/cards/shared/extras.ts'
import { boardEvents } from '../../logEvents.ts'
import type { View } from '../../types.ts'
import { tableSounds } from '../../ui/audio/table.ts'
import { add, exercise, fixture, install, live, pass, pick, run, start, step } from '../rulings/corpRulingsHelpers.ts'

const sounds = (a: View, b: View) => tableSounds(a, b, boardEvents(a, b))

test('Rezzing and derezzing the same ice are audible to both seats without a second payment cue', () => {
  const g = fixture()
  const ice = install(g, 'palisade', 'rd')
  const before = g.frame()
  exercise(g.rez(ice))
  const active = g.frame()
  exercise(derez(g, ice))
  const after = g.frame()
  for (const side of ['runner', 'corp'] as const) {
    assert.deepEqual(sounds(before[side], active[side]), [{ cue: 'rez' }])
    assert.deepEqual(sounds(active[side], after[side]), [{ cue: 'derez' }])
  }
})

test('Both seats hear the run outcome once. Only the Runner hears a private R&D access', () => {
  for (const outcome of ['success', 'jack', 'stop']) {
    const g = fixture()
    if (outcome === 'stop') live(g, 'palisade', 'rd')
    add(g, 'hedge_fund', 'deck')
    const frames = [g.frame()]
    exercise(g.makeRun('rd'), d => {
      frames.push(g.frame())
      return outcome === 'jack' ? pick(d, 'Jack out') : pass(d)
    })
    frames.push(g.frame(), g.frame())
    for (const side of ['runner', 'corp'] as const) {
      const beats = frames.slice(1).flatMap((f, i) => sounds(frames[i][side], f[side]))
      const expected = outcome === 'stop' ? ['run', 'fire', 'stop'] : ['run', outcome]
      if (side === 'runner' && outcome === 'success') expected.push('access')
      assert.deepEqual(beats.map(b => b.cue), expected)
    }
  }
})

test('Seamless Launch sounds the play and two placements, even for the seat that cannot see the agenda', () => {
  const g = fixture()
  install(g, 'offworld_office', 'new')
  const op = add(g, 'seamless_launch')
  start(g)
  const before = g.frame()
  step(g, 'play', op)
  const after = g.frame()
  const beats = sounds(before.corp, after.corp)
  assert.deepEqual(sounds(before.runner, after.runner), beats)
  assert.deepEqual(beats.map(b => b.cue), ['play', 'advance'])
  assert.equal(beats[1].count, 2)
})

test('A full break sounds once with the number of broken subroutines, even after the encounter ends', () => {
  const g = fixture()
  const ice = live(g, 'whitespace', 'rd')
  const breaker = install(g, 'unity')
  const r = run(g)
  r.ice = ice
  r.subs = g.subs(ice).map(s => ({ ...s, broken: false, fired: false }))
  const before = g.frame()
  exercise(g.breakSubs(breaker, 1, true))
  exercise(g.breakSubs(breaker, 1, true))
  r.subs = []
  r.ice = undefined
  for (const side of ['runner', 'corp'] as const) {
    assert.deepEqual(sounds(before[side], g.project(side)), [{ cue: 'break', count: 2 }])
  }
})

test('In a lethal batch the damage comes before each player’s own result', () => {
  const g = fixture()
  const before = g.frame()
  exercise(g.draw('runner', 2))
  assert.throws(() => exercise(g.damage(g.runner.hand.length + 1, 'meat')))
  for (const side of ['runner', 'corp'] as const) {
    const beats = sounds(before[side], g.project(side))
    assert.deepEqual(beats.map(b => b.cue), ['damage', side === 'corp' ? 'win' : 'loss'])
    assert.ok(beats[1].delay! > 0)
  }
})
