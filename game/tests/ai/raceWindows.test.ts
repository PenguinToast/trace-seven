import assert from 'node:assert/strict'
import test from 'node:test'
import { cardAbilities } from '../../engine/actions.ts'
import { decide, type Memory } from '../../ai.ts'
import { observeDecision } from '../../ai/memory.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { hardPilot } from './pilot.ts'

type Game = ReturnType<typeof fixture>

function corp(g: Game, clicks: number) {
  g.active = 'corp'
  g.corp.clicks = clicks
  g.corp.credits = 14
  g.runner.credits = 5
  g['current'] = { side: 'corp', phase: 'action', options: [...g['basics']('corp')] }
  return g.project('corp')
}

test('A full HQ digs for a multiaccess answer only with room and time to use it', () => {
  const g = fixture()
  for (let i = 0; i < 3; i++) add(g, 'send_a_message')
  const act = (clicks: number) => decide(corp(g, clicks), 'hard', {}, { conduit: 1, sure_gamble: 8 }).action.kind
  add(g, 'end_of_the_line')
  assert.equal(act(1), 'draw')
  add(g, 'end_of_the_line')
  assert.equal(act(3), 'credit')
  put(g, 'conduit')
  assert.equal(act(3), 'draw')
  assert.equal(act(1), 'credit')
  add(g, 'send_a_message')
  assert.equal(act(3), 'credit')
})

test('A flooded Corp with reserves can spend a spare click looking for a live defense', () => {
  const g = fixture()
  for (let i = 0; i < 3; i++) add(g, 'send_a_message')
  add(g, 'fujii_asset_retrieval')
  const spare = add(g, 'end_of_the_line')
  const extra = add(g, 'end_of_the_line', 'deck')
  const defense = add(g, 'palisade', 'deck')
  function act(clicks: number) {
    const v = corp(g, clicks)
    v.decklist = { send_a_message: 3, fujii_asset_retrieval: spare.zone === 'hand' ? 1 : 2,
      end_of_the_line: 2, palisade: 1, hedge_fund: 8 }
    return decide(v, 'hard', {}, { sure_gamble: 8 }).action.kind
  }
  assert.equal(act(2), 'draw')
  assert.equal(act(1), 'credit')
  // The mandatory draw can put HQ one over its limit. There is still
  // time to play both excess cards with a full turn left.
  g.move(extra, 'hand')
  assert.equal(act(3), 'draw')
  assert.equal(act(2), 'credit')
  g.move(extra, 'deck')
  g.move(defense, 'discard')
  assert.equal(act(2), 'credit')
  g.move(defense, 'deck')
  g.move(spare, 'discard')
  add(g, 'fujii_asset_retrieval')
  // Every remaining card can safely be discarded on a miss.
  assert.equal(act(2), 'draw')
})

test('Look for ice when agendas fill every slot in exposed HQ unless two steals could win', () => {
  const g = fixture()
  for (let i = 0; i < 3; i++) add(g, 'project_ingatan')
  for (let i = 0; i < 2; i++) add(g, 'offworld_office')
  add(g, 'end_of_the_line')
  add(g, 'offworld_office', 'deck')
  add(g, 'palisade', 'deck')
  const second = add(g, 'palisade', 'deck')
  function act(points: number) {
    g.runner.extraPoints = points
    g.check()
    const v = corp(g, 3)
    v.decklist = { project_ingatan: 3, offworld_office: 3, palisade: 2, hedge_fund: 8, end_of_the_line: 1 }
    return decide(v, 'hard', {}, { sure_gamble: 8 }).action.kind
  }
  assert.equal(act(0), 'draw')
  assert.equal(act(g.goal - 4), 'credit')
  g.move(second, 'discard')
  assert.equal(act(0), 'credit')
})

test('Invest in stronger ice once the remaining defenses and score are funded', () => {
  const g = fixture()
  rez(g, 'pharos', 'hq')
  const ice = put(g, 'palisade', 'rd')
  add(g, 'offworld_office')
  add(g, 'end_of_the_line')
  add(g, 'end_of_the_line')
  for (const tier of ['medium', 'hard'] as const) {
    const act = (bank: number, paid: boolean) => {
      const v = corp(g, 1)
      v.corp.credits = bank
      v.servers.find(s => s.id === 'rd')!.ice[0].rezzed = paid
      return decide(v, tier, {}, { sure_gamble: 8 }).action.kind
    }
    assert.equal(act(7, false), 'credit')
    assert.equal(act(5 + ice.card.cost!, false), 'advance')
    assert.equal(act(7, true), 'advance')
  }
})

test('A third agenda opens a funded scoring window unless the steal would win', () => {
  const g = fixture()
  const layer = put(g, 'bran_1_0', 'new')
  const commit = () => decide(corp(g, 3), 'hard', {}, { sure_gamble: 8 }).action.server === layer.server
  add(g, 'offworld_office')
  add(g, 'offworld_office')
  assert.equal(commit(), false)
  add(g, 'offworld_office')
  assert.equal(commit(), true)
  g.runner.extraPoints = g.goal - 2
  g.check()
  assert.equal(commit(), false)
})

test('A light asset package keeps spare ice for scoring once the advancement payoff is gone', () => {
  const g = fixture()
  const last = add(g, 'flood_the_market', 'deck')
  add(g, 'offworld_office')
  const expand = () => {
    const v = corp(g, 3)
    v.decklist = { flood_the_market: 1, fully_operational: 2, nico_campaign: 3, palisade: 3, bran_1_0: 3 }
    return observeDecision(v, 'hard', {}, { sure_gamble: 8 }).strategy.expandRemotes
  }
  assert.equal(expand(), true)
  g.move(last, 'discard')
  assert.equal(expand(), false)
  add(g, 'fully_operational')
  assert.equal(expand(), true)
})

function runner(g: Game, opponent: Record<string, number>, memory: Memory = {}) {
  const choose = hardPilot(g, 'runner', opponent, memory)
  const options = [...g['basics']('runner'), ...cardAbilities(g, 'runner', { phase: 'action' })]
  const action = options[choose({ side: 'runner', phase: 'action', options })]
  return { action, choose }
}

test('An open R&D beats a draw at match point only if the winning steal is payable', () => {
  function attack(id: string, prepared: boolean) {
    const g = fixture()
    if (prepared && id === 'sds_drone_deployment') put(g, 'unity')
    g.runner.credits = prepared && id === 'bellona' ? 5 : 4
    g.runner.clicks = prepared && id === 'melies_city_luxury_line' ? 2 : 1
    g.runner.extraPoints = g.goal - 2
    g.check()
    for (let i = 0; i < 3; i++) add(g, 'unity')
    add(g, id, 'deck')
    const { action } = runner(g, { [id]: 1, hedge_fund: 8 }, { turn: g.turn, success: true })
    return action.server ?? action.kind
  }
  for (const id of ['melies_city_luxury_line', 'bellona', 'sds_drone_deployment']) {
    assert.equal(attack(id, false), 'draw', id)
    assert.equal(attack(id, true), 'rd', id)
  }
  assert.equal(attack('project_vacheron', true), 'draw')
  assert.equal(attack('offworld_office', false), 'rd')
})

test('Beatriz can attack an empty HQ and remembers which pile was accessed', () => {
  const g = fixture()
  put(g, 'beatriz_friere_gonzalez')
  rez(g, 'palisade', 'rd')
  for (let i = 0; i < 3; i++) add(g, 'unity')
  g.runner.clicks = 2
  const memory: Memory = {}
  const { action, choose } = runner(g, { hedge_fund: 8, palisade: 1 }, memory)
  assert.equal(action.id, 'beatriz_friere_gonzalez')
  play(action.exec!(), choose)
  assert.equal(g.runner.clicks, 0)
  assert.equal(memory.reached?.hq, true)
  assert.ok(!memory.reached?.rd)
  assert.equal(memory.freshRD, false)
})

test('Eru avoids an uncleared last-click tag against a listed damage operation', () => {
  function run(damage: boolean) {
    const g = fixture()
    put(g, 'eru_ayase_pessoa')
    rez(g, 'palisade', 'rd')
    for (let i = 0; i < 3; i++) add(g, 'unity')
    g.runner.clicks = 1
    g.runner.extraPoints = g.goal - 2
    g.check()
    const opponent = { offworld_office: 2, palisade: 1, [damage ? 'end_of_the_line' : 'hedge_fund']: 3 }
    return runner(g, opponent).action.id
  }
  assert.equal(run(false), 'eru_ayase_pessoa')
  assert.notEqual(run(true), 'eru_ayase_pessoa')
})
