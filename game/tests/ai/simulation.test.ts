import test from 'node:test'
import assert from 'node:assert/strict'
import { choose, type Memory } from '../../ai.ts'
import { observeDecision } from '../../ai/memory.ts'
import { branch, information, sample } from '../../ai/simulation/position.ts'
import { pilot, stats } from '../../ai/simulation/search.ts'
import { Match } from '../../engine.ts'
import { planHeist, type Heist } from '../../heist/model.ts'
import { heistDeal } from '../../heist/setup.ts'
import type { CorpKey } from '../../heist/plans.ts'

const config = { worlds: 3, width: 3, threshold: 1.5, reply: true, support: .67 }

function firstAction(corp: CorpKey, security: 1 | 4, signature = 'jeitinho') {
  const seed = 'simulation-test/' + corp + '/' + security
  const h: Heist = { ...planHeist(signature, security, 5), stage: 3, job: 'hq', corp }
  const d = heistDeal(h, seed)
  const g = new Match(seed + '/hq', d.corp, d.runner, { heist: h, setup: d.setup })
  const memories: Record<'corp' | 'runner', Memory> = { corp: {}, runner: {} }
  for (let i = 0; i < 120; i++) {
    const side = g.actingSeat, v = g.project(side)
    if (side === 'runner' && v.phase === 'action') return { g, m: memories.runner }
    g.apply(side, choose(v, 2, memories[side]))
  }
  throw Error('Did not reach an action window')
}

test('Swapping private cards and renaming a hidden piece leaves the same simulated worlds and action', () => {
  const { g, m } = firstAction('nbn', 1)
  const before = g.project('runner')
  const decide = (view: typeof before) => {
    const x = observeDecision(view, 2, structuredClone(m))
    const info = information(x)!
    const worlds = [0, 1, 2].map(i => sample(x, info, i)!.puzzle)
    const counts = stats()
    const key = pilot(config, counts)(view, structuredClone(m))
    assert.equal(counts.searched, 1)
    const a = view.actions.find(a => a.key === key)!
    return { worlds, pick: [a.kind, a.server, a.id, a.abilityIndex] }
  }
  const original = decide(before)
  // The simulator never receives g. The two real games now disagree on
  // their HQ contents, both deck orders and a hidden remote handle.
  assert.ok(g.corp.hand.length && g.corp.deck.length)
  const hq = g.corp.hand[0], top = g.corp.deck[0]
  hq.zone = 'deck'
  top.zone = 'hand'
  g.corp.hand[0] = top
  g.corp.deck[0] = hq
  g.corp.deck.reverse()
  g.runner.deck.reverse()
  const root = g.servers.flatMap(s => s.root).find(p => !p.faceup && !p.rezzed)!
  assert.ok(root)
  root.uid = 'a different handle'
  assert.deepEqual(decide(g.project('runner')), original)
  assert.equal(information(observeDecision(g.project('omni'), 2, {})), undefined)
})

test('Commander branches keep the granted agenda, public score and real turn progression without touching the original', () => {
  for (const faction of ['jinteki', 'weyland', 'nbn', 'hb'] as const) {
    const { g, m } = firstAction(faction, 4)
    const view = g.project('runner'), immutable = structuredClone(view)
    const x = observeDecision(view, 2, structuredClone(m)), info = information(x)!
    assert.ok(info)
    const world = sample(x, info, 0)!
    const a = branch(x, world)!, b = branch(x, world)!
    assert.ok(a && b)
    assert.equal(a.synthetic.corp.scored[0].id, 'superconducting_hub')
    assert.equal(a.synthetic.corp.points, view.corp.points)
    assert.equal(a.synthetic.corp.identity.id, view.corp.identity.id)
    assert.deepEqual(a.synthetic.heist?.systems, view.heist?.systems)
    const credit = view.actions.find(f => f.kind === 'credit')!
    a.g.apply('runner', a.resolve(credit)!.key)
    assert.equal(a.g.runner.credits, view.runner.credits + 1)
    assert.equal(b.g.runner.credits, view.runner.credits)
    const memory = { corp: {} as Memory, runner: a.mem }
    for (let i = 0; i < 150 && a.g.active === 'runner' && !a.g.winner; i++) {
      const side = a.g.actingSeat
      a.g.apply(side, choose(a.g.project(side), 2, memory[side]))
    }
    assert.equal(a.g.active, 'corp')
    assert.equal(a.g.turn, view.turn + 1)
    assert.equal(a.g.winner, undefined)
    assert.deepEqual(view, immutable)
    assert.deepEqual(g.project('runner'), immutable)
    assert.deepEqual(b.g.project('runner'), b.synthetic)
  }
})

test('A Runner-owned scored Jeitinho and a hosted program survive branch reconstruction', () => {
  const { g, m } = firstAction('hb', 1, 'chisel')
  const card = [...g.runner.deck, ...g.runner.hand].find(p => p.id === 'chisel')!
  const host = g.servers.flatMap(s => s.ice)[0]
  assert.ok(card && host)
  g.detach(card)
  card.zone = 'installed'
  g.rig.push(card)
  card.faceup = true
  card.host = host
  card.counters.virus = 2
  const x = observeDecision(g.project('runner'), 2, m)
  const a = branch(x, sample(x, information(x)!, 0)!)!
  const copy = a.g.rig.find(f => f.id === 'chisel')!
  assert.equal(copy.host?.server, host.server)
  assert.equal(copy.counters.virus, 2)
  copy.counters.virus++
  assert.equal(card.counters.virus, 2)

  const second = firstAction('jinteki', 1)
  const j = second.g.runner.hand.find(p => p.id === 'jeitinho')!
  second.g.move(j, 'scored')
  second.g.check()
  const y = observeDecision(second.g.project('runner'), 2, second.m)
  const b = branch(y, sample(y, information(y)!, 0)!)!
  assert.ok(b.g.runner.scored.some(p => p.id === 'jeitinho' && p.owner === 'runner'))
  assert.equal(b.g.runner.points, second.g.runner.points)
  assert.equal(b.g.runner.deck.length, second.g.runner.deck.length)
})

test('An unsupported position falls back to exactly the shared policy and its seat memory', () => {
  const { g, m } = firstAction('jinteki', 1)
  const v = g.project('runner')
  delete v.decklist
  const expected = structuredClone(m), actual = structuredClone(m)
  const counts = stats()
  assert.equal(pilot(config, counts)(v, actual), choose(v, 2, expected))
  assert.deepEqual(actual, expected)
  assert.equal(counts.searched, 0)
  assert.equal(counts.changed, 0)
})
