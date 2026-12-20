import test from 'node:test'
import assert from 'node:assert/strict'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { hardPilot } from './pilot.ts'
import { context } from '../../ai/context.ts'
import { routeOdds } from '../../ai/runner/runs.ts'
import { closingValue, hqDensity } from '../../ai/runner/closing.ts'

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

test('One payable prize in forty unseen cards, even when either side could win with it', () => {
  const { g } = closing(0)
  g.corp.extraPoints = g.runner.extraPoints = g.goal - 1
  g.check()
  while (g.corp.deck.length < 39) add(g, 'hedge_fund', 'deck')
  add(g, 'bellona', 'deck')
  put(g, 'conduit').counters.virus = 2
  const value = (credits: number, via = '', top?: string[]) => {
    const x = context(g.project('runner'), 'hard', {}, { hedge_fund: 39, bellona: 1 })
    return closingValue({ ...x, rd: top }, x.server('rd')!, via,
      { hand: 3, clicks: 1, credits, runCredits: 0, afterRun: 0 }, 5)
  }
  const single = value(5)
  const triple = value(5, 'conduit')
  assert.equal(value(4), 0)
  g.corp.deck.reverse()
  assert.equal(value(5), single)
  assert.equal(value(5, '', ['hedge_fund']), 0)
  for (const f of [...g.corp.deck]) if (f.id === 'hedge_fund') {
    g.move(f, 'discard')
    f.faceup = true
  }
  const certain = value(5)
  assert.ok(certain > 0)
  assert.ok(Math.abs(single / certain - 1 / 40) < 1e-9)
  assert.ok(Math.abs(triple / certain - 3 / 40) < 1e-9)
})

test('Two random accesses can land on known misses in HQ', () => {
  const { g } = closing(0)
  g.runner.extraPoints = g.goal - 1
  g.check()
  g.corp.deck.length = 3
  add(g, 'hedge_fund')
  add(g, 'hedge_fund')
  add(g, 'bellona')
  put(g, 'hq_interface')
  g.runner.credits = 5
  const list = { hedge_fund: 5, bellona: 1 }
  const quote = (held: string[]) => {
    const x = context(g.project('runner'), 'hard', {}, list)
    const opponent = { ...x.opponent!, held }
    return closingValue({ ...x, opponent }, x.server('hq')!, '',
      { clicks: 0, credits: 5, hand: 3, runCredits: 0, afterRun: 0 })
  }
  const blind = quote(['hedge_fund', 'hedge_fund'])
  for (const f of [...g.corp.deck, ...g.corp.hand]) if (f.id === 'hedge_fund') {
    g.move(f, 'discard')
    f.faceup = true
  }
  // 2/3 chance to turn over the unknown HQ card. 1/4 it's the prize.
  assert.ok(Math.abs(blind / quote([]) - 1 / 6) < 1e-9)
})

test('Include the worlds where the ice stops the run or leaves the steal unfunded', () => {
  const { g } = closing(0)
  g.runner.extraPoints = g.goal - 1
  g.check()
  add(g, 'bellona', 'deck')
  put(g, 'ice_wall', 'rd')
  add(g, 'enigma')
  put(g, 'corroder')
  const quote = (corp: number, runner: number) => {
    g.corp.credits = corp
    g.runner.credits = runner
    const x = context(g.project('runner'), 'hard', {}, { hedge_fund: 8, bellona: 1, enigma: 1, ice_wall: 1 })
    const s = x.server('rd')!
    return routeOdds(x, s, '', 8, { atAccess: b => closingValue(x, s, '', b) })!.accessValue!
  }
  const open = quote(0, 5)
  assert.ok(open > 0)
  // Half the ice pool is breakable for one. The other half ends the run.
  assert.ok(Math.abs(quote(3, 6) / open - 1 / 2) < 1e-9)
  assert.equal(quote(3, 5), 0)
})
