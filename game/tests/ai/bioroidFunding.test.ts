import assert from 'node:assert/strict'
import test from 'node:test'
import { decide, type Memory } from '../../ai.ts'
import { runServer } from '../../ai/shared.ts'
import { add, fixture, next, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

test('Reserve Overclock for inner ice, but block a possible Brân install when both breaks are affordable', () => {
  for (const [pool, expectedClicks] of [[4, 2], [12, 0]]) {
    const g = fixture()
    rez(g, 'sleipnir', 'rd')
    rez(g, 'bran_1_0', 'rd')
    add(g, 'hedge_fund') // Could be ice from the Runner’s perspective.
    put(g, 'curupira')
    put(g, 'sang_kancil')
    g.runner.credits = pool
    const memory: Memory = { turn: g.turn, runCard: 'overclock' }
    let clicks = 0
    play(g.play(add(g, 'overclock')), d => {
      if (d.side !== 'runner') return next(d)
      const v = decisionView(g, d)
      const a = v.actions.find(t => runServer(t) === 'rd') ?? decide(v, 'medium', memory).action
      if (a.kind === 'runner-ability' && a.id === 'bran_1_0') clicks++
      return v.actions.indexOf(a)
    })
    assert.equal(clicks, expectedClicks)
    assert.ok(g.project('runner').centralRuns?.includes('rd'))
  }
})
