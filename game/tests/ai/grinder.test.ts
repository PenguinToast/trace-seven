import test from 'node:test'
import assert from 'node:assert/strict'
import { context } from '../../ai/context.ts'
import { exposedAgenda } from '../../ai/runner/targets.ts'
import { add, fixture, play, put, rez } from '../rulings/rigCases.ts'
import { hardPilot } from './pilot.ts'

test('Potential Unleashed leaves Bio-Ethics unprotected and rezzes it before the first ping', () => {
  const g = fixture('jinteki_potential_unleashed')
  const ice = put(g, 'kakugo', 'new')
  const asset = add(g, 'bio_ethics_association')
  add(g, 'sure_gamble')
  g.active = 'corp'
  g.corp.clicks = 1
  const pilot = hardPilot(g, 'corp', {})
  play(g['actionPhase']('corp', g.corp), pilot)
  assert.equal(asset.zone, 'installed')
  assert.notEqual(ice.server, asset.server)
  assert.equal(asset.rezzed, false)
  play(g.window('start-window'), pilot)
  assert.equal(asset.rezzed, true)
  const size = g.runner.deck.length
  play(g.emit('turnStart'), pilot)
  assert.equal(g.runner.hand.length, 0)
  assert.equal(g.runner.deck.length, size - 1)
})

test('The Corp advances and rezzes Ronin with exactly enough time and money left for Neural EMP', () => {
  const g = fixture('jinteki_personal_evolution')
  const ronin = put(g, 'ronin', 'new')
  ronin.counters.advancement = 3
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  add(g, 'neural_emp')
  add(g, 'genetics_pavilion')
  g.active = 'corp'
  g.flags.lastRuns = 1
  g.corp.clicks = 3
  g.corp.credits = 3
  const pilot = hardPilot(g, 'corp', {})
  assert.throws(() => play(g['actionPhase']('corp', g.corp), pilot), () => g.winner === 'corp')
  assert.equal(g.corp.credits, 0)
  assert.equal(ronin.zone, 'discard')
})

test('Museum prioritizes a trashed damage engine and leaves a live Archives ambush', () => {
  const g = fixture('industrial_genomics_growing_solutions')
  const museum = rez(g, 'museum_of_history', 'new')
  const bio = add(g, 'bio_ethics_association', 'discard')
  const shock = add(g, 'shock', 'discard')
  g.active = 'corp'
  const pilot = hardPilot(g, 'corp', {})
  for (let i = 0; i < 2; i++) play(g.abilitiesOf(museum).on!.turnStart!(g, museum), pilot)
  assert.equal(bio.zone, 'deck')
  assert.equal(shock.zone, 'discard')
})

test('Mandatory prevention blocks the Obokata payment even with a full grip', () => {
  const g = fixture('jinteki_potential_unleashed')
  const agenda = add(g, 'obokata_protocol', 'discard')
  agenda.faceup = true
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
  const take = () => {
    const x = context(g.project('runner'), 'hard', {}, { obokata_protocol: 1 })
    return exposedAgenda(x, x.server('archives')!, x.v.corp.discard[0],
      { credits: 5, hand: 5, clicks: 1, runCredits: 0, afterRun: 0 })
  }
  assert.equal(take()?.prize, 3)
  put(g, 'guru_davinder')
  assert.equal(take(), undefined)
  play(g.access(agenda), hardPilot(g, 'runner', { obokata_protocol: 1 }))
  assert.equal(agenda.zone, 'discard')
})

test('A Corp outside prison decks funds two taxed attacks to get past Fall Guy and shut down Data Leak Reversal', () => {
  const g = fixture('nbn_making_news')
  g.flags['success:rd'] = 1
  const leak = put(g, 'data_leak_reversal')
  const escort = put(g, 'fall_guy')
  put(g, 'wireless_net_pavilion')
  put(g, 'paparazzi')
  assert.equal(g.runner.tags, 0)
  g.active = 'corp'
  g.corp.clicks = 3
  g.corp.credits = 5
  add(g, 'hedge_fund')
  const pilot = hardPilot(g, 'corp', {})
  const runner = hardPilot(g, 'runner', {})
  play(g['actionPhase']('corp', g.corp), d => {
    if (d.side === 'corp') return pilot(d)
    const pass = d.options.findIndex(a => a.kind === 'continue')
    return pass >= 0 ? pass : runner(d)
  })
  assert.equal(escort.zone, 'discard')
  assert.equal(leak.zone, 'discard')
  assert.equal(g.corp.credits, 1)
})

test('Chronos Protocol selects the missing fracter and locks it down before Clone Chip can restore it', () => {
  const g = fixture('chronos_protocol_selective_mind_mapping')
  put(g, 'kakugo', 'rd')
  add(g, 'daily_casts')
  const target = add(g, 'corroder')
  add(g, 'gordian_blade')
  add(g, 'sure_gamble', 'discard').faceup = true
  add(g, 'neural_emp')
  add(g, 'ark_lockdown')
  g.active = 'corp'
  g.flags.lastRuns = 1
  g.corp.clicks = 2
  const pilot = hardPilot(g, 'corp', { corroder: 1, gordian_blade: 1, clone_chip: 3, sure_gamble: 3 })
  play(g['actionPhase']('corp', g.corp), pilot)
  assert.ok(target.marks.removed)
  assert.equal(g.runner.hand.length, 2)
})

test('Cybernetics uses Mushin on Self-Destruct Chips to push the discard limit below zero', () => {
  const g = fixture('cybernetics_division_humanity_upgraded')
  g.runner.core = 4
  g.active = 'corp'
  add(g, 'cerebral_overwriter')
  const chips = add(g, 'self_destruct_chips')
  add(g, 'mushin_no_shin')
  const pilot = hardPilot(g, 'corp', {})
  g.corp.clicks = 2
  play(g['actionPhase']('corp', g.corp), pilot)
  assert.equal(chips.zone, 'installed')
  assert.equal(chips.counters.advancement, 3)
  g.turn++
  g.serial += 2
  g.corp.clicks = 1
  play(g['actionPhase']('corp', g.corp), pilot)
  assert.equal(g.handSize('runner'), -1)
  g.active = 'runner'
  assert.throws(() => play(g['discardPhase']('runner')), () => g.winner === 'corp')
})

test('Chronos avoids enabling a heap breaker or a draw when Ark cannot follow', () => {
  const g = fixture('chronos_protocol_selective_mind_mapping')
  put(g, 'kakugo', 'rd')
  const paperclip = add(g, 'paperclip')
  const worse = add(g, 'ive_had_worse')
  const income = add(g, 'sure_gamble')
  add(g, 'ark_lockdown')
  play(g.damage(1, 'net'), hardPilot(g, 'corp', { paperclip: 1, ive_had_worse: 1, sure_gamble: 3 }))
  assert.equal(income.zone, 'discard')
  assert.ok(g.runner.hand.includes(paperclip) && g.runner.hand.includes(worse))
})

test('Chronos saves the second nonlethal EMP for another turn when it can select a target again', () => {
  const g = fixture('chronos_protocol_selective_mind_mapping')
  g.active = 'corp'
  g.flags.lastRuns = 1
  g.corp.clicks = 2
  add(g, 'neural_emp')
  add(g, 'neural_emp')
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  play(g['actionPhase']('corp', g.corp), hardPilot(g, 'corp', {}))
  assert.equal(g.runner.hand.length, 2)
  assert.equal(g.corp.hand.filter(t => t.id === 'neural_emp').length, 1)
})
