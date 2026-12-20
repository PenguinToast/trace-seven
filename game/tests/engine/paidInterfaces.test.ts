import { baseDesign } from '../../reboot.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import { cards } from '../../catalog.ts'
import { cardAbilities } from '../../engine/actions.ts'
import { blockedBreaks, outsidePumps } from '../../engine/breakers.ts'
import { english } from '../../engine/messages.ts'
import { attachInstalled, def } from '../../engine/pieces.ts'
import { needClicks } from '../../engine/requirements.ts'
import { add, fixture, mock, next, play, put, rez, run } from '../rulings/rigCases.ts'

test('CR 3.9.5 · every breaker checks ice type, strength and encounter timing before interfacing', () => {
  // Use three common single-type ice. Supply each breaker's special cost
  // or prerequisite, so skipping every ability cannot satisfy the test.
  for (const card of Object.values(cards).filter(c => c.subtypes.includes('icebreaker'))) {
    for (const [id, subtype] of [['palisade', 'fracter'], ['tithe', 'killer'], ['diviner', 'decoder']]) {
      const g = fixture(), ice = rez(g, id)
      add(g, 'sure_gamble')
      const p = put(g, card.id)
      const design = baseDesign(p.id)
      if (card.subtypes.includes('klesha')) ice.counters.virus = 1
      if (design === 'dai_v') put(g, 'mantle').counters.credit = 2
      if (design === 'umbrella') put(g, 'botulus')
      if (design === 'switchblade') put(g, 'mantle')
      if (design === 'musaazi' || design === 'yusuf') p.counters.virus = 1
      if (design === 'mammon') p.counters.power = 1
      if (design === 'god_of_war' || design === 'audrey_v2') p.counters.virus = 1
      if (design === 'matryoshka') g.host(p, add(g, card.id))
      if (design === 'tunnel_vision') g.flags['mark:hq'] = 1
      const r = run(g, ice)
      const context = card.title + ' against ' + ice.card.title
      if (design === 'baba_yaga') g.rehost(p, put(g, 'corroder'))
      if (design === 'ika' || design === 'knight') g.rehost(ice, p)
      if (design === 'wyrm') r.boosts[ice.uid] = -g.strength(ice)
      const matches = design === 'endless_hunger' ? g.subs(ice).some(s => s.label === 'End the run.')
        : design === 'sadyojata' ? ice.card.subtypes.length >= 3
        : design === 'vamadeva' ? g.subs(ice).length === 1
        : design === 'aghora' ? (ice.card.cost ?? 0) >= 5
        : design === 'baba_yaga' || design === 'chameleon' ? subtype === 'fracter' : design === 'deus_x' ? ice.card.subtypes.includes('ap')
        : design === 'reboot_walrus' ? subtype === 'fracter' || ice.card.subtypes.some(t => t === 'ap' || t === 'destroyer')
        : design === 'sharpshooter' ? ice.card.subtypes.includes('destroyer')
        : design === 'gingerbread' ? ice.card.subtypes.includes('tracer')
        : card.subtypes.includes(subtype) || card.subtypes.includes('ai')
      const menu = () => cardAbilities(g, 'runner', { phase: r.phase }).filter(o => o.card === p.uid)
      // A pump or multi-step shortcut may be legal below strength.
      const direct = () => menu().some(o => o.breakCount || design === 'banner' || design === 'flashbang' && o.creditCost === 6)
      r.boosts[p.uid] = g.strength(ice) - g.strength(p)
      assert.ok(!direct(), context + ' before the encounter')
      r.phase = 'encounter-ice'
      assert.equal(direct(), matches, context + ' at equal strength')
      const printed = menu().some(a => a.breakCount)
      r.boosts[p.uid]--
      assert.ok(!direct(), context + ' below strength')
      // A combined boost-and-break can still offer the same activation.
      // Every other printed break should explain the gap at this ice only.
      const disabled = [...blockedBreaks(g, p, r.phase), ...def(p).abilities?.unavailable(g, p, 'runner', r.phase) ?? []]
      const retained = disabled.some(a => a.encounterBreak === ice.uid)
      if (printed && !retained) {
        assert.ok(menu().some(a => a.dynamic === 'pump' && a.encounterBreak === ice.uid), context)
        g.runner.credits = 0
        assert.ok(def(p).abilities!.unavailable(g, p, 'runner', r.phase).some(a => a.encounterBreak === ice.uid), context)
      }
      if (!matches) {
        assert.equal(retained, false, context)
        assert.ok(!menu().some(o => o.breakQuote || o.dynamic === 'auto-pump-and-break'), context)
      }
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
    const offer = cardAbilities(g, 'runner', { phase: 'encounter-ice' }).find(o => o.card === ice.uid)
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
  const menu = () => cardAbilities(g, 'runner', { phase: r.phase }).filter(o => o.card === p.uid)
  const barrier = def(p).abilities!.unavailable(g, p, 'runner', r.phase).find(a => a.kind === 'break')!
  assert.equal(english(barrier.terms.detail!), 'barrier')
  assert.equal(barrier.encounterBreak, ice.uid)
  const [decoder] = blockedBreaks(g, p, r.phase)
  assert.equal(english(decoder.terms.detail!), 'code gate')
  assert.equal(decoder.encounterBreak, undefined)
  const boost = menu().find(o => o.dynamic === 'pump')
  assert.ok(boost)
  play(boost.exec!())
  assert.equal(g.strength(p), 5)
  assert.equal(mantle.counters.credit, 0)
  assert.equal(r.credits, 1)
  assert.ok(!menu().some(o => o.dynamic === 'pump'))
  const sub = menu().find(o => o.breakCount)
  assert.ok(sub)
  assert.deepEqual(sub.terms, barrier.terms)
  play(sub.exec!())
  assert.ok(r.subs[0].broken)
  assert.equal(r.credits, 0)
  assert.equal(azimat.counters.credit, 2)

  r.subs[0].broken = false
  assert.ok(!menu().some(o => o.breakCount)) // Azimat is restricted to trash costs.
  r.credits = 1
  g.serial++
  assert.ok(!menu().some(o => o.breakCount))
  assert.ok(!def(p).abilities!.unavailable(g, p, 'runner', r.phase).some(a => a.encounterBreak))
})

test('A spent hosted tool explains its cost at its host only, while there are targets to break', () => {
  const g = fixture(), host = rez(g, 'palisade'), p = put(g, 'botulus'), other = rez(g, 'diviner')
  assert.equal(p.host, host)
  const blocked = () => def(p).abilities!.unavailable(g, p, 'runner', 'encounter-ice')
  p.counters.virus = 0
  run(g, other).phase = 'encounter-ice'
  assert.ok(!blocked().some(a => a.encounterBreak))
  const r = run(g, host)
  r.phase = 'encounter-ice'
  assert.equal(blocked()[0].encounterBreak, host.uid)
  assert.equal('key' in blocked()[0], false)
  p.counters.virus = 1
  assert.ok(!blocked().length)
  assert.ok(cardAbilities(g, 'runner', { phase: r.phase }).some(a => a.card === p.uid && a.breakCount))
  p.counters.virus = 0
  r.subs[0].broken = true
  assert.ok(!blocked().some(a => a.encounterBreak))
})

test('Outside an encounter, the pump price and duration survive loss of funding', () => {
  for (const id of ['unity', 'propeller']) for (const retained of [false, true]) {
    const g = fixture(), p = put(g, id)
    if (retained) assert.equal(put(g, 'gamedragon_pro').host, p)
    const r = run(g)
    r.phase = 'movement'
    const offer = () => outsidePumps(g, 'all').find(o => o.card === p.uid)
    const funded = offer()
    assert.equal(english(funded!.terms!.detail!), retained ? 'this run' : 'expires immediately')
    if (id === 'propeller') p.counters.power = 0
    else g.runner.credits = 0
    assert(!offer())
    const blocked = [
      ...blockedBreaks(g, p, r.phase),
      ...def(p).abilities?.unavailable(g, p, 'runner', r.phase) ?? [],
    ].filter(a => a.kind === 'pump')
    assert.equal(blocked.length, 1)
    assert.deepEqual(blocked[0].terms, funded!.terms)
  }
})

test('An ice ability’s price and printed batch independently govern eligibility and targeting', () => {
  const g = fixture(), ice = rez(g, 'ansel_2_0')
  // Model a second ice that charges two clicks to break a single subroutine.
  const single = rez(g, mock(ice.id, { ...def(ice), iceBreakCount: 1 }))
  for (const [source, count] of [[ice, 2], [single, 1]] as const) {
    const r = run(g, source)
    r.phase = 'encounter-ice'
    const offer = () => cardAbilities(g, 'runner', { phase: r.phase }).find(o => o.card === source.uid)
    g.runner.clicks = 1
    assert(!offer())
    const [blocked] = blockedBreaks(g, source, r.phase)
    assert.deepEqual(blocked.reason, needClicks(2, 1))
    assert.equal(blocked.encounterBreak, source.uid)
    const other = source === ice ? single : ice
    assert.equal(blockedBreaks(g, other, r.phase)[0].encounterBreak, undefined)
    g.runner.clicks = 2
    const legal = offer()!
    assert.deepEqual(legal.terms, blocked.terms)
    assert.equal(legal.breakQuote!.max, count)
    play(legal.breakSelected!(Array.from({ length: count }, (_, i) => i)))
    assert.equal(g.runner.clicks, 0)
    assert.equal(r.subs.filter(s => s.broken).length, count)
  }
})

test('A restricted interface keeps its printed batch and price when its target changes', () => {
  for (const [id, target, count] of [['tunnel_vision', 'diviner', 2], ['umbrella', 'diviner', 3], ['living_mural', 'tithe', 1]] as const) {
    const g = fixture()
    // Install the Mural on ice guarding a different server.
    if (id === 'living_mural') rez(g, 'ping', 'rd')
    const p = put(g, id), ice = rez(g, target)
    const r = run(g, ice)
    r.phase = 'encounter-ice'
    g.boost(p, 10)
    const menu = () => cardAbilities(g, 'runner', { phase: r.phase }).filter(o => o.card === p.uid)
    const [blocked] = blockedBreaks(g, p, r.phase)
    assert.equal(blocked.kind, 'break')
    assert(!menu().some(o => o.breakCount || o.breakQuote || o.dynamic === 'auto-pump-and-break'))
    if (id === 'tunnel_vision') g.flags['mark:hq'] = 1
    else if (id === 'umbrella') put(g, 'botulus')
    else attachInstalled(p, ice)
    const legal = menu().find(o => o.breakCount)!
    assert.equal(legal.breakCount, count)
    assert.deepEqual(blocked.terms, legal.terms)
  }
})

test('F2P checks for tags at resolution only when the ice supplies the ability', () => {
  const g = fixture(), ice = rez(g, 'f2p'), p = put(g, 'num')
  const r = run(g, ice)
  r.phase = 'encounter-ice'
  g.boost(p, 10)
  const menu = () => cardAbilities(g, 'runner', { phase: r.phase })
  assert(menu().some(a => a.card === ice.uid && a.breakCount))
  g.runner.tags = 1
  assert.match(english(blockedBreaks(g, ice, r.phase)[0].reason), /untagged/)
  // The target could have been selected before a payment reaction gave a tag.
  play(g.breakSubs(ice, 1, [r.subs[0]]))
  assert(!r.subs[0].broken)
  play(menu().find(a => a.card === p.uid && a.breakSelected)!.breakSelected!([0]))
  assert(r.subs[0].broken)
})
