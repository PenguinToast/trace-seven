import assert from 'node:assert/strict'
import test from 'node:test'
import { choose, type Memory } from '../../ai.ts'
import { add, fixture, play, put, rez, run, use } from '../rulings/rigCases.ts'
import { hardPilot } from './pilot.ts'

test('Keep draining the Corp or fund a break, but end a self-funding loop even if the Runner earns money', () => {
  for (const income of ['', 'compromised_employee', 'ice_analyzer']) for (const route of ['drain', 'reset', 'locked', 'breaker', 'tags']) {
    if (route === 'breaker' && income !== 'compromised_employee') continue
    if (route === 'tags' && income) continue
    const g = fixture()
    put(g, 'cell_portal', 'rd')
    if (route !== 'drain') rez(g, 'errand_boy', 'rd')
    if (route === 'tags') rez(g, 'virtual_service_agent', 'rd')
    if (route === 'locked') rez(g, 'whirlpool', 'rd')
    rez(g, 'akitaro_watanabe', 'rd')
    const bank = income && put(g, income)
    if (route === 'breaker') put(g, 'gordian_blade')
    for (let i = 0; i < 4; i++) add(g, 'diesel')
    g.corp.credits = 15
    g.runner.credits = 3
    const pilots = { runner: hardPilot(g, 'runner'), corp: hardPilot(g, 'corp') }
    let rezzes = 0
    play(g.makeRun('rd'), d => {
      const i = pilots[d.side](d)
      if (d.options[i].kind === 'rez') assert.ok(++rezzes <= 5)
      return i
    })
    // Errand Boy repays the whole rez. The third trip funds the 6₡
    // break with Compromised Employee. Ice Analyzer's stored credits
    // cannot pay for a break. Neither reward justifies an endless run.
    if (route === 'tags') {
      // Keep going while the Runner loses credits, then stop even as tags accumulate.
      assert.equal(g.runner.credits, 0)
      assert.equal(g.runner.tags, 4)
      assert.equal(rezzes, 4)
    } else assert.equal(rezzes, route === 'drain' ? 5 : income === 'compromised_employee' ? 3 : 2)
    if (bank && income === 'ice_analyzer') assert.equal(bank.counters.credit, rezzes)
    assert.equal(!!g.project('runner').successfulRun, route !== 'reset' && route !== 'tags')
    if (route === 'drain') assert.equal(g.corp.credits, 0)
    if (route === 'breaker') assert.equal(g.runner.credits, 0)
  }
})

test('Decline a repeated access effect if reinstalling it makes no progress, but keep dealing damage', () => {
  for (const damage of [false, true]) for (const reward of ['', 'yakov_erikovich_avdakov', 'alix_t4lb07']) {
    const g = fixture(reward === 'yakov_erikovich_avdakov' ? 'cerebral_imaging_infinite_frontiers' : 'haas_bioroid_precision_design')
    const atlas = put(g, 'project_atlas', 'new'), site = atlas.server!
    const bank = reward && rez(g, reward, reward === 'alix_t4lb07' ? 'new' : site)
    const ice = rez(g, 'drafter', site), upgrade = put(g, 'ganked', site)
    const before = g.corp.credits, power = bank ? bank.counters.power ?? 0 : 0
    run(g, undefined, site)
    if (damage) {
      const prize = add(g, 'project_kusanagi')
      g.move(prize, 'scored')
      prize.counters.agenda = 1
      use(g, prize) // Drafter also deals one net damage on each encounter.
    }
    for (let i = 0; i < 4; i++) add(g, 'diesel')
    g.runner.credits = 0
    // Resume a pre-existing game and reload the Corp's saved memory at each menu.
    let memory: Memory = { turn: g.turn, optionalVisits: [42] }
    const runner = hardPilot(g, 'runner')
    let encounters = 0
    try {
      play(g.breach(site), d => {
        // Keep Atlas as the remaining access while Drafter recovers
        // and reinstalls Ganked! under a new handle.
        if (d.side === 'runner' && d.phase === 'choice') {
          const order = d.options.findIndex(o => o.card === upgrade.uid)
          if (order >= 0) return order
        }
        const i = d.side === 'corp' ? hardPilot(g, 'corp', undefined, memory)(d) : runner(d)
        if (d.side === 'corp') memory = JSON.parse(JSON.stringify(memory))
        if (d.side === 'corp' && d.options[i].card === ice.uid) assert.ok(++encounters <= 5)
        return i
      })
    } catch (e) {
      if (!g.winner) throw e
    }
    assert.equal(encounters, damage ? 5 : 2)
    if (reward === 'yakov_erikovich_avdakov') assert.equal(g.corp.credits - before, 2 * encounters)
    if (bank && reward === 'alix_t4lb07') assert.equal(bank.counters.power - power, encounters)
    if (damage) assert.equal(g.winner, 'corp')
    else assert.ok(g.runner.scored.includes(atlas))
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
