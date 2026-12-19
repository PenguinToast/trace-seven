import assert from 'node:assert/strict'
import test from 'node:test'
import { decide, type Memory } from '../../ai.ts'
import { Match } from '../../engine.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'
import type { Puzzle } from '../../puzzles/types.ts'
import { add, fixture, play, rez } from '../rulings/rigCases.ts'
import { hardPilot } from './pilot.ts'

const gagarin = 'gagarin_deep_space_expanding_the_horizon'

test('With empty R&D, Museum of History assembles a double Scorched Earth across two mandatory draws', () => {
  const g = fixture(gagarin)
  g['lists'].corp = { museum_of_history: 1, mumbad_city_hall: 1, scorched_earth: 2, sea_source: 1, vanity_project: 3, liquidation: 1 }
  g.active = 'corp'
  g.corp.deck = []
  g.runner.credits = 3
  for (let i = 0; i < 5; i++) add(g, 'diesel')
  rez(g, 'museum_of_history', 'new')
  add(g, 'mumbad_city_hall', 'discard')
  add(g, 'scorched_earth')
  const hit = add(g, 'scorched_earth', 'discard')
  const tag = add(g, 'sea_source', 'discard')
  for (let i = 0; i < 3; i++) add(g, 'vanity_project')
  const spare = add(g, 'liquidation')
  const corp = hardPilot(g, 'corp')
  for (const card of [hit, tag]) {
    g.active = 'corp'
    g.turn++
    g.serial += 2
    play(g.emit('turnStart'), corp)
    play(g.draw('corp', 1))
    assert.equal(card.zone, 'hand')
    if (card === hit) play(g['discardPhase']('corp'), corp)
  }
  assert.equal(spare.zone, 'discard')
  g.flags.lastSuccess = 1
  g.corp.clicks = 3
  const runner = hardPilot(g, 'runner')
  assert.throws(() => play(g['actionPhase']('corp', g.corp), d => d.side === 'corp' ? corp(d) : runner(d)),
    () => g.winner === 'corp' && g.winCondition === 'flatline')
})

test('An ice-free Corp can score Profiteering while keeping a funded ambush in HQ', () => {
  const g = fixture('jinteki_personal_evolution')
  g['lists'].corp = { hedge_fund: 8, profiteering: 1, snare: 1 }
  g.active = 'corp'
  g.corp.credits = 8
  g.corp.clicks = 1
  const trap = add(g, 'snare')
  const agenda = add(g, 'profiteering')
  const pilot = hardPilot(g, 'corp', { sure_gamble: 3 })
  play(g['actionPhase']('corp', g.corp), pilot)
  assert.equal(agenda.zone, 'installed')
  assert.equal(trap.zone, 'hand')
  g.turn++
  g.serial += 2
  g.corp.clicks = 3
  add(g, 'sure_gamble')
  play(g['actionPhase']('corp', g.corp), pilot)
  assert.equal(agenda.zone, 'scored')
  assert.equal(g.corp.badPub, 3)
  assert.equal(g.corp.credits, 20)
})

test('An ice-free Corp charges an ambush and turns its counters into a score with Trick of Light', () => {
  const g = fixture('jinteki_personal_evolution')
  g['lists'].corp = { hedge_fund: 8, project_junebug: 1, trick_of_light: 1, braintrust: 1 }
  g.active = 'corp'
  g.corp.credits = 5
  g.corp.clicks = 3
  const trap = add(g, 'project_junebug')
  add(g, 'trick_of_light')
  const agenda = add(g, 'braintrust')
  const pilot = hardPilot(g, 'corp')
  play(g['actionPhase']('corp', g.corp), pilot)
  assert.equal(trap.counters.advancement, 2)
  assert.equal(agenda.zone, 'hand')
  g.turn++
  g.serial += 2
  g.corp.clicks = 3
  add(g, 'sure_gamble')
  play(g['actionPhase']('corp', g.corp), pilot)
  assert.equal(agenda.zone, 'scored')
  assert.equal(trap.counters.advancement ?? 0, 0)
})

test('Gagarin spends only the missing advances from live construction sites on a public score', () => {
  for (const split of [false, true]) {
    const g = fixture(gagarin)
    g.active = 'corp'
    g.corp.clicks = 3
    const first = rez(g, 'mumbad_construction_co', 'new')
    first.counters.advancement = split ? 1 : 3
    if (split) rez(g, 'mumbad_construction_co', 'new').counters.advancement = 1
    add(g, 'project_atlas')
    const agenda = add(g, 'oaktown_renovation')
    g.corp.credits = 6
    play(g['actionPhase']('corp', g.corp), hardPilot(g, 'corp'))
    assert.equal(agenda.zone, 'scored')
    assert.equal(g.corp.credits, 4)
    assert.equal(first.counters.advancement ?? 0, split ? 0 : 1)
  }
})

test('City Hall finds rez funding with a full HQ and stops searching when R&D has no Alliance cards left', () => {
  const position: Puzzle = {
    id: 'hall', title: 'Hall', side: 'corp', difficulty: 2, clicks: 3,
    target: { kind: 'points' }, hints: ['', ''], insight: '', art: '',
    corp: { identity: gagarin, credits: 14, hand: ['hedge_fund', 'hedge_fund', 'hedge_fund', 'sea_source', 'sea_source'],
      deck: ['museum_of_history', 'mumba_temple', ...Array(12).fill('ice_wall')] },
    runner: { identity: 'kate_mac_mccaffrey_digital_tinker', credits: 5 },
    servers: [{ id: 'remote1', root: [{ id: 'mumbad_city_hall', rezzed: true }] }],
  }
  const lists = puzzleDecks(position)
  const g = new Match('alliance', lists.corp, lists.runner, undefined, { position, restore() {} }, false, 'unlimited')
  const m: Memory = {}
  let searches = 0
  while (g.active === 'corp' && g.corp.clicks) {
    const a = decide(g.project('corp'), 'hard', m, lists.runner.cards).action
    if (a.kind === 'ability') searches++
    g.apply('corp', a.key)
  }
  assert.equal(searches, 2)
  assert.ok(g.servers.some(s => s.root.some(t => t.id === 'mumba_temple' && t.rezzed)))
  assert.ok(g.servers.some(s => s.root.some(t => t.id === 'museum_of_history')))
})

test('Jackson alone cannot promise priority before an uniced Archives breach', () => {
  const g = fixture(gagarin)
  g.active = 'corp'
  rez(g, 'jackson_howard', 'new')
  for (const id of ['project_atlas', 'oaktown_renovation', 'global_food_initiative', 'ice_wall', 'ice_wall', 'hive'])
    add(g, id)
  play(g.endTurn('corp', g.corp), hardPilot(g, 'corp', { sure_gamble: 3 }))
  assert.ok(g.corp.discard.every(t => t.card.type !== 'agenda'))
  assert.equal(g.corp.hand.length, 5)
})
