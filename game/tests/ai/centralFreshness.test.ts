import assert from 'node:assert/strict'
import test from 'node:test'
import type { Memory } from '../../ai.ts'
import { observeDecision } from '../../ai/memory.ts'
import { run } from '../../ai/runner/runs.ts'
import { add, fixture, play, put } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

function position() {
  const g = fixture()
  const list = { project_vitruvius: 2, hedge_fund: 9, ice_wall: 1 }
  add(g, 'project_vitruvius')
  add(g, 'project_vitruvius', 'deck')
  add(g, 'hedge_fund', 'deck')
  add(g, 'ice_wall', 'deck')
  const m: Memory = {}
  const read = () => observeDecision(decisionView(g, {
    phase: 'action', side: 'runner', options: g['clickActions']('runner'),
  }), 'hard', m, list)
  const breach = () => play(g.makeRun('rd'), hardPilot(g, 'runner', list, m))
  return { g, read, breach }
}

test('A Corp draw or shuffle during the Runner turn can reopen a retained R&D access', () => {
  for (const shuffle of [false, true]) {
    const { g, breach, read } = position()
    breach()
    const old = read()
    assert.ok(run(old, old.server('rd')!).score < 0)
    if (shuffle) g.shuffle('corp')
    else play(g.draw('corp', 1))
    const next = read()
    assert.ok(run(next, next.server('rd')!).score > 0)
  }
})

test('After a mandatory draw, discount the retained R&D prefix and the known part of HQ', () => {
  const { g, breach, read } = position()
  put(g, 'r_d_interface')
  breach()
  g.turn++
  g.flags = {}
  play(g.draw('corp', 1))
  const x = read()
  assert.deepEqual(x.opponent?.held, ['ice_wall'])
  assert.deepEqual(x.rd, ['hedge_fund'])
  const blind = { ...x, rd: [], opponent: { ...x.opponent!, held: [] } }
  for (const pile of ['hq', 'rd']) {
    const site = x.server(pile)!
    assert.ok(run(x, site).score < run(blind, site).score)
  }
})

test('Installing unknown ice cannot consume a revealed HQ agenda', () => {
  const { g, read } = position()
  const agenda = g.corp.hand[0]
  play(g.draw('corp', 1))
  const ice = g.corp.hand.find(t => t.id === 'ice_wall')!
  g.revealCards('corp', [agenda, ice])
  assert.equal(read().opponent!.held!.length, 2)
  play(g.install(ice, 'rd', Infinity))
  const next = read()
  assert.deepEqual(next.opponent?.held, [agenda.id])
  assert.equal(run(next, next.server('hq')!).prize, 2)
  play(g.install(agenda, 'new'))
  assert.ok(!read().opponent?.held?.length)
})

test('A breach that reaches one fresh card past a known miss is still worth a fresh single', () => {
  const { g, read } = position()
  const score = (x: ReturnType<typeof read>, pile: string) => run(x, x.server(pile)!).score
  add(g, 'hedge_fund')
  const blind = read()
  put(g, 'r_d_interface')
  put(g, 'hq_interface')
  const wide = read()
  const partlyKnown = {
    ...wide, rd: ['hedge_fund'],
    opponent: { ...wide.opponent!, held: ['hedge_fund'] },
  }
  for (const pile of ['hq', 'rd']) {
    // HQ contains two cards. R&D has a known top but no information
    // about its second. In each case the breach reaches one new card.
    assert.ok(score(partlyKnown, pile) >= score(blind, pile) - 0.01)
    assert.ok(score(partlyKnown, pile) < score(wide, pile))
  }
})

test('Before passing, a fresh top access gains urgency over a random HQ card', () => {
  const { g, read } = position()
  for (let i = 0; i < 4; i++) add(g, 'corroder')
  const preference = (clicks: number, id = '') => {
    g.runner.clicks = clicks
    const x = read()
    return run(x, x.server('rd')!, id).score - run(x, x.server('hq')!).score
  }
  assert.ok(preference(1) > preference(4))
  assert.ok(Math.abs(preference(1, 'showing_off') - preference(4, 'showing_off')) < 0.01)
})
