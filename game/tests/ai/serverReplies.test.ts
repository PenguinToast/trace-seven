import assert from 'node:assert/strict'
import test from 'node:test'
import { decide, type Memory } from '../../ai.ts'
import { fixture, next, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

function opening(boost: number, target = 'napd_contract', mandatory = false) {
  const g = fixture('weyland_consortium_building_a_better_world', 'noise_hacker_extraordinaire')
  const first = put(g, 'project_atlas', 'new')
  const second = put(g, target, 'new')
  first.rememberInstalled()
  second.rememberInstalled()
  const ash = rez(g, 'ash_2x3zb9cy', first.server)
  rez(g, 'bastion', first.server)
  put(g, 'enigma', second.server)
  put(g, 'corroder')
  if (mandatory) put(g, 'neutralize_all_threats')
  g.corp.credits = 4
  g.runner.credits = 8
  g.runner.clicks = 2
  g.runner.extraPoints = g.goal - 2
  g.check()
  const list = { project_atlas: 1, [target]: 1, ash_2x3zb9cy: 1, bastion: 1, enigma: 1, hedge_fund: 8 }
  const memory: Memory = {}
  const pilot = hardPilot(g, 'runner', list, memory)
  const bids: number[] = []
  const offer = () => {
    const options = g['clickActions']('runner')
    const v = decisionView(g, { side: 'runner', phase: 'action', options })
    const pick = decide(v, 'hard', memory, list)
    const act = () => play(options[v.actions.indexOf(pick.action)].exec!(), d => {
      if (d.side === 'runner') {
        const i = pilot(d)
        if (d.traceBid) bids.push(Number(d.options[i].mode))
        return i
      }
      if (d.traceBid) return d.options.findIndex(o => Number(o.mode) === boost)
      const rez = d.options.findIndex(o => o.kind === 'rez')
      return rez >= 0 ? rez : next(d)
    })
    return { pick, act }
  }
  const start = offer()
  return { g, first, second, ash, start, offer, bids }
}

test('Force a win when the Corp cannot fund both the access trace and a stop on another server', () => {
  for (let boost = 0; boost <= 4; boost++) {
    const { g, first, second, ash, start, offer, bids } = opening(boost)
    assert.equal(start.pick.action.server, first.server)
    assert.deepEqual(new Set(start.pick.itinerary?.goals), new Set([first.server, second.server]))
    // Corroder pays three for Bastion. Five can tie a low trace.
    if (boost < 2) {
      assert.throws(start.act, () => g.winner === 'runner')
      assert.deepEqual(bids, [4 + boost])
      assert.ok(g.runner.scored.includes(first))
    } else {
      // A second trip through Bastion plus trashing Ash costs six.
      // Save the NAPD fee. The Corp can no longer rez Enigma.
      start.act()
      assert.deepEqual(bids, [0])
      assert.equal(ash.zone, 'installed')
      const finish = offer()
      assert.equal(finish.pick.action.server, second.server)
      assert.throws(finish.act, () => g.winner === 'runner')
      assert.ok(g.runner.scored.includes(second))
    }
  }
})

test('A mandatory first trash removes the option to reserve the second steal fee', () => {
  const { start } = opening(4, 'napd_contract', true)
  assert.equal(start.pick.itinerary, undefined)
})

test('Keep the ordinary trash when removing the restriction still funds the winning return', () => {
  const { g, second, ash, start, offer } = opening(4, 'corporate_war')
  start.act()
  assert.equal(ash.zone, 'discard')
  assert.throws(offer().act, () => g.winner === 'runner')
  assert.ok(g.runner.scored.includes(second))
})
