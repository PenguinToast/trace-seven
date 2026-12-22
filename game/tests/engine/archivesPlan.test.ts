import assert from 'node:assert/strict'
import test from 'node:test'
import { readPlaybackMove, playedMove, moveMessage } from '../../engine/playbackMove.ts'
import { english } from '../../engine/messages.ts'
import { puzzleSelection } from '../../puzzles/recording.ts'
import { puzzleOptions } from '../../puzzles/moves.ts'
import { bundlePlan } from '../../puzzles/bundle.ts'
import { add, fixture, install, start } from '../rulings/corpRulingsHelpers.ts'
import { reopen } from './restore.ts'

function order(root = false) {
  const g = fixture(true)
  g.active = 'runner'
  install(g, 'archives_interface')
  install(g, 'film_critic')
  if (root) install(g, 'ash_2x3zb9cy', 'archives')
  for (const id of ['hedge_fund', 'hedge_fund', 'project_atlas', 'offworld_office']) add(g, id, 'discard')
  start(g)
  const attack = g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'archives')!
  g.apply('runner', attack.key)
  for (let n = 0; n < 8 && !g.project('runner').actions.some(a => a.mode === 'skip-faceup'); n++) {
    const side = g.project('runner').decision
    g.apply(side, g.project(side).actions.find(a => a.kind === 'continue')!.key)
  }
  const v = g.project('runner')
  const sources = v.actions.filter(a => a.mode === 'skip-faceup').map(a => a.key)
  assert.equal(sources.length, 2)
  return { g, v, sources }
}

test('An Archives plan skips only the offered tools on the selected copies. The next agenda can still be hosted.', () => {
  const { g, v, sources } = order()
  const pickKeys = [...sources, ...v.actions.filter(a => a.card && a.id !== 'offworld_office').map(a => a.key)]
  const receipt = readPlaybackMove(playedMove(v, pickKeys[0], { pickKeys }))
  assert.equal(receipt.kind, 'archives-pass')
  const line = english(moveMessage(receipt))
  assert.ok(line.includes('Archives Interface') && line.includes('Film Critic') && line.includes('Project Atlas'))
  assert.ok(!line.includes('Offworld Office'))
  // Puzzle authors save semantic moves. Reordering the chooser must still
  // recover both copies of Hedge Fund and leave Offworld Office alone.
  const options = puzzleOptions(v).map(({ action, move }) => ({ key: action.key, move }))
  const record = puzzleSelection(v, pickKeys[0], { pickKeys }, options)!
  assert.ok(record.bundle && !JSON.stringify(record).includes(pickKeys[0]))
  const renamed = { ...v, actions: v.actions.slice().reverse().map(a => ({ ...a, label: 'new label' })) }
  const first = renamed.actions.find(a => a.key === pickKeys[0])!
  assert.deepEqual(bundlePlan(renamed, first, record.bundle, puzzleOptions(renamed)), { pickKeys })
  for (const m of [reopen(g), g]) {
    m.apply('runner', pickKeys[0], { pickKeys })
    const breach = m.run!
    function choose(f: (a: (typeof v.actions)[number]) => boolean) {
      const next = m.project('runner')
      const a = next.actions.find(f)
      assert.ok(a, JSON.stringify(next.actions.map(o => o.label)))
      m.apply('runner', a.key)
    }
    choose(a => a.id === 'project_atlas')
    choose(a => a.access === 'steal')
    assert.equal(m.runner.points, 2)
    choose(a => a.id === 'offworld_office' && !!a.archives)
    choose(a => a.answer === false)
    choose(a => a.answer === true)
    assert.equal(m.hosted(m.installed('runner').find(p => p.id === 'film_critic')!)[0]?.id, 'offworld_office')
    assert.equal(breach.accessed, 4)
  }
})

test('Declining several Archives tools preserves both ordinary steals, independent of source order', () => {
  for (const reverse of [true, false]) {
    const { g, sources } = order()
    const pickKeys = reverse ? sources.reverse() : sources
    g.apply('runner', pickKeys[0], { pickKeys })
    const m = reopen(g)
    const breach = m.run!
    for (const id of ['offworld_office', 'project_atlas']) {
      const access = m.project('runner').actions.find(a => a.id === id && a.pickPurpose === 'access')!
      m.apply('runner', access.key)
      const steal = m.project('runner').actions.find(a => a.access === 'steal')!
      m.apply('runner', steal.key)
    }
    assert.deepEqual(m.runner.scored.map(p => p.id), ['offworld_office', 'project_atlas'])
    assert.equal(breach.accessed, 4)
  }
})

test('Archives plans reject root slots, repeated or stale keys and the other seat before changing the breach', () => {
  const { g, sources, v } = order(true)
  const root = v.actions.find(a => a.pickPurpose === 'access' && !a.id)!
  const known = v.actions.find(a => a.id === 'project_atlas')!
  for (const other of [[root.key], [sources[0]], [known.key, known.key], [known.key, sources[1]]])
    assert.throws(() => g.apply('runner', sources[0], { pickKeys: [sources[0], ...other] }))
  assert.throws(() => g.apply('corp', sources[0], { pickKeys: sources }))
  assert.equal(g.run!.accessed, 0)
  assert.deepEqual(g.project('runner').actions, v.actions)
  g.apply('runner', sources[0], { pickKeys: sources })
  assert.throws(() => g.apply('runner', sources[0], { pickKeys: sources }))
  assert.ok(g.project('runner').actions.some(a => a.pickPurpose === 'access' && !a.id))
})
