import assert from 'node:assert/strict'
import test from 'node:test'
import { serverDefense } from '../../ai/corp/defense.ts'
import { observeDecision } from '../../ai/memory.ts'
import { run } from '../../ai/runner/runs.ts'
import { skip } from '../../ai/shared.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'

test('Only a decoder prevents the pass tag even when another program can break for free', () => {
  const g = fixture()
  const ice = rez(g, 'virtual_service_agent', 'rd')
  function quote(punish: boolean) {
    const v = g.project('corp')
    v.decklist = { hedge_fund: 6, end_of_the_line: punish ? 2 : 0, virtual_service_agent: 1 }
    const x = observeDecision(v, 'hard', {}, { buzzsaw: 1, botulus: 1, sure_gamble: 8 })
    return serverDefense(x, x.server('rd')!, 0).tax
  }
  const bot = put(g, 'botulus', undefined, d => d.options.findIndex(o => o.card === ice.uid))
  assert.ok(bot.counters.virus)
  assert.equal(quote(false), 0)
  assert.equal(quote(true), 3)
  put(g, 'buzzsaw')
  assert.equal(quote(true), 1)
})

test('A tag can buy a second run only if the tag spender is funded on another server', () => {
  const g = fixture()
  const source = put(g, 'b_1001', 'new')
  put(g, 'virtual_service_agent', source.server)
  put(g, 'virtual_service_agent', 'rd')
  function quote(id: string, bank: number) {
    const v = g.project('corp')
    v.decklist = { b_1001: 1, virtual_service_agent: 2, end_of_the_line: 2 }
    const x = observeDecision(v, 'hard', {}, { buzzsaw: 1, sure_gamble: 8 })
    return serverDefense(x, x.server(id)!, bank)
  }
  const solo = quote('rd', 2)
  assert.deepEqual(quote(source.server!, 3), solo)
  const backed = quote('rd', 3)
  assert.ok(backed.tax > solo.tax)
  assert.equal(backed.paid, 3)
  put(g, 'buzzsaw')
  assert.equal(quote('rd', 3).paid, 2)
})

test('A visible tag spender can stop every pass-tag run except an attack on its own server', () => {
  const g = fixture()
  const source = put(g, 'b_1001', 'new')
  rez(g, 'virtual_service_agent', 'hq')
  rez(g, 'virtual_service_agent', source.server!)
  add(g, 'hedge_fund')
  g.runner.credits = 12
  function quote(server: string) {
    const x = observeDecision(g.project('runner'), 'hard', {}, { b_1001: 1, virtual_service_agent: 2, hedge_fund: 9 })
    return run(x, x.server(server)!)
  }
  assert.notEqual(quote('hq'), skip)
  play(g.rez(source, Infinity))
  assert.equal(quote('hq'), skip)
  assert.notEqual(quote(source.server!), skip)
  put(g, 'buzzsaw')
  assert.notEqual(quote('hq'), skip)
})

test('A rez tag pays for a stop only on the first approach, even with a fracter installed', () => {
  const g = fixture()
  const ice = put(g, 'ping', 'rd')
  put(g, 'b_1001', 'new')
  put(g, 'cleaver')
  function bank() {
    const v = g.project('corp')
    v.decklist = { b_1001: 1, ping: 1, end_of_the_line: 2 }
    const x = observeDecision(v, 'hard', {}, { cleaver: 1, sure_gamble: 8 })
    return serverDefense(x, x.server('rd')!, 3).paid
  }
  assert.equal(bank(), 3)
  play(g.rez(ice, Infinity))
  assert.equal(bank(), 0)
})
