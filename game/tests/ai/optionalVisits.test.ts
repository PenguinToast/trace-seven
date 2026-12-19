import assert from 'node:assert/strict'
import test from 'node:test'
import { choose, type Memory } from '../../ai.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { hardPilot } from './pilot.ts'

test('Cell Portal drains the Corp, but either seat can end a self-funding cycle', () => {
  for (const route of ['portal', 'income', 'locked']) {
    const g = fixture()
    put(g, 'cell_portal', 'rd')
    if (route !== 'portal') rez(g, 'errand_boy', 'rd')
    if (route === 'locked') rez(g, 'whirlpool', 'rd')
    rez(g, 'akitaro_watanabe', 'rd')
    for (let i = 0; i < 4; i++) add(g, 'diesel')
    g.corp.credits = 9
    const pilots = { runner: hardPilot(g, 'runner'), corp: hardPilot(g, 'corp') }
    let rezzes = 0
    play(g.makeRun('rd'), d => {
      const i = pilots[d.side](d)
      if (d.options[i].kind === 'rez') assert.ok(++rezzes <= 3)
      return i
    })
    // Without income the Runner passes after bankrupting the Corp.
    // If locked in by Whirlpool, the Corp eventually lets them pass.
    assert.equal(rezzes, route === 'portal' ? 3 : 2)
    assert.equal(!!g.project('runner').successfulRun, route !== 'income')
  }
})

test('Pass when a paid ability keeps returning to the same window, even across a saved decision', () => {
  const g = fixture()
  const source = put(g, 'coalescence')
  const v = g.project('runner')
  v.phase = v.window = 'response'
  let memory: Memory = {}
  function visit(i: number) {
    // Model an income ability whose nested cost and refund cancel out.
    // Each new window has a fresh offer and log.
    v.actions = [
      { kind: 'ability', card: source.uid, abilityMode: 'gain', label: 'Gain', key: 'use' + i },
      { kind: 'continue', label: 'Pass priority', key: 'pass' + i },
    ]
    v.logCount = i
    return choose(v, 'hard', memory)
  }
  assert.equal(visit(1), 'use1')
  assert.equal(visit(2), 'use2')
  memory = JSON.parse(JSON.stringify(memory))
  assert.equal(visit(3), 'pass3')
  v.turn++
  assert.equal(visit(4), 'use4')
  for (let i = 5; i <= 25; i++) {
    v.rig[0].counters = { power: i }
    assert.equal(visit(i), 'use' + i)
  }
  assert.ok(memory.optionalVisits!.length <= 16)
})

test('A combined Corp menu can escape a paid ability cycle even without a pass button', () => {
  const g = fixture()
  const asset = rez(g, 'cybersand_harvester', 'new')
  asset.counters.credit = 4
  g.active = 'corp'
  g.corp.credits = 1
  const v = g.project('corp')
  v.phase = 'action'
  v.window = 'response'
  const memory: Memory = {}
  for (const clicks of [1, 0]) {
    v.corp.clicks = clicks
    const leave = clicks ? 'credit' : 'end-turn'
    v.actions = [
      { kind: 'ability', card: asset.uid, key: 'use', label: 'Collect' },
      { kind: leave, key: leave, label: leave },
    ]
    // Simulate a nested effect restoring the asset and its balance.
    assert.equal(choose(v, 'medium', memory), 'use')
    assert.equal(choose(v, 'medium', memory), 'use')
    assert.equal(choose(v, 'medium', memory), leave)
  }
})

test('Either seat can leave an optional cycle without changing ambiguous or scripted answers', () => {
  for (const side of ['corp', 'runner'] as const) {
    const v = fixture().project(side)
    v.phase = 'choice'
    v.actions = [true, false].map(answer => ({
      kind: 'choice', answer, pickPurpose: 'optional', label: String(answer), key: String(answer),
    }))
    const memory: Memory = {}
    for (const prompt of ['First?', 'Second?', 'First?', 'Second?']) {
      v.prompt = prompt
      assert.equal(choose(v, 'medium', memory), 'true')
    }
    v.prompt = 'First?'
    assert.equal(choose(v, 'medium', memory), 'false')
    assert.equal(choose(v, 'medium', memory, undefined, false), 'true')
    for (const a of v.actions) delete a.pickPurpose
    assert.equal(choose(v, 'medium', memory), 'true')
  }
})
