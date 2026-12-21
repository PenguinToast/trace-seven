import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { run, routeOdds } from '../../ai/runner/runs.ts'
import { fixture, put } from '../rulings/rigCases.ts'
import { decisionView } from './pilot.ts'

function exposed(...guards: string[]) {
  const g = fixture('weyland_consortium_building_a_better_world', 'noise_hacker_extraordinaire')
  const ag = put(g, 'project_atlas', 'new')
  ag.rememberInstalled()
  const list: Record<string, number> = { project_atlas: 1, hedge_fund: 8 }
  for (const id of guards) {
    put(g, id, ag.server!).rememberInstalled()
    list[id] = (list[id] ?? 0) + 1
  }
  if (guards.includes('ice_wall')) put(g, 'corroder')
  g.runner.extraPoints = g.goal - 2
  g.runner.clicks = 1
  return (corp: number, runner: number, win: boolean) => {
    g.corp.credits = corp
    g.runner.credits = runner
    g.check()
    const v = decisionView(g, { side: 'runner', phase: 'action', options: g['clickActions']('runner') })
    const x = context(v, 'hard', {}, list), site = x.server(ag.server!)!
    assert.equal(routeOdds(x, site)?.steal, Number(win))
    assert.equal(!!run(x, site).prize, win)
    assert.ok(site.root.every(f => !f.rezzed))
  }
}

test('Rez costs, the access trace and the steal tax all share the same defending bank', () => {
  const check = exposed('ash_2x3zb9cy', 'red_herrings')
  check(2, 5, true)
  check(3, 8, false)
  check(3, 9, true)
  check(4, 9, false)
  check(4, 10, true)
})

test('Copies stack only if both are funded and a last-click lock needs its full rez cost', () => {
  const check = exposed('red_herrings', 'red_herrings', 'strongbox')
  check(1, 5, true)
  check(2, 9, false)
  check(2, 10, true)
  check(3, 20, false)
})

test('Declining one of two known ice can fund a stronger defense than rezzing both', () => {
  const check = exposed('ice_wall', 'ice_wall', 'red_herrings')
  check(1, 5, true)
  check(2, 5, false)
  check(2, 6, true)
})

test('Rezzing a known grid first can discount the other upgrades or strengthen their trace', () => {
  const bay = exposed('ash_2x3zb9cy', 'red_herrings', 'breaker_bay_grid')
  bay(0, 8, false)
  bay(0, 9, true)
  const grid = exposed('ash_2x3zb9cy', 'rutherford_grid')
  grid(2, 5, false)
  grid(2, 6, true)
})
