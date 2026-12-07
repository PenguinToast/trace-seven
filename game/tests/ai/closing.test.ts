import test from 'node:test'
import assert from 'node:assert/strict'
import { choose, type Memory } from '../../ai.ts'
import type { Decision } from '../../engine/api.ts'
import { add, fixture, next, play, put, rez } from '../rulings/rigCases.ts'

function closing(points: number) {
  const g = fixture()
  g.runner.extraPoints = points
  g.check()
  g.runner.clicks = 1
  const memory: Memory = {}
  function decide(d: Decision) {
    if (d.side === 'corp') return next(d)
    g['current'] = d
    const v = g.project('runner')
    const key = choose(v, 'hard', memory)
    return v.actions.findIndex(a => a.key === key)
  }
  function act() {
    const options = [...g['basics']('runner')]
    return options[decide({ side: 'runner', phase: 'action', options })]
  }
  return { g, decide, act }
}

test('Deep Dive takes the winning agenda over an equal printed value worth less when stolen', () => {
  const { g, decide, act } = closing(4)
  for (const s of ['rd', 'hq', 'archives']) g.flags['success:' + s] = 1
  add(g, 'offworld_office', 'deck')
  add(g, 'let_them_dream', 'deck')
  add(g, 'deep_dive')
  const dive = act()
  assert.equal(dive.id, 'deep_dive')
  assert.throws(() => play(dive.exec!(), decide), () => g.winner === 'runner')
  assert.equal(g.runner.scored[0].id, 'offworld_office')
})

test('Hard takes immediate Archives points ahead of a remote that cannot win, subject to steal costs', () => {
  for (const id of ['project_vacheron', 'bellona']) {
    const { g, act } = closing(3)
    g.runner.credits = 4
    add(g, id, 'discard').faceup = true
    const remote = put(g, 'offworld_office', 'new')
    remote.faceup = true
    assert.equal(act().server, id === 'bellona' ? remote.server : 'archives', id)
  }
})

test('When only one Archives steal is affordable, access the winning agenda first', () => {
  const { g, decide } = closing(3)
  rez(g, 'magistrate_revontulet', 'new')
  g.runner.credits = 3
  add(g, 'project_vacheron', 'discard')
  add(g, 'offworld_office', 'discard')
  assert.throws(() => play(g.makeRun('archives'), decide), () => g.winner === 'runner')
  assert.equal(g.runner.scored[0].id, 'project_vacheron')
})

test('Reserve the public steal fee on an unfinished breach, spending only surplus credits on the upgrade', () => {
  for (const credits of [4, 5]) {
    const { g, decide } = closing(5)
    rez(g, 'magistrate_revontulet', 'new')
    const upgrade = put(g, 'the_holo_man', 'new')
    put(g, 'kingmaking', upgrade.server)
    g.runner.credits = credits
    assert.throws(() => play(g.makeRun(upgrade.server!), decide), () => g.winner === 'runner')
    assert.equal(g.runner.scored[0].id, 'kingmaking')
    assert.equal(g.corp.discard.includes(upgrade), credits === 5)
  }
})
