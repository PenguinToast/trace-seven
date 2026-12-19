import assert from 'node:assert/strict'
import test from 'node:test'
import { add, fixture, next, play, put, rez, run, type Answer } from './rigCases.ts'
import type { Match } from '../../engine.ts'
import type { Piece } from '../../engine/api.ts'

function encounter(g: Match, ice: Piece, answer: Answer = next) {
  const r = run(g, ice)
  play(g.encounterIce(ice), answer)
  return r
}

function breakWith(g: Match, p: Piece): Answer {
  return d => {
    if (d.phase === 'encounter-ice' && g.run?.subs.some(s => !s.broken)) {
      const i = d.options.findIndex(o => o.card === p.uid && (o.breakCount ||
        o.kind === 'dynamic-ability' || (o.dynamic === 'pump' && g.strength(p) < g.strength(g.run!.ice!))))
      if (i >= 0) return i
    }
    return next(d)
  }
}

for (const [program, target, cost] of [
  ['aurora', 'wall_of_static', 4], ['ninja', 'sherlock_1_0', 5],
  ['battering_ram', 'eli_2_0', 5], ['pipeline', 'caduceus', 6],
  ['morning_star', 'spiderweb', 1], ['peacock', 'viper', 6],
  ['zu_13_key_master', 'datapike', 3], ['snowball', 'battlement', 3],
  ['force_of_nature', 'viktor_2_0', 6], ['creeper', 'uroboros', 6],
  ['faerie', 'janus_1_0', 6], ['inti', 'najja_1_0', 4],
  ['leviathan', 'little_engine', 6], ['torch', 'hudson_1_0', 3],
  ['garrote', 'vikram_1_0', 6], ['omega', 'whirlpool', 1],
  ['alias', 'veritas', 5], ['passport', 'lotus_field', 3],
  ['cerberus_cuj_0_h3', 'assassin', 5], ['cerberus_rex_h2', 'sandman', 2],
  ['cerberus_lady_h1', 'envelope', 0], ['sage', 'quandary', 2],
  ['spike', 'self_adapting_code_wall', 0], ['crowbar', 'quandary', 0], ['shiv', 'cobra', 0],
  ['gs_striker_m1', 'conundrum', 4], ['black_orchestra', 'free_lunch', 3],
  ['mkultra', 'caduceus', 3], ['sunya', 'zed_1_0', 4],
  ['adept', 'negotiator', 4], ['maven', 'vanilla', 2],
  ['nanotk', 'sapper', 1], ['amina', 'aiki', 2], ['peregrine', 'gyri_labyrinth', 1],
  ['cradle', 'inazuma', 2], ['tycoon', 'pachinko', 3],
] as const) test(program + ' fully breaks ' + target + ' for ' + cost, () => {
  const g = fixture(), ice = rez(g, target), p = put(g, program)
  const credits = g.runner.credits, corp = g.corp.credits
  const r = encounter(g, ice, breakWith(g, p))
  assert.ok(r.flags.lastFullyBroken)
  assert.ok(!r.ended)
  assert.equal(g.runner.credits, credits - cost)
  if (program === 'sunya') assert.equal(p.counters.power, 1)
  if (program.startsWith('cerberus_')) assert.equal(p.counters.power, 3)
  if (['spike', 'crowbar', 'shiv', 'faerie'].includes(program)) assert.equal(p.zone, 'discard')
  if (program === 'amina') assert.equal(g.corp.credits, corp - 1)
  if (program === 'tycoon') assert.equal(g.corp.credits, corp + 2)
  if (program === 'snowball') assert.equal(g.strength(p), 3)
})

for (const [program, target, poolCost] of [
  ['dagger', 'nebula', 1], ['refractor', 'red_tape', 1],
  ['houdini', 'viktor_2_0', 3], ['blackstone', 'fire_wall', 3],
] as const) test(program + ' requires a stealth credit even with a large pool', () => {
  for (const stealth of [false, true]) {
    const g = fixture(), ice = rez(g, target), p = put(g, program)
    if (stealth) put(g, 'mantle')
    const credits = g.runner.credits
    const r = encounter(g, ice, breakWith(g, p))
    assert.equal(!!r.flags.lastFullyBroken, stealth)
    assert.equal(g.runner.credits, credits - (stealth ? poolCost : 0))
  }
})

for (const [program, target] of [
  ['alias', 'caduceus'], ['passport', 'datapike'], ['omega', 'bastion'],
]) test(program + ' cannot interface from the wrong position', () => {
  const g = fixture(), p = put(g, program)
  if (program === 'omega') rez(g, 'vanilla')
  const ice = rez(g, target, program === 'omega' ? 'hq' : 'new')
  play(g.makeRun(ice.server!), breakWith(g, p))
  assert.ok(!g.flags.success)
})

for (const [program, target, server, credits] of [
  ['corroder', 'meru_mati', 'hq', 3], ['corroder', 'meru_mati', 'rd', 1],
  ['garrote', 'gutenberg', 'rd', 5], ['garrote', 'gutenberg', 'hq', 2],
  ['ninja', 'rainbow', 'hq', 4], ['peacock', 'rainbow', 'hq', 4], ['aurora', 'rainbow', 'hq', 4],
  ['corroder', 'orion', 'hq', 9], ['corroder', 'wraparound', 'hq', 1],
  ['omega', 'wraparound', 'hq', 7],
] as const) test(program + ' vs ' + target + ' protecting ' + server, () => {
  const g = fixture(), ice = rez(g, target, server), p = put(g, program)
  assert.ok(encounter(g, ice, breakWith(g, p)).flags.lastFullyBroken)
  assert.equal(g.runner.credits, 30 - credits)
})

test('Changeling switches between barrier and sentry on each advancement', () => {
  for (const n of [0, 1, 2]) {
    const g = fixture(), ice = rez(g, 'changeling'), p = put(g, 'morning_star')
    ice.counters.advancement = n
    assert.equal(!!encounter(g, ice, breakWith(g, p)).ended, n === 1)
  }
})

test('Curtain Wall loses its outermost bonus when even unrezzed ice is placed outside it', () => {
  for (const outer of [true, false]) {
    const g = fixture(), ice = rez(g, 'curtain_wall'), p = put(g, 'corroder')
    if (!outer) put(g, 'vanilla', 'hq')
    assert.ok(encounter(g, ice, breakWith(g, p)).flags.lastFullyBroken)
    assert.equal(g.runner.credits, outer ? 19 : 23)
  }
})

test('Each Quicksand encounter adds power before the Runner can break', () => {
  const g = fixture(), ice = rez(g, 'quicksand'), p = put(g, 'corroder')
  for (const remain of [29, 28, 26]) {
    assert.ok(encounter(g, ice, breakWith(g, p)).flags.lastFullyBroken)
    assert.equal(g.runner.credits, remain)
  }
})

test('Chiyashi mills two per subroutine even when the installed AI did not do the breaking', () => {
  const g = fixture(), ice = rez(g, 'chiyashi'), p = put(g, 'corroder')
  put(g, 'omega')
  assert.ok(encounter(g, ice, breakWith(g, p)).flags.lastFullyBroken)
  assert.equal(g.runner.deck.length, 2)
})

for (const [id, tags, grip, core, pool, ends] of [
  ['muckraker', 3, 5, 0, 30, true], ['fenris', 0, 4, 1, 30, true],
  ['turnpike', 1, 5, 0, 29, false], ['news_hound', 1, 5, 0, 30, false],
  ['surveyor', 2, 5, 0, 30, true], ['ip_block', 2, 5, 0, 30, true],
  ['thoth', 2, 3, 0, 28, false], ['universal_connectivity_fee', 1, 5, 0, 0, false],
  ['woodcutter', 0, 3, 0, 30, false], ['cortex_lock', 0, 2, 0, 30, false],
  ['komainu', 0, 0, 0, 30, false], ['brainstorm', 0, 0, 5, 30, false],
  ['janus_1_0', 0, 1, 4, 30, false], ['ireress', 0, 5, 0, 28, false],
  ['veritas', 1, 5, 0, 28, false], ['resistor', 0, 5, 0, 30, true],
] as const) test('Let ' + id + ' fire with five cards in grip and no trace boost', () => {
  const g = fixture(), ice = rez(g, id)
  if (id === 'woodcutter') ice.counters.advancement = 2
  if (id === 'ireress') g.corp.badPub = 2
  if (id === 'thoth' || id === 'universal_connectivity_fee') g.runner.tags = 1
  if (id === 'ip_block') put(g, 'omega')
  if (id === 'cortex_lock') put(g, 'corroder')
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
  const r = encounter(g, ice)
  assert.deepEqual([g.runner.tags, g.runner.hand.length, g.runner.core, g.runner.credits, !!r.ended],
    [tags, grip, core, pool, ends])
  if (id === 'universal_connectivity_fee') assert.equal(ice.zone, 'discard')
  if (id === 'muckraker' || id === 'fenris') assert.equal(g.corp.badPub, 1)
})

for (const id of ['snowflake', 'chetana', 'mamba']) test(id + ' psi effects require differing bids', () => {
  for (const differ of [false, true]) {
    const g = fixture(), ice = rez(g, id)
    add(g, 'sure_gamble'); add(g, 'sure_gamble')
    const r = encounter(g, ice, d => d.options[0].pickPurpose === 'psiBid'
      ? +(d.side === 'corp' && differ) : next(d))
    if (id === 'snowflake') assert.equal(!!r.ended, differ)
    if (id === 'chetana') {
      assert.equal(g.runner.credits, 32)
      assert.equal(g.runner.hand.length, differ ? 0 : 2)
    }
    if (id === 'mamba') {
      assert.equal(g.runner.hand.length, 1)
      assert.equal(ice.counters.power || 0, +differ)
    }
  }
})

for (const [id, losses] of [
  ['tribunal', 3], ['grim', 1], ['information_overload', 2], ['zed_2_0', 1], ['machicolation_a', 3],
] as const) test(id + ' resolves trash subroutines against the installed rig', () => {
  const g = fixture(), ice = rez(g, id)
  const rig = ['mimic', 'corroder', 'cyberfeeder'].map(t => put(g, t))
  if (id === 'information_overload') g.runner.tags = 1
  const r = encounter(g, ice)
  assert.equal(rig.filter(t => t.zone === 'discard').length, losses)
  if (id === 'grim') {
    assert.equal(g.corp.badPub, 1)
    assert.equal(rig[2].zone, 'installed')
  }
  if (id === 'zed_2_0') assert.equal(rig[2].zone, 'discard')
  if (id === 'machicolation_a') {
    assert.equal(g.runner.credits, 27)
    assert.ok(r.ended)
  }
})

test('Blockchain counts complete pairs of faceup transactions before ending the run', () => {
  const g = fixture(), ice = rez(g, 'blockchain')
  for (let n = 0; n < 4; n++) add(g, 'hedge_fund', 'discard').faceup = n !== 3
  assert.ok(encounter(g, ice).ended)
  assert.deepEqual([g.corp.credits, g.runner.credits], [32, 28])
})

test('Special Offer gives the Corp five credits before trashing itself', () => {
  const g = fixture(), ice = rez(g, 'special_offer')
  encounter(g, ice)
  assert.equal(g.corp.credits, 35)
  assert.equal(ice.zone, 'discard')
})

test('Excalibur prevents another run without preventing this one from succeeding', () => {
  const g = fixture()
  rez(g, 'excalibur')
  play(g.makeRun('hq'))
  assert.ok(g.flags.noMoreRuns && g.flags.success)
})

test('Susanoo redirects the run to Archives where the outer ice can still stop it', () => {
  const g = fixture()
  rez(g, 'susanoo_no_mikoto')
  const inner = rez(g, 'quicksand', 'archives')
  play(g.makeRun('hq'))
  assert.equal(inner.counters.power, 1)
  assert.ok(!g.flags.success)
})

for (const [id, cost] of [['marker', 4], ['tl_dr', 6], ['red_tape', 6]] as const)
  test(id + ' changes the cost of breaking the next Spiderweb', () => {
    const g = fixture(), p = put(g, 'corroder')
    rez(g, 'spiderweb'); rez(g, id)
    play(g.makeRun('hq'), d => g.run?.ice?.id === 'spiderweb' ? breakWith(g, p)(d) : next(d))
    assert.ok(g.flags.success)
    assert.equal(g.runner.credits, 30 - cost)
  })

test('Bandwidth and Checkpoint both wait for run success, even after the Runner passes them', () => {
  for (const stop of [true, false]) {
    const g = fixture()
    for (let n = 0; n < 4; n++) add(g, 'sure_gamble')
    if (stop) rez(g, 'vanilla')
    rez(g, 'bandwidth'); rez(g, 'checkpoint')
    play(g.makeRun('hq'))
    assert.equal(g.runner.tags, +stop)
    assert.equal(g.runner.hand.length, stop ? 4 : 1)
  }
})

for (const [id, program, price] of [
  ['ashigaru', 'corroder', 4], ['next_opal', 'torch', 2], ['tour_guide', 'mimic', 2],
] as const) test(id + ' provides two subroutines from the current board', () => {
  const g = fixture(), ice = rez(g, id), p = put(g, program)
  if (id === 'next_opal') {
    rez(g, 'next_bronze', 'rd')
    put(g, 'next_silver', 'archives')
  } else if (id === 'tour_guide') {
    rez(g, 'pad_campaign', 'new'); rez(g, 'pad_campaign', 'new')
    put(g, 'pad_campaign', 'new')
  } else {
    add(g, 'hedge_fund'); add(g, 'hedge_fund')
  }
  assert.ok(encounter(g, ice, breakWith(g, p)).flags.lastFullyBroken)
  assert.equal(g.runner.credits, 30 - price)
})
