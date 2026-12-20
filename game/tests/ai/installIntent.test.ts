import assert from 'node:assert/strict'
import test from 'node:test'
import type { Memory } from '../../ai.ts'
import { observeDecision } from '../../ai/memory.ts'
import { rememberIntent } from '../../ai/intent.ts'
import type { InstallChoice } from '../../ai/shared.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

function install(g: ReturnType<typeof fixture>, id: string, installChoice: InstallChoice) {
  const f = add(g, id)
  const list = { enigma: 2, hedge_fund: 8 }, m: Memory = {}
  const options = g['clickActions']('runner')
  const v = decisionView(g, { side: 'runner', phase: 'action', options })
  const action = v.actions.find(t => t.kind === 'play' && t.card === f.uid)!
  rememberIntent(observeDecision(v, 'hard', m, list, true), { action, score: 1, reason: '', installChoice }, m)
  const copy: Memory = JSON.parse(JSON.stringify(m))
  play(options[v.actions.indexOf(action)].exec!(), hardPilot(g, 'runner', list, copy))
  assert.equal(copy.intent, undefined)
  return f
}

test('Installation marks or hosts on the planned physical ice among identical copies', () => {
  const g = fixture()
  rez(g, 'enigma', 'rd')
  const inner = rez(g, 'enigma', 'hq')
  const f = install(g, 'femme_fatale', { card: inner.uid })
  assert.equal(f.marks[inner.uid], 1)
  assert.equal(install(g, 'parasite', { card: inner.uid }).host, inner)
})

test('Install choices follow the funded power and server, falling back on a changed menu', () => {
  const g = fixture()
  rez(g, 'enigma', 'rd')
  const power = install(g, 'atman', { power: 3 })
  assert.equal(power.counters.power, 3)
  const server = install(g, 'cyber_cypher', { server: 'hq' })
  assert.equal(server.marks['server:hq'], 1)
  const fallback = install(g, 'cyber_cypher', { server: 'removed' })
  assert.equal(fallback.marks['server:rd'], 1)
})

test('Fund two installs so weakening one guard lets a single breaker pass both and pay to steal', () => {
  const g = fixture()
  const agenda = put(g, 'napd_contract', 'new')
  agenda.faceup = true
  const wall = rez(g, 'wall_of_static', agenda.server!)
  rez(g, 'enigma', agenda.server!)
  put(g, 'grimoire')
  const virus = add(g, 'parasite')
  const breaker = add(g, 'atman')
  g.runner.clicks = 4
  g.runner.credits = 12
  g.runner.extraPoints = g.goal - 2
  g.check()
  const choose = hardPilot(g, 'runner', { napd_contract: 1, wall_of_static: 1, enigma: 1 })
  assert.throws(() => {
    for (let i = 0; i < 4; i++) {
      const options = g['clickActions']('runner')
      play(options[choose({ options, phase: 'action', side: 'runner' })].exec!(), choose)
    }
  }, () => g.winner === 'runner')
  assert.equal(virus.host, wall)
  assert.equal(breaker.counters.power, 2)
  assert.equal(g.runner.credits, 0)
})
