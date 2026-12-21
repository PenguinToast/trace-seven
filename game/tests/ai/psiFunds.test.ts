import assert from 'node:assert/strict'
import test from 'node:test'
import { decide } from '../../ai.ts'
import { positionBudget, view } from '../../engine/replayBoard.ts'
import { add, fixture, next, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

test('Before success, deny the only bid that leaves a winning steal payable with success income', () => {
  for (const [payout, bid, override] of [
    [true, 0, false], [true, 1, false], [true, 2, false],
    [true, 0, true], [false, 0, false],
  ] as const) {
    const g = fixture()
    const gate = rez(g, 'caprice_nisei', 'new')
    put(g, 'napd_contract', gate.server)
    if (payout) put(g, 'desperado')
    g.corp.credits = 1
    g.runner.credits = 3
    g.runner.clicks = 0
    g.runner.extraPoints = g.goal - 2
    g.check()
    let checked = false
    try {
      play(g.makeRun(gate.server!), d => {
        if (d.psiBid && d.side === 'corp') {
          checked = true
          const v = decisionView(g, d)
          assert.equal(v.psiBid!.available!.runner, 3)
          const pick = decide(v, 'hard', {}, { desperado: 1 }, true, 0)
          assert.equal(pick.action.mode, Number(payout))
          return override ? 0 : v.actions.indexOf(pick.action)
        }
        if (d.psiBid) return bid
        if (d.phase === 'access') {
          const steal = d.options.findIndex(o => o.access === 'steal')
          return steal >= 0 ? steal : d.options.findIndex(o => o.access === 'leave')
        }
        return next(d)
      })
    } catch (e) { if (!g.winner) throw e }
    assert.ok(checked)
    // Only the counterfactual 0/0 with Desperado reaches four credits.
    assert.equal(g.winner === 'runner', override)
  }
})

test('A payout to a locked pool cannot turn a matched bid into a winning steal', () => {
  const g = fixture('weyland_consortium_building_a_better_world', 'noise_hacker_extraordinaire')
  rez(g, 'caprice_nisei', 'hq')
  const prize = add(g, 'bellona')
  put(g, 'desperado')
  const event = add(g, 'aircheck')
  g.runner.extraPoints = g.goal - 3
  g.corp.credits = 1
  g.check()
  const a = g['clickActions']('runner').find(t => t.card === event.uid)!
  let accessed = false
  play(a.exec!(), d => {
    if (d.psiBid && d.side === 'corp') {
      const v = decisionView(g, d)
      assert.equal(v.psiBid!.available!.runner, 4)
      assert.equal(decide(v, 'hard', {}, { desperado: 1, aircheck: 1 }, true, 0).action.mode, 0)
    }
    if (d.psiBid) return 0
    if (d.phase === 'access') {
      if (d.focus === prize) {
        accessed = true
        assert.ok(!d.options.some(o => o.access === 'steal'))
      }
      return d.options.findIndex(o => o.access === 'leave')
    }
    return next(d)
  })
  assert.ok(accessed)
})

test('Both seats defend against the legal bids when a current caps the contest despite ample cash', () => {
  const g = fixture()
  const gate = rez(g, 'caprice_nisei', 'new')
  put(g, 'project_atlas', gate.server).faceup = true
  const current = add(g, 'government_investigations')
  g.move(current, 'other')
  current.marks.resolving = 1
  g.runner.extraPoints = g.goal - 2
  g.check()
  let rounds = 0
  play(g.makeRun(gate.server!), d => {
    if (!d.psiBid) return next(d)
    const v = decisionView(g, d)
    assert.ok(view(JSON.parse(JSON.stringify(v)), positionBudget()))
    assert.deepEqual(v.actions.map(a => a.mode), [0, 1])
    // The threat of a nonexistent opposing 2 previously made a
    // matching bid of 1 almost disappear from the Runner's mix.
    const list: Record<string, number> = d.side === 'corp'
      ? { government_investigations: 1 } : { project_atlas: 1, caprice_nisei: 1 }
    const bids = [0.25, 0.75].map(roll => decide(v, 'hard', {}, list, true, roll).action.mode)
    assert.deepEqual(bids, [0, 1])
    return rounds++
  })
  assert.equal(rounds, 2)
})
