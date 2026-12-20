import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { agendaTargets } from '../../ai/corp/agendaRewards.ts'
import { canPayForIce } from '../../ai/corp/defense.ts'
import { findScoringLine, defaultServer } from '../../ai/corp/scoring.ts'
import { cashGain } from '../../ai/corp/turnAssets.ts'
import { stealFee } from '../../ai/runner/targets.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

type Game = ReturnType<typeof fixture>

function board(g: Game) {
  const v = decisionView(g, { side: 'corp', phase: 'action', options: g['clickActions']('corp') })
  return context(v, 'hard', {}, {})
}

function turn(g: Game, clicks = 3) {
  g.active = 'corp'
  g.corp.clicks = clicks
  play(g['actionPhase']('corp', g.corp), hardPilot(g, 'corp', { sure_gamble: 3 }))
}

test('A partial draw can fund a free rez only from identified cards', () => {
  const g = fixture()
  const agenda = add(g, 'reboot_license_acquisition')
  const x = board(g)
  x.v.corp.hand.push({ uid: '?fill/1' })
  assert.equal(agendaTargets(x, x.face(agenda.uid)!), 0)
  x.v.corp.hand.push({ id: 'pad_campaign', uid: '?draw/0' })
  assert.equal(agendaTargets(x, x.face(agenda.uid)!), 2)
})

test('CAMB accepts placed counters without permitting early basic advances', () => {
  const g = fixture()
  g.active = 'corp'
  const agenda = add(g, 'reboot_project_camb')
  const x = board(g)
  assert.ok(!findScoringLine(x, defaultServer, x.face(agenda.uid)!, true))
  add(g, 'psychographics')
  g.runner.tags = 3
  turn(g, 2)
  assert.ok(g.corp.scored.includes(agenda))
})

test('NEXT Level Clearance spends only rezzed ice needed for the immediate score', () => {
  const g = fixture()
  const central = rez(g, 'next_silver', 'rd')
  const a = rez(g, 'next_bronze', 'archives'), b = rez(g, 'next_bronze', 'archives')
  const agenda = add(g, 'hostile_takeover')
  add(g, 'reboot_next_level_clearance')
  turn(g, 2)
  assert.ok(g.corp.scored.includes(agenda))
  assert.equal(central.zone, 'installed')
  assert.equal(a.zone, 'discard')
  assert.equal(b.zone, 'discard')
})

test('A score replay preserves its target and pays all three forfeits only for a funded finish', () => {
  for (const count of [2, 3]) {
    const g = fixture()
    const target = add(g, 'reboot_fly_on_the_wall')
    g.addToScore(target, 'corp')
    for (let i = 0; i < count; i++) g.addToScore(add(g, 'hostile_takeover'), 'corp')
    add(g, 'sure_gamble')
    add(g, 'reboot_24_7_news_cycle')
    add(g, 'reboot_scorched_earth')
    if (count === 3) {
      assert.throws(() => turn(g, 2), () => g.winner === 'corp')
      assert.deepEqual(g.corp.scored, [target])
    } else {
      turn(g, 2)
      assert.equal(g.corp.scored.length, 3)
    }
  }
})

test('Funding counts the current grip and distinct scored titles, and reaches Corporate War’s threshold first', () => {
  const g = fixture()
  g.active = 'corp'
  for (let i = 0; i < 2; i++) g.addToScore(add(g, 'hostile_takeover'), 'corp')
  add(g, 'reboot_retrospective')
  add(g, 'reboot_microtransactions')
  for (let i = 0; i < 6; i++) add(g, 'sure_gamble')
  g.corp.credits = 4
  const x = board(g)
  const gain = (id: string) => cashGain(x, x.v.actions.find(a => a.id === id && a.kind === 'play')!)
  assert.equal(gain('reboot_retrospective'), 4)
  assert.equal(gain('reboot_microtransactions'), 1)
  const agenda = put(g, 'reboot_corporate_war', 'new')
  agenda.counters.advancement = 4
  turn(g, 1)
  assert.ok(g.corp.scored.includes(agenda))
  assert.equal(g.corp.credits, 15)
})

test('An operation search selects the lethal hit over other legal gray ops', () => {
  const g = fixture()
  g.runner.tags = 1
  g.flags.lastRuns = 1
  g.corp.credits = 8
  add(g, 'reboot_due_diligence')
  add(g, 'closed_accounts', 'deck')
  add(g, 'reboot_carrington_flare', 'deck')
  add(g, 'sure_gamble')
  assert.throws(() => turn(g, 1), () => g.winner === 'corp')
})

test('The Reboot score and meat bonus add up to a lethal five through a four-card grip', () => {
  const g = fixture()
  g.addToScore(add(g, 'reboot_the_cleaners'), 'corp')
  for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
  add(g, 'reboot_biotic_labor')
  add(g, 'reboot_vulcan_coverup')
  add(g, 'project_vitruvius')
  assert.throws(() => turn(g), () => g.winner === 'corp')
})

test('Steal prices and forfeit substitutes reflect the active print', () => {
  const g = fixture()
  const ice = put(g, 'archer', 'hq')
  rez(g, 'reboot_bowstring', 'rd')
  const x = board(g)
  assert.ok(canPayForIce(x, x.face(ice.uid)!))
  assert.ok(!canPayForIce(x, x.face(ice.uid)!, 1))
  g.addToScore(add(g, 'reboot_utopia_fragment'), 'corp')
  play(g.play(add(g, 'reboot_predictive_algorithm')))
  assert.equal(stealFee(board(g), 2), 9)
})

test('A scored trace can buy the last two points before scoring a tagged bonus', () => {
  const g = fixture()
  g.addToScore(add(g, 'reboot_restructured_datapool'), 'corp')
  const agenda = put(g, 'reboot_market_research', 'new')
  agenda.counters.advancement = 4
  g.runner.credits = 8
  g.corp.credits = 6
  assert.throws(() => turn(g, 1), () => g.winner === 'corp')
  assert.equal(g.runner.tags, 1)
})

test('Equal-point priorities change with the size of the visible grip and the current tag', () => {
  for (const tags of [0, 1]) {
    const g = fixture()
    g.runner.tags = tags
    for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
    const handSize = add(g, 'reboot_communalink_rollout')
    const drain = add(g, 'reboot_smear_campaign')
    turn(g, 4)
    assert.ok(g.corp.scored.includes(tags ? handSize : drain))
  }
})

test('Only overadvance when the available click buys a complete discount on real ice', () => {
  for (const id of ['braintrust', 'reboot_braintrust']) {
    const g = fixture()
    put(g, 'tollbooth', 'hq')
    put(g, 'tollbooth', 'rd')
    const agenda = put(g, id, 'new')
    agenda.counters.advancement = 3
    turn(g, 1)
    assert.ok(g.corp.scored.includes(agenda))
    assert.equal(agenda.counters.agenda || 0, Number(id === 'reboot_braintrust'))
  }
})

test('Income from basic advances can finance the rest of a shared agenda without taking a credit', () => {
  const g = fixture()
  const target = put(g, 'oaktown_renovation', 'new')
  target.counters.advancement = 1
  g.corp.credits = 1
  turn(g, 3)
  assert.ok(g.corp.scored.includes(target))
  assert.equal(g.corp.credits, 4)
})

test('Foundry retrieves an ice copy unless it would consume the last mandatory draw', () => {
  for (const last of [false, true]) {
    const g = fixture('the_foundry_refining_the_process')
    if (last) g.corp.deck.length = 0
    const copy = add(g, 'tollbooth', 'deck')
    rez(g, 'tollbooth', 'rd', hardPilot(g, 'corp'))
    assert.equal(copy.zone, last ? 'deck' : 'hand')
  }
})

test('Sol recovers a useful current from Archives over an ice buff on an empty board', () => {
  const g = fixture('new_angeles_sol_your_news')
  const held = add(g, 'reboot_lag_time')
  const current = add(g, 'enhanced_login_protocol', 'discard')
  const target = put(g, 'hostile_takeover', 'new')
  target.counters.advancement = 2
  play(g.score(target), hardPilot(g, 'corp'))
  assert.equal(held.zone, 'hand')
  assert.equal(current.zone, 'other')
})
