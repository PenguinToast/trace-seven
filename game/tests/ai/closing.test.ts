import test from 'node:test'
import assert from 'node:assert/strict'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { hardPilot } from './pilot.ts'
import { context } from '../../ai/context.ts'
import { hqDensity } from '../../ai/runner/closing.ts'

function closing(points: number) {
  const g = fixture()
  g.runner.extraPoints = points
  g.check()
  g.runner.clicks = 1
  const decide = hardPilot(g, 'runner')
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

test('A high concentration of possible winning steals warrants funding a run on HQ', () => {
  const { g } = closing(3)
  g.corp.deck.length = 1
  add(g, 'bellona')
  add(g, 'bellona')
  g.runner.credits = 4
  g.runner.clicks = 2
  const pilot = hardPilot(g, 'runner', { bellona: 2, hedge_fund: 1 })
  const act = () => {
    const options = [...g['basics']('runner')]
    return options[pilot({ side: 'runner', phase: 'action', options })]
  }
  const cash = act()
  assert.equal(cash.kind, 'credit')
  play(cash.exec!(), pilot)
  const attack = act()
  assert.equal(attack.server, 'hq')
  assert.throws(() => play(attack.exec!(), pilot), () => g.winner === 'runner')
})

test('Known R&D prizes, hidden discards and printed steal values constrain the HQ estimate', () => {
  const { g } = closing(4)
  g.corp.deck.length = 0
  add(g, 'offworld_office', 'deck')
  add(g, 'let_them_dream')
  add(g, 'offworld_office', 'discard')
  put(g, 'palisade', 'hq')
  const list = { palisade: 1, offworld_office: 2, let_them_dream: 1 }
  const x = context(g.project('runner'), 'hard', {}, list)
  assert.equal(hqDensity(x), 2 / 3)
  assert.equal(hqDensity({ ...x, rd: ['offworld_office'] }), 1 / 2)
  g.corp.discard[0].faceup = true
  const revealed = context(g.project('runner'), 'hard', {}, list)
  assert.equal(hqDensity({ ...revealed, rd: ['offworld_office'] }), 0)
})
