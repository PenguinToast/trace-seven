import test from 'node:test'
import assert from 'node:assert/strict'
import { cards } from '../../catalog.ts'
import { paidAbilities } from '../../engine/actions.ts'
import { add, fixture, next, play, put, rez, run } from '../rulings/rigCases.ts'

test('CR 3.9.5 · every breaker checks ice type, strength and encounter timing before interfacing', () => {
  // Use three common single-type ice. Supply each breaker's special cost
  // or prerequisite, so skipping every ability cannot satisfy the test.
  for (const card of Object.values(cards).filter(c => c.subtypes.includes('icebreaker'))) {
    for (const [id, subtype] of [['palisade', 'fracter'], ['tithe', 'killer'], ['diviner', 'decoder']]) {
      const g = fixture(), ice = rez(g, id)
      add(g, 'sure_gamble')
      const p = put(g, card.id)
      if (p.id === 'umbrella') put(g, 'botulus')
      if (p.id === 'audrey_v2') p.counters.virus = 1
      if (p.id === 'matryoshka') g.host(p, add(g, card.id))
      if (p.id === 'tunnel_vision') g.flags['mark:hq'] = 1
      const r = run(g, ice)
      const context = card.title + ' against ' + ice.card.title
      const matches = card.subtypes.includes(subtype) || card.subtypes.includes('ai')
      const menu = () => paidAbilities(g, 'runner', r.phase, false, false).filter(o => o.card === p.uid)
      // A pump or multi-step shortcut may be legal below strength.
      const direct = () => menu().some(o => o.breakCount || p.id === 'banner')
      r.boosts[p.uid] = g.strength(ice) - g.strength(p)
      assert.ok(!direct(), context + ' before the encounter')
      r.phase = 'encounter-ice'
      assert.equal(direct(), matches, context + ' at equal strength')
      r.boosts[p.uid]--
      assert.ok(!direct(), context + ' below strength')
      if (!matches)
        assert.ok(!menu().some(o => o.breakQuote || o.dynamic === 'auto-pump-and-break'), context)
    }
  }
})

test('Banner stops barrier subroutines but cannot stop Event Horizon’s paid trash ability', () => {
  const g = fixture(), ice = rez(g, 'event_horizon')
  put(g, 'chromatophores') // Makes the sentry a barrier too.
  const banner = put(g, 'banner')
  g.apply('corp', 'stop/encounter-ice/able')
  play(g.makeRun('hq'), d => {
    if (d.phase !== 'encounter-ice') return next(d)
    const source = d.side === 'runner' ? banner : ice
    const i = d.options.findIndex(o => o.card === source.uid)
    return i >= 0 ? i : next(d)
  })
  assert.equal(g.runner.credits, 28)
  assert.ok(g.project('corp').log.includes('Runner spends 2 credits · Banner · Event Horizon’s subroutines can’t end the run this encounter'))
  assert.equal(ice.zone, 'discard')
  assert.ok(!g.flags.success)
})

test('Paying the ice directly reports one price per activation, even for a partial break', () => {
  for (const [id, subs, price] of [
    ['ansel_2_0', [1], '2 clicks'],
    ['ansel_2_0', [0, 1], '2 clicks'],
    ['n_pot', [1], '3 credits'],
  ] as const) {
    const g = fixture(), ice = rez(g, id)
    run(g, ice).phase = 'encounter-ice'
    const offer = paidAbilities(g, 'runner', 'encounter-ice', false, false).find(o => o.card === ice.uid)
    assert.ok(offer?.breakSelected)
    play(offer.breakSelected([...subs]))
    const count = subs.length === 1 ? '1 subroutine' : '2 subroutines'
    for (const seat of ['runner', 'corp'] as const)
      assert.deepEqual(g.project(seat).log.filter(line => /spends|breaks/.test(line)),
        [`Runner spends ${price} and breaks ${count} · ${ice.card.title}`])
  }
})

test('Penrose spends stealth for strength and a run credit to break a barrier only on its install turn', () => {
  const g = fixture(), ice = rez(g, 'palisade', 'new')
  const mantle = put(g, 'mantle'), azimat = put(g, 'azimat'), p = put(g, 'penrose')
  const r = run(g, ice)
  r.phase = 'encounter-ice'
  g.runner.credits = 0
  r.credits = 1
  const menu = () => paidAbilities(g, 'runner', r.phase, false, false).filter(o => o.card === p.uid)
  const boost = menu().find(o => o.dynamic === 'pump')
  assert.ok(boost)
  play(boost.exec!())
  assert.equal(g.strength(p), 5)
  assert.equal(mantle.counters.credit, 0)
  assert.equal(r.credits, 1)
  assert.ok(!menu().some(o => o.dynamic === 'pump'))
  const sub = menu().find(o => o.breakCount)
  assert.ok(sub)
  play(sub.exec!())
  assert.ok(r.subs[0].broken)
  assert.equal(r.credits, 0)
  assert.equal(azimat.counters.credit, 2)

  r.subs[0].broken = false
  assert.ok(!menu().some(o => o.breakCount)) // Azimat is restricted to trash costs.
  r.credits = 1
  g.serial++
  assert.ok(!menu().some(o => o.breakCount))
})
