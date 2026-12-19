import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { damageDiscovery } from '../../ai/corp/damageDiscovery.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

function position(grip: number, ...hand: string[]) {
  const g = fixture()
  g.active = 'corp'
  g.corp.clicks = 3
  g.runner.tags = 1
  for (let i = 0; i < grip; i++) add(g, 'sure_gamble')
  for (const id of hand) add(g, id)
  return g
}

// Probe the forecast separately from the ordinary policy, which is
// allowed to value or play nonlethal attacks even without a finish.
function forecast(g: ReturnType<typeof fixture>) {
  const v = decisionView(g, { side: 'corp', phase: 'action', options: [...g['basics']('corp')] })
  return damageDiscovery(context(v, 'hard', {}, {}), { score: 0, reason: '', action: v.actions[0] }).sequence
}

test('Hard grows a tag multiplier before firing and combines meat and net damage', () => {
  const g = position(6, 'high_profile_target', 'big_brother', 'neural_emp')
  assert.equal(forecast(g), undefined) // No run for Neural EMP. Six damage just empties the grip.
  g.flags.lastRuns = 1
  const line = forecast(g)!
  assert.ok(line.indexOf('big_brother') < line.indexOf('high_profile_target'))
  assert.ok(line.includes('neural_emp'))
  assert.throws(() => play(g['actionPhase']('corp', g.corp), hardPilot(g, 'corp', {})), () => g.winner === 'corp')
})

test('Hard funds two different tagged attacks and spends the last tag after the other hit', () => {
  const g = position(7, 'end_of_the_line', 'scorched_earth', 'green_level_clearance')
  g.corp.credits = 4
  const line = forecast(g)!
  assert.ok(line.includes('green_level_clearance'))
  assert.ok(line.indexOf('scorched_earth') < line.indexOf('end_of_the_line'))
  assert.throws(() => play(g['actionPhase']('corp', g.corp), hardPilot(g, 'corp', {})), () => g.winner === 'corp')
})

test('A stored ice power enables a second tag, a double and one more hit', () => {
  const g = position(8, 'traffic_accident', 'boom')
  const raven = rez(g, 'data_raven')
  raven.counters.power = 1
  assert.throws(() => play(g['actionPhase']('corp', g.corp), hardPilot(g, 'corp', {})), () => g.winner === 'corp')
})

test('Each attack consumes its own card and the Runner’s armor is a shared pool', () => {
  const g = position(3, 'scorched_earth')
  put(g, 'plascrete_carapace')
  assert.equal(forecast(g), undefined)
  add(g, 'end_of_the_line')
  assert.deepEqual(forecast(g), ['scorched_earth', 'end_of_the_line'])
  add(g, 'sure_gamble')
  assert.equal(forecast(g), undefined)
})

test('Advance and score while the tag still powers Orbital, then combine the score with a paid hit', () => {
  const g = position(7, 'end_of_the_line')
  const agenda = put(g, 'orbital_superiority', 'new')
  agenda.counters.advancement = agenda.card.advancement! - 1
  assert.deepEqual(forecast(g), ['advance', 'score orbital_superiority', 'end_of_the_line'])
  assert.throws(() => play(g['actionPhase']('corp', g.corp), hardPilot(g, 'corp', {})), () => g.winner === 'corp')
})

test('Hard buys the fourth click to install and score from HQ and cash in temporary tags', () => {
  const g = position(3, 'high_profile_target', 'biotic_labor', 'breaking_news')
  g.runner.tags = 0
  g.corp.credits = 7
  assert.equal(forecast(g), undefined)
  g.corp.credits++
  const line = forecast(g)!
  assert.ok(line.includes('biotic_labor'))
  assert.ok(line.includes('install breaking_news'))
  assert.ok(line.indexOf('score breaking_news') < line.indexOf('high_profile_target'))
  assert.throws(() => play(g['actionPhase']('corp', g.corp), hardPilot(g, 'corp', {})), () => g.winner === 'corp')
})
