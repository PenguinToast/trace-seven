import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { run } from '../../ai/runner/runs.ts'
import { skip } from '../../ai/shared.ts'
import { derez } from '../../engine/cards/shared/extras.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { hardPilot } from './pilot.ts'

function reachable(g: ReturnType<typeof fixture>) {
  const x = context(g.project('runner'), 'hard', {})
  return run(x, x.server('hq')!) !== skip
}

test('Hush removes click and credit break abilities but leaves the printed stops live', () => {
  for (const id of ['hakarl_1_0', 'bran_1_0', 'n_pot']) {
    const g = fixture()
    add(g, 'offworld_office')
    rez(g, id)
    assert.ok(reachable(g), id)
    put(g, 'hush')
    assert.ok(!reachable(g), id)
  }
})

test('A known derezzed wall blocks a run only while the Corp can rez it. Keep the hosted answer on run start', () => {
  const g = fixture(), prize = add(g, 'offworld_office')
  const ice = rez(g, 'palisade')
  play(derez(g, ice))
  assert.ok(!reachable(g))
  g.corp.credits = 0
  assert.ok(reachable(g))
  play(g.rez(ice, Infinity))
  const botulus = put(g, 'botulus')
  put(g, 'knickknack_obrian')
  assert.ok(reachable(g))
  play(g.makeRun('hq'), hardPilot(g, 'runner'))
  assert.equal(botulus.zone, 'installed')
  assert.ok(g.runner.scored.includes(prize))
})

test('Decline an encounter bypass when only a decoder break prevents a tag that would stop access', () => {
  const g = fixture(), prize = add(g, 'offworld_office')
  rez(g, 'b_1001', 'new')
  rez(g, 'virtual_service_agent')
  put(g, 'sang_kancil')
  const bypass = put(g, 'malandragem')
  const list = { b_1001: 1, virtual_service_agent: 1, offworld_office: 3 }
  for (const credits of [0, 1]) {
    g.runner.credits = credits
    const x = context(g.project('runner'), 'hard', {}, list)
    assert.equal(run(x, x.server('hq')!) !== skip, credits === 1)
  }
  const runner = hardPilot(g, 'runner', list), corp = hardPilot(g, 'corp')
  play(g.makeRun('hq'), d => (d.side === 'runner' ? runner : corp)(d))
  assert.ok(g.runner.scored.includes(prize))
  assert.equal(g.runner.tags, 0)
  assert.ok(bypass.counters.power)
})
