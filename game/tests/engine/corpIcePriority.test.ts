import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import type { Decision } from '../../engine/api.ts'
import { add, exercise, idx, install, live, pass, scored, step } from '../rulings/corpRulingsHelpers.ts'
import { fixture } from '../rulings/rigCases.ts'

function run(g: Match, server: string, play?: (d: Decision) => number | undefined) {
  const offers: Decision[] = []
  exercise(g.makeRun(server), d => {
    if (d.side === 'corp' && d.window) offers.push(d)
    const answer = play?.(d)
    if (answer !== undefined) return answer
    const full = d.options.findIndex(a => a.dynamic === 'auto-pump-and-break')
    return full >= 0 ? full : pass(d)
  })
  return offers
}

const windows = (offers: Decision[]) => offers.map(d => d.window)

test('A pass before each rezzed ice covers Yagi and preserves the later M.I.C. toll', () => {
  for (const hand of ['hedge_fund', 'diviner']) for (const mic of [false, true]) {
    const g = fixture('jinteki_restoring_humanity')
    const server = install(g, 'superconducting_hub', 'new').server!
    live(g, 'palisade', server)
    live(g, mic ? 'm_i_c' : 'palisade', server)
    const yagi = scored(g, 'project_yagi_uda', 1)
    add(g, hand)
    install(g, 'makler')
    install(g, 'unity')
    const offers = run(g, server)
    assert.deepEqual(windows(offers), mic
      ? ['initiation', 'encounter-ice', 'inward', 'encounter-ice', 'approach-server']
      : ['initiation', 'inward', 'approach-server'])
    for (const d of offers) assert.equal(idx(d, yagi) >= 0, hand === 'diviner')
    assert.ok(g.flags.success)
  }
})

test('A recorded second Yagi window still restores the original choice and can continue', () => {
  const g = new Match('old-offer', decks.mirror, decks.docklands)
  g.active = 'runner'
  step(g, 'keep')
  step(g, 'keep')
  const server = install(g, 'superconducting_hub', 'new').server!
  live(g, 'palisade', server)
  const yagi = scored(g, 'project_yagi_uda', 1)
  add(g, 'diviner')
  step(g, 'credit')
  const run = g.project('runner').actions.find(a => a.kind === 'run' && a.server === server)!
  g.record('runner', run.key)
  assert.equal(g.project('corp').window, 'initiation')
  const view = g.project('corp')
  const i = view.actions.findIndex(a => a.kind === 'continue')
  g.resume('corp', { choice: g.menu()[i], route: [['runner/approach-ice', false], ['corp/approach-ice', true]] })
  assert.equal(g.project('corp').window, 'approach-ice')
  assert.ok(g.project('corp').actions.some(a => a.card === yagi.uid))
  step(g, 'continue')
  assert.equal(g.project('runner').window, 'encounter-ice')
})

test('Approach reopens after a Runner play or a matching Mitra trigger and respects manual stops', () => {
  for (const mode of ['ability', 'mitra', 'offsite', 'always', 'able', 'hold']) {
    const g = fixture('jinteki_restoring_humanity')
    const server = install(g, 'superconducting_hub', 'new').server!
    live(g, 'palisade', server)
    scored(g, 'project_yagi_uda', 1)
    add(g, 'diviner')
    if (mode === 'mitra' || mode === 'offsite') live(g, 'mitra_aman', mode === 'mitra' ? server : 'new')
    if (mode === 'always' || mode === 'able') g.apply('corp', 'stop/approach-ice/' + mode)
    if (mode === 'ability') {
      install(g, 'no_free_lunch')
      g.apply('runner', 'stop/approach-ice/always')
    }
    const offers = run(g, server, d => {
      if (mode === 'hold' && d.side === 'corp' && d.window === 'initiation') g.apply('corp', 'hold')
      if (mode === 'ability' && d.side === 'runner' && d.window === 'approach-ice') {
        const gain = d.options.findIndex(o => o.abilityMode === 'gain')
        if (gain >= 0) return gain
      }
    })
    assert.deepEqual(windows(offers), mode === 'offsite' ? ['initiation'] : ['initiation', 'approach-ice'], mode)
  }
})

test('Mitra still acts before facedown ice and a pass cannot suppress the actual rez decision', () => {
  const g = fixture('jinteki_restoring_humanity')
  const root = install(g, 'mitra_aman', 'new')
  const ice = install(g, 'palisade', root.server)
  const offers = run(g, root.server!)
  assert.deepEqual(windows(offers), ['initiation', 'approach-ice', 'approach-server'])
  assert.ok(idx(offers[0], root) >= 0)
  assert.equal(idx(offers[0], ice), -1)
  assert.ok(idx(offers[1], ice) >= 0)
})

test('Both teaching decks keep the ice and root decisions and skip impossible specialty rezzes', () => {
  for (const format of ['starter', 'boosted']) {
    const g = new Match('teaching', decks[format + '-corp'], decks[format + '-runner'])
    g.active = 'runner'
    g.corp.credits = g.runner.credits = 15
    const server = install(g, 'superconducting_hub', 'new').server!
    install(g, 'cleaver')
    install(g, 'carmen')
    install(g, 'palisade', server)
    install(g, 'palisade', server)
    const rezIce = (d: Decision) => {
      const i = d.options.findIndex(o => o.kind === 'rez' && o.card === g.run?.ice?.uid)
      if (i >= 0) return i
    }
    const offers = run(g, server, rezIce)
    assert.deepEqual(windows(offers), ['approach-ice', 'approach-ice', 'approach-server'])
    assert.ok(offers.slice(0, 2).every(d => d.options.some(a => a.kind === 'rez')))
    install(g, 'offworld_office', server)
    assert.deepEqual(windows(run(g, server)), ['approach-server'])
    install(g, 'nico_campaign', 'new')
    install(g, 'tithe', 'hq')
    install(g, 'bran_1_0', 'hq')
    g.corp.credits = 15
    g.runner.credits = 24
    const hq = run(g, 'hq', rezIce)
    assert.deepEqual(windows(hq), ['approach-ice', 'approach-ice'])
    assert.ok(hq.every(d => d.options.some(a => a.kind === 'rez')))
  }
})

test('A post-rez Prāna bluff requires plausible funds, including credits hosted in the remote', () => {
  for (const asset of ['prana_condenser', 'superconducting_hub']) for (const funds of ['none', 'pool', 'hosted']) {
    const g = fixture('jinteki_restoring_humanity')
    const hidden = install(g, asset, 'new')
    if (funds === 'hosted') live(g, 'mahkota_langit_grid', hidden.server)
    const ice = install(g, 'tithe', 'hq')
    install(g, 'carmen')
    g.corp.credits = funds === 'pool' ? 2 : 1
    const offers = run(g, 'hq', d => d.window === 'approach-ice' && !ice.rezzed ? idx(d, ice) : undefined)
    assert.deepEqual(windows(offers), funds === 'none' ? ['approach-ice'] : ['approach-ice', 'approach-ice'])
    if (funds !== 'none') {
      assert.equal(offers[1].pause?.reason, 'board')
      assert.equal(idx(offers[1], hidden) >= 0, asset === 'prana_condenser')
    }
  }
})

test('Only a public format can rule out Prāna or the early Mitra bluff for a constructed identity', () => {
  for (const format of [undefined, 'system_gateway', 'core', 'startup', 'standard', 'open']) {
    const g = new Match('format', decks.mirror, decks.docklands, undefined, undefined, false, format)
    g.active = 'runner'
    g.runner.credits = g.corp.credits = 20
    const site = install(g, 'nico_campaign', 'new').server!
    live(g, 'palisade', site)
    live(g, 'tithe', 'hq')
    install(g, 'cleaver')
    install(g, 'carmen')
    const prana = !format || format === 'standard' || format === 'open'
    assert.deepEqual(windows(run(g, 'hq')), prana ? ['approach-ice'] : [], format)
    assert.deepEqual(windows(run(g, site)), format === 'system_gateway'
      ? ['approach-server'] : ['initiation', 'approach-server'], format)
  }
})
