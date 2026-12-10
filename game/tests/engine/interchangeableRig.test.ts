import assert from 'node:assert/strict'
import test from 'node:test'
import { packBoard } from '../../engine/playback.ts'
import { add, fixture, install, live, start, step } from '../rulings/corpRulingsHelpers.ts'

test('Smart groups permanent copies installed on different turns and keeps each original choice', () => {
  const g = fixture(true)
  g.active = 'runner'
  const old = install(g, 'malandragem')
  // A different bypass keeps the ordering choice meaningful.
  install(g, 'curupira').counters.power = 3
  live(g, 'palisade', 'rd')
  start(g)
  const recent = install(g, 'malandragem')
  assert.notEqual(old.installed, recent.installed)
  const view = () => g.project('runner')
  g.apply('runner', view().actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
  const menu = view()
  assert.deepEqual(menu.interchangeable, [[old.uid, recent.uid]])
  for (const seat of ['corp', 'omni', 'spectator'] as const) assert.equal(g.project(seat).interchangeable, undefined)
  assert.ok(!('interchangeable' in packBoard(menu)))
  g.manualWindows.runner = true
  assert.equal(view().interchangeable, undefined)
  assert.deepEqual(view().actions, menu.actions)
  g.manualWindows.runner = false
  g.apply('runner', menu.actions.find(a => a.card === recent.uid)!.key)
  g.apply('runner', view().actions.find(a => a.mode === 'spend')!.key)
  assert.deepEqual([old.counters.power, recent.counters.power], [2, 1])
})

test('A temporary or differently charged copy keeps the whole title separate', () => {
  for (const temporary of [true, false]) {
    const g = fixture()
    g.active = 'runner'
    install(g, 'malandragem')
    install(g, 'malandragem')
    live(g, 'palisade', 'rd')
    const event = add(g, 'beta_build')
    start(g)
    const view = () => g.project('runner')
    if (temporary) {
      add(g, 'malandragem', 'deck')
      step(g, 'play', event)
      g.apply('runner', view().actions.find(a => a.id === 'malandragem')!.key)
      g.apply('runner', view().actions.find(a => a.mode === 'rd')!.key)
    } else {
      install(g, 'malandragem').counters.power = 1
      g.apply('runner', view().actions.find(a => a.kind === 'run' && a.server === 'rd')!.key)
    }
    assert.equal(view().actions.filter(a => a.trigger).length, 3)
    assert.equal(view().interchangeable, undefined)
    assert.ok(view().actions.some(a => a.mode === 'skip-encounter'))
  }
})

test('An access or replacement can group empty hosts, but a loaded Heliamphora stays distinct', () => {
  for (const [id, loaded] of [['cupellation', false], ['heliamphora', false], ['heliamphora', true]] as const) {
    const g = fixture()
    g.active = 'runner'
    const copies = [install(g, id), install(g, id)]
    if (loaded) g.host(copies[0], add(g, 'hedge_fund', 'discard'))
    const target = add(g, 'hedge_fund', 'discard')
    start(g)
    const view = () => g.project('runner')
    g.apply('runner', view().actions.find(a => a.kind === 'run' && a.server === 'archives')!.key)
    step(g, 'continue')
    const direct = id === 'heliamphora' && !loaded
    if (direct) {
      assert.equal(view().focus?.uid, copies[0].uid)
      assert.deepEqual(view().actions.map(a => a.answer ?? a.mode), [true, 'skip-card'])
    } else {
      assert.deepEqual(view().interchangeable, loaded ? undefined : [copies.map(p => p.uid)])
      g.apply('runner', view().actions.find(a => (a.card ?? a.accessUid) === copies[1].uid)!.key)
    }
    if (id === 'heliamphora') g.apply('runner', view().actions.find(a => a.answer)!.key)
    assert.deepEqual(g.hosted(copies[direct ? 0 : 1]), [target])
  }
})
