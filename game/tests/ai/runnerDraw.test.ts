import assert from 'node:assert/strict'
import test from 'node:test'
import { decide, type Memory } from '../../ai.ts'
import { setup, opening } from '../../ai/runner/setup.ts'
import { drawOffers, drawnContext } from '../../ai/dig.ts'
import { context } from '../../ai/context.ts'
import { rank } from '../../ai/policy.ts'
import { drawForPressure } from '../../ai/runner/draw.ts'
import { run } from '../../ai/runner/runs.ts'
import { ambushBuffer } from '../../ai/runner/targets.ts'
import { add, fixture, put } from '../rulings/rigCases.ts'

function decision(g: ReturnType<typeof fixture>, opponent: Record<string, number>) {
  g['current'] = { side: 'runner', phase: 'action', options: [...g['basics']('runner')] }
  return context(g.project('runner'), 'hard', {}, opponent)
}

test('A stranded Runner draws for events only while enough remain and tag removal is out of reach', () => {
  const g = fixture()
  g.runner.credits = 0
  g.runner.clicks = g.runner.tags = 1
  add(g, 'carmen')
  add(g, 'unity')
  g.runner.deck = []
  for (const id of ['jailbreak', 'cleaver', 'mayfly', 'marjanah']) add(g, id, 'deck')
  const pick = () => {
    const { v } = decision(g, {})
    v.decklist = { carmen: 1, unity: 1, jailbreak: 1, cleaver: 1, mayfly: 1, marjanah: 1 }
    v.actions = v.actions.filter(a => a.kind === 'credit' || a.kind === 'draw')
    return rank(context(v, 'hard', {}, { hedge_fund: 3 }))!.action.kind
  }
  assert.equal(pick(), 'draw')
  g.runner.clicks = 3
  assert.equal(pick(), 'credit')
  g.runner.clicks = 1
  g.move(g.runner.deck.find(t => t.id === 'jailbreak')!, 'discard')
  assert.equal(pick(), 'credit')
})

test('A run event can use the last safe card unless it draws before access', () => {
  function needsCard(event: string) {
    const g = fixture()
    add(g, 'unity')
    add(g, event)
    return !!drawForPressure(decision(g, { fujii_asset_retrieval: 1 }))
  }
  assert.equal(needsCard('tailgate'), true)
  assert.equal(needsCard('jailbreak'), false)
})

test('Drawing closes a grip-dependent score from HQ only while the Corp can afford it', () => {
  const g = fixture()
  add(g, 'carmen')
  add(g, 'unity')
  g.runner.clicks = 1
  const need = () => drawForPressure(decision(g, { blood_in_the_water: 1 }))
  g.corp.credits = 1
  assert.equal(need(), undefined)
  g.corp.credits = 2
  assert.ok(need())
  add(g, 'blood_in_the_water', 'discard').faceup = true
  assert.equal(need(), undefined)
})

test('A thin grip can challenge a trap-free remote, accounting for damage on nonwinning steals', () => {
  const g = fixture()
  const root = put(g, 'offworld_office', 'new')
  root.counters.advancement = 2
  add(g, 'unity')
  function check(list: Record<string, number>) {
    const x = decision(g, list)
    const s = x.server(root.server)!
    return { need: ambushBuffer(x, s), value: run(x, s).score }
  }
  const safe = check({ offworld_office: 2 })
  assert.equal(safe.need, 0)
  assert.ok(safe.value > 6)
  assert.ok(check({ urtica_cipher: 1 }).value < 0)
  assert.equal(check({ fujii_asset_retrieval: 1 }).need, 2)
  g.runner.extraPoints = g.project('runner').runner.goal - 1
  g.check()
  assert.equal(check({ fujii_asset_retrieval: 1 }).need, 0)
  assert.equal(check({ urtica_cipher: 1 }).need, 4)
})

test('The first paid basic draw earns a credit once in real and projected turns', () => {
  const g = fixture()
  put(g, 'symmetrical_visage')
  for (let i = 0; i < 4; ++i) add(g, 'diesel')
  g.runner.credits = 1
  g.runner.clicks = 3
  const { v } = decision(g, {})
  v.actions = v.actions.filter(a => a.kind === 'draw' || a.kind === 'credit')
  const list = { hedge_fund: 3 }
  const memory: Memory = {}
  const x = context(v, 'hard', memory, list)
  const first = drawOffers(x, 3)[0]
  assert.equal(first.credits, 1)
  assert.equal(drawOffers(drawnContext(x, first, []), 2)[0].credits, 0)
  const draw = setup(x).find(m => m.label === 'draw')!
  assert.equal(draw.step(draw.step(opening(x))!)!.credits, 2)
  assert.equal(decide(v, 'hard', memory, list).action.kind, 'draw')
  assert.equal(decide(v, 'hard', memory, list).action.kind, 'credit')
  v.turn++
  assert.equal(decide(v, 'hard', memory, list).action.kind, 'draw')
})
