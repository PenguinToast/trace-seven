import assert from 'node:assert/strict'
import test from 'node:test'
import { decide, type Memory } from '../../ai.ts'
import type { Answer } from '../rulings/rigCases.ts'
import { add, fixture, next, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

function lastClicks(g: ReturnType<typeof fixture>, list: Record<string, number>, open?: string, corp: Answer = next) {
  g.check()
  const m: Memory = {}
  const runs: string[] = []
  let first = '', view = ''
  const answer: Answer = d => {
    if (d.side === 'corp') return corp(d)
    const v = decisionView(g, d)
    const a = decide(v, 'hard', m, list).action
    if (!first) {
      first = a.id ?? a.kind
      view = JSON.stringify([v, list])
    }
    if (a.kind === 'run' && a.server) runs.push(a.server)
    return v.actions.indexOf(a)
  }
  try {
    const limit = g.runner.clicks
    for (let i = 0; i < limit && g.runner.clicks; i++) {
      const options = g['clickActions']('runner')
      const action = !i && open ? options.find(o => o.server === open)! :
        options[answer({ side: 'runner', phase: 'action', options })]
      if (!action.exec) break
      play(action.exec(), answer)
    }
  } catch (e) {
    if (!g.winner) throw e
  }
  return { first, view, runs, winner: g.winner }
}

test('Use a run event to fund two paid steals before the Corp scores. Its payout cannot fund the first steal', () => {
  for (const credits of [3, 4]) {
    const g = fixture('nbn_making_news', 'gabriel_santiago_consummate_professional')
    const remote = put(g, 'napd_contract', 'new')
    remote.rememberInstalled()
    remote.counters.advancement = 2
    g.corp.extraPoints = g.goal - 2
    const prize = add(g, 'napd_contract', 'deck')
    g.lookAtTop('corp', [prize], { side: 'runner' })
    play(g.draw('corp', 1))
    add(g, 'dirty_laundry')
    g.runner.credits = credits
    g.runner.extraPoints = g.goal - 4
    g.runner.deck.length = 0
    g.runner.clicks = 2
    const result = lastClicks(g, { napd_contract: 2, hedge_fund: 8 })
    assert.equal(result.winner === 'runner', credits === 4)
    if (credits === 4) {
      assert.equal(result.first, 'dirty_laundry')
      assert.equal(g.runner.credits, 1)
    }
  }
})

// Both cases start at movement. The central attempt already unlocked
// the remote, and the Runner has exactly one click after this decision.
function choices(protect: boolean) {
  const deck = [protect ? 'shock' : 'priority_requisition', 'napd_contract', 'hedge_fund']
  const prize = protect ? 'fetal_ai' : 'project_atlas'
  let seat: string | undefined
  for (const top of deck) {
    const g = fixture('jinteki_replicating_perfection', 'kate_mac_mccaffrey_digital_tinker')
    const remote = put(g, prize, 'new')
    remote.rememberInstalled()
    remote.counters.advancement = 2
    g.corp.extraPoints = g.goal - 2
    g.corp.deck.length = g.runner.deck.length = 0
    for (const id of [...deck.filter(id => id !== top), top]) add(g, id, 'deck')
    add(g, 'sure_gamble')
    add(g, 'sure_gamble')
    g.runner.extraPoints = g.goal - (protect ? 2 : 3)
    g.runner.credits = 4
    g.runner.clicks = 2
    const result = lastClicks(g, Object.fromEntries([...deck, prize].map(t => [t, 1])), 'rd')
    seat ??= result.view
    assert.equal(result.view, seat)
    assert.equal(result.first, protect ? 'jack-out' : 'continue')
    assert.equal(result.winner === 'runner', protect || top !== 'hedge_fund')
  }
}

test('Take a safe blind access that wins immediately or supplies the missing points for a known remote', () => choices(false))

test('Jack out if even one net damage would leave too few cards for the guaranteed winning steal', () => choices(true))

// Two Desperado payments fund the steal from 2₡. Starting with 4₡
// instead, the first payment makes the obligatory 5₡ trash affordable.
test('An extra two credits can make a mandatory trash consume the money for the next steal', () => {
  for (const credits of [2, 4]) {
    const g = fixture('jinteki_replicating_perfection', 'kate_mac_mccaffrey_digital_tinker')
    put(g, 'desperado')
    put(g, 'mumbad_virtual_tour', 'rd').rememberInstalled()
    put(g, 'napd_contract', 'new').rememberInstalled()
    g.runner.credits = credits
    g.runner.extraPoints = g.goal - 2
    g.runner.clicks = 2
    const result = lastClicks(g, { mumbad_virtual_tour: 1, napd_contract: 1, hedge_fund: 8 }, 'rd')
    assert.equal(result.first, credits === 2 ? 'continue' : 'jack-out')
    assert.equal(result.winner, 'runner')
  }
})

test('A speculative HQ attack justifies leaving a costly Archives but not giving up a blind R&D access', () => {
  for (const opening of ['rd', 'archives']) {
    const g = fixture('weyland_consortium_building_a_better_world', 'kate_mac_mccaffrey_digital_tinker')
    put(g, 'hq_interface')
    put(g, 'hq_interface')
    put(g, 'mumbad_virtual_tour', 'archives').rememberInstalled()
    g.corp.deck.length = g.runner.deck.length = 0
    for (const id of ['news_team', 'hedge_fund', 'napd_contract']) add(g, id, 'deck')
    for (const id of ['hedge_fund', 'hedge_fund', 'napd_contract']) add(g, id)
    g.runner.clicks = 2
    g.runner.credits = 8
    const list = { mumbad_virtual_tour: 1, news_team: 1, hedge_fund: 3, napd_contract: 2 }
    // News Team leaves one R&D outcome unresolved. Both steals could
    // still fit the budget. The compulsory Archives trash leaves only 3₡.
    const { first, runs } = lastClicks(g, list, opening)
    assert.equal(first, opening === 'rd' ? 'continue' : 'jack-out')
    assert.deepEqual(runs, ['hq'])
    assert.equal(g.runner.scored.length, opening === 'rd' ? 2 : 1)
  }
})

function chooseRemote(credits: number) {
  let seat: string | undefined
  for (const paid of [true, false]) {
    const g = fixture('jinteki_replicating_perfection', 'kate_mac_mccaffrey_digital_tinker')
    const big = put(g, 'bellona', 'new')
    const small = put(g, 'project_atlas', 'new')
    big.rememberInstalled()
    small.rememberInstalled()
    big.counters.advancement = 3
    g.corp.extraPoints = g.goal - 3
    g.corp.deck.length = g.runner.deck.length = 0
    const deck = ['breaking_news', 'napd_contract']
    for (const id of paid ? deck : deck.reverse()) add(g, id, 'deck')
    g.runner.extraPoints = g.goal - 4
    g.runner.credits = credits
    g.runner.clicks = credits === 3 ? 3 : 2
    const result = lastClicks(g, { bellona: 1, project_atlas: 1, breaking_news: 1, napd_contract: 1 })
    seat ??= result.view
    assert.equal(result.view, seat)
    // At three credits, bank once before running. At four, only
    // the paid two-pointer followed by Atlas can win. At five, a
    // free one-pointer followed by Bellona can also win.
    assert.equal(result.first, credits === 3 ? 'credit' : 'run')
    assert.equal(result.runs[0], 'rd')
    const canWin = paid || credits === 5
    assert.equal(result.winner === 'runner', canWin)
    if (canWin) assert.equal(result.runs[1], paid ? small.server : big.server)
  }
}

test('The first steal determines which of two remotes can supply the remaining points', () => {
  for (const credits of [3, 4, 5]) chooseRemote(credits)
})

test('Stay on a match-point remote when the inner ice is uncertain and R&D offers only a blind single', () => {
  const g = fixture('weyland_consortium_building_a_better_world', 'kate_mac_mccaffrey_digital_tinker')
  const atlas = put(g, 'project_atlas', 'new')
  atlas.counters.advancement = 1
  put(g, 'ice_wall', atlas.server)
  rez(g, 'ice_wall', atlas.server)
  put(g, 'corroder')
  g.runner.clicks = g.runner.credits = 2
  g.corp.extraPoints = g.runner.extraPoints = g.goal - 2
  g.corp.deck.length = 3
  for (const id of ['project_atlas', 'enigma', 'ice_wall']) add(g, id, 'deck')
  // Corroder can pass two of the three unseen ice copies. Enigma
  // would stop the run, but leaving now gives up the advanced Atlas.
  const list = { project_atlas: 2, hedge_fund: 3, ice_wall: 3, enigma: 1 }
  const { winner, runs } = lastClicks(g, list, atlas.server, d => {
    const i = d.options.findIndex(o => o.kind === 'rez')
    return i < 0 ? next(d) : i
  })
  assert.equal(winner, 'runner')
  assert.deepEqual(runs, []) // Finished the opening run.
  assert.equal(g.runner.credits, 0)
})

test('An empty breach can tell the Runner which paid central has the winning card', () => {
  const initial: string[] = []
  for (const site of ['rd', 'hq']) {
    const g = fixture(undefined, 'adam_compulsive_hacker')
    put(g, 'find_the_truth')
    put(g, 'corroder')
    rez(g, 'ice_wall', 'hq')
    rez(g, 'ice_wall', 'rd')
    g.corp.deck.length = g.corp.hand.length = 0
    add(g, site === 'hq' ? 'project_atlas' : 'hedge_fund')
    add(g, site === 'rd' ? 'project_atlas' : 'hedge_fund', 'deck')
    g.runner.credits = 1
    g.runner.clicks = 2
    g.runner.extraPoints = g.goal - 2
    const { view, runs } = lastClicks(g, { project_atlas: 1, hedge_fund: 1, ice_wall: 2 })
    initial.push(view)
    assert.deepEqual(runs, ['archives', site])
    assert.equal(g.winner, 'runner')
  }
  assert.equal(initial[0], initial[1])
})
