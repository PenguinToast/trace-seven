import test from 'node:test'
import assert from 'node:assert/strict'
import { cards } from '../../catalog.ts'
import { basics } from '../../engine/actions.ts'
import { cardName } from '../../engine/messages.ts'
import { rezFee } from '../../engine/rez.ts'
import { add, fixture, label, next, play, put, rez, run } from '../rulings/rigCases.ts'

test('Hardware grants its printed memory only while installed', () => {
  for (const c of Object.values(cards)) {
    const mu = /^\+(\d+)\[mu\]/.exec(c.text)
    if (!mu || c.type !== 'hardware' || c.text.includes('Use the MU on')) continue
    const g = fixture()
    play(g.draw('runner', 4))
    const p = put(g, c.id)
    assert.equal(g.maxMemory(), 4 + Number(mu[1]), c.id)
    play(g.trash(p))
    assert.equal(g.maxMemory(), 4, c.id)
  }
})

test('Hand-size bonuses add to the correct seat and respect counters and core damage', () => {
  const g = fixture('haas_bioroid_precision_design')
  assert.equal(g.handSize('corp'), 6)
  play(g.draw('runner', 4))
  const hippo = put(g, 'hippocampic_mechanocytes')
  assert.equal(g.handSize('runner'), 7)
  hippo.counters.power--
  assert.equal(g.handSize('runner'), 6)
  const marrow = put(g, 'marrow')
  assert.equal(g.handSize('runner'), 8)
  play(g.trash(marrow))
  put(g, 'supercorridor')
  assert.equal(g.handSize('runner'), 6)
  g.active = 'corp'
  const hub = put(g, 'superconducting_hub', 'new')
  hub.counters.advancement = 3
  play(g.score(hub))
  assert.equal(g.handSize('corp'), 8)
  assert.equal(g.handSize('runner'), 6)
})

test('The basic advance action places a counter on facedown cards that permit advancement', () => {
  for (const c of Object.values(cards)) {
    if (!c.text.includes('You can advance this ')) continue
    const g = fixture()
    g.active = 'corp'
    const p = put(g, c.id, 'new')
    const advance = basics(g, 'corp', []).find(a => a.kind === 'advance' && a.card === p.uid)
    if (c.text.includes('You can advance this ice if it is rezzed')) {
      assert.equal(advance, undefined, c.id)
      p.rezzed = true
      assert.ok(basics(g, 'corp', []).some(a => a.kind === 'advance' && a.card === p.uid), c.id)
      continue
    }
    assert.ok(advance, c.id)
    play(advance.exec!())
    assert.equal(p.counters.advancement, 1)
    assert.equal(g.corp.credits, 29)
    assert.ok(!p.rezzed)
  }
})

test('Accessing a card from R&D discloses its title to the Corp only if it must be revealed', () => {
  for (const id of ['behold', 'byte', 'esca', 'ganked', 'increased_drop_rates', 'mavirus', 'nightmare_archive', 'hedge_fund']) {
    const g = fixture()
    play(g.draw('runner', 5))
    const p = add(g, id, 'deck')
    play(g.makeRun('rd'))
    const access = 'Access ' + p.card.title
    assert.ok(g.project('runner').log.includes(access), id)
    assert.equal(g.project('corp').log.includes(access), id !== 'hedge_fund', id)
  }
})

test('Advancement and threat strength bonuses check the current threshold', () => {
  const g = fixture()
  for (const id of ['tree_line', 'colossus', 'pharos', 'logjam']) {
    const p = rez(g, id)
    for (const n of [2, 3, 4]) {
      p.counters.advancement = n
      const bonus = id === 'pharos' ? (n >= 3 ? 5 : 0) : n
      assert.equal(g.strength(p), p.card.strength! + bonus, id)
    }
  }
  const boto = rez(g, 'boto')
  assert.equal(g.strength(boto), 4)
  g.runner.points = 4
  assert.equal(g.strength(boto), 6)
  const hyper = put(g, 'hyperbaric')
  assert.equal(g.strength(hyper), 1)
  hyper.counters.power += 2
  assert.equal(g.strength(hyper), 3)
})

test('Hosted trojans distinguish their host, adjacent ice and other servers', () => {
  const g = fixture()
  const host = rez(g, 'bathynomus', 'archives'), peer = rez(g, 'rime', 'archives')
  const other = rez(g, 'bathynomus', 'rd')
  assert.deepEqual([g.strength(host), g.strength(peer), g.strength(other)], [5, 1, 1])
  for (const id of ['monkeywrench', 'chromatophores', 'chisel']) {
    const p = put(g, id, undefined, d => d.options.findIndex(a => a.card === host.uid))
    if (id === 'chisel') p.counters.virus = 2
  }
  assert.deepEqual([g.strength(host), g.strength(peer), g.strength(other)], [1, 0, 1])
  for (const type of ['barrier', 'sentry', 'code gate']) assert.ok(g.subtype(host, type))
})

test('Ice rez discounts count other ice in the correct state and stack with Runner taxes', () => {
  const g = fixture()
  const reverb = put(g, 'reverb', 'archives'), ivik = put(g, 'ivik', 'rd')
  const gate = put(g, 'whitespace', 'hq')
  assert.deepEqual([rezFee(g, reverb), rezFee(g, ivik)], [2, 7])
  play(g.rez(gate))
  assert.deepEqual([rezFee(g, reverb), rezFee(g, ivik)], [3, 6])
  put(g, 'fransofia_ward')
  assert.deepEqual([rezFee(g, reverb), rezFee(g, ivik)], [4, 7])
  let taxed = false
  play(g.play(add(g, 'tread_lightly')), d => {
    if (g.run?.ice === ivik) {
      taxed = true
      assert.equal(rezFee(g, ivik), 10)
    }
    const rd = label(d, /^R&D$/)
    return rd < 0 ? next(d) : rd
  })
  assert.ok(taxed)
  assert.equal(rezFee(g, ivik), 7)
})

test('Hype Machine and Penumbral Toolkit discount a theft from HQ, Ghosttongue discounts events', () => {
  const g = fixture(), hype = put(g, 'hype_machine', 'new')
  assert.equal(rezFee(g, hype), 6)
  add(g, 'offworld_office')
  play(g.makeRun('hq'))
  assert.equal(rezFee(g, hype), 0)
  const kit = add(g, 'penumbral_toolkit')
  g.runner.credits = 0
  play(g.install(kit))
  assert.equal(kit.zone, 'installed')
  add(g, 'unity')
  put(g, 'ghosttongue')
  g.runner.credits = 4
  play(g.play(add(g, 'sure_gamble')))
  assert.equal(g.runner.credits, 9)
  const view = g.project('corp')
  const price = view.boardReceipts!.findLast(r => r.kind === 'price')!
  assert.equal(view.log.at(price.at - view.logCount! - 1), 'runner plays Sure Gamble')
  assert.deepEqual([price.base, price.paid, price.parts], [5, 4, [{ label: cardName(cards.ghosttongue), amount: -1 }]])
})

test('A paid rez during a run event has price modifiers but no granting card', () => {
  const g = fixture()
  rez(g, 'vovo_ozetti', 'hq')
  const ice = put(g, 'palisade', 'hq')
  put(g, 'fransofia_ward')
  play(g.play(add(g, 'tread_lightly')), d => {
    const pick = d.options.findIndex(o => o.server === 'hq' || o.kind === 'rez' && o.card === ice.uid)
    return pick < 0 ? next(d) : pick
  })
  const view = g.project('runner')
  const price = view.boardReceipts!.findLast(r => r.kind === 'price')!
  assert.equal(view.log.at(price.at - view.logCount! - 1), 'Corp rezzes Palisade for 5 credits')
  assert.deepEqual([price.base, price.paid], [3, 5])
  assert.deepEqual(price.parts.toSorted((a, b) => a.amount - b.amount), [
    { label: cardName(cards.vovo_ozetti), amount: -2 },
    { label: cardName(cards.fransofia_ward), amount: 1 },
    { label: cardName(cards.tread_lightly), amount: 3 },
  ])
})

test('Bling lets its owner play a hosted event through the basic action', () => {
  const g = fixture(), event = g.runner.deck[0]
  put(g, 'bling', undefined, d => label(d, /^Yes/))
  const offered = basics(g, 'runner', []).find(a => a.card === event.uid && a.kind === 'play')
  assert.ok(offered)
  play(offered.exec!())
  assert.equal(g.runner.credits, 34)
  assert.equal(event.zone, 'discard')
})

test('Backroom Machinations and a second Megaprix Qualifier supply their full agenda points', () => {
  const g = fixture()
  add(g, 'megaprix_qualifier')
  play(g.makeRun('hq'))
  assert.equal(g.runner.points, 1)
  g.active = 'corp'
  play(g.tag(1))
  play(g.play(add(g, 'backroom_machinations')))
  const p = put(g, 'megaprix_qualifier', 'new')
  p.counters.advancement = 3
  play(g.score(p))
  assert.equal(g.corp.points, 3)
  assert.equal(g.runner.points, 1)
})

test('Trashed Tucana still installs and rezzes discounted ice when the agenda is stolen', () => {
  const g = fixture()
  const office = put(g, 'offworld_office', 'new'), grid = rez(g, 'tucana', office.server)
  const ice = add(g, 'palisade', 'deck')
  run(g, undefined, office.server)
  play(g.access(grid), d => label(d, /^Trash/))
  assert.equal(grid.zone, 'discard')
  play(g.access(office), d => d.prompt?.startsWith('Search R&D') ? label(d, /^Yes/) : next(d))
  assert.ok(ice.rezzed)
  assert.ok(g.project('runner').log.includes('Corp rezzes Palisade for 0 credits · Tucana'))
  assert.equal(g.corp.credits, 30)
})

test('Urban Art funds an installation while Methuselah funds costs only during runs', () => {
  const g = fixture()
  const art = put(g, 'urban_art_vernissage'), meth = put(g, 'methuselah')
  g.store(art, 2)
  g.store(meth, 2)
  g.runner.credits = 0
  assert.equal(g.money('runner', 'install'), 2)
  assert.equal(g.money('runner', 'play'), 0)
  const p = add(g, 'gauss')
  play(g.install(p))
  assert.equal(p.zone, 'installed')
  assert.equal(art.counters.credit, 0)
  run(g)
  assert.equal(g.money('runner', 'ability', p), 2)
  play(g.fund('runner', 2, { purpose: 'ability', target: p }))
  assert.equal(meth.counters.credit, 0)
})

test('Bahia Bands pays only trash costs while Trick Shot pays any run cost', () => {
  for (const id of ['bahia_bands', 'trick_shot']) {
    const g = fixture(), event = add(g, id)
    const target = add(g, 'nico_campaign', 'deck')
    g.runner.credits = event.card.cost!
    play(g.play(event), d => {
      if (d.phase === 'access' && g.runner.credits === 0 && target.zone === 'deck') {
        assert.equal(g.money('runner', 'trash', target), id === 'trick_shot' ? 6 : 4)
        assert.equal(g.money('runner', 'ability'), id === 'trick_shot' ? 6 : 0)
        return label(d, /^Trash/)
      }
      const selection = d.options.findIndex(o => o.mode === 'get-4-credits-for-trashing' || o.label === 'R&D' || o.mode === 'draw-2-cards')
      return selection < 0 ? next(d) : selection
    })
    assert.equal(target.zone, 'discard')
    assert.equal(g.runner.credits, 0)
  }
})

test('Each first-trash ability fires once when several qualifying cards leave together', () => {
  const g = fixture('nuvem_sa_law_of_the_land', 'hoshiko_shiro_untold_protagonist')
  put(g, 'aniccam')
  const resonator = rez(g, 'storgotic_resonator', 'new')
  g.active = 'corp'
  play(g.trashMany(g.corp.deck.slice(0, 2), 'corp'))
  assert.equal(g.corp.credits, 32)
  play(g.trashMany([add(g, 'wildcat_strike'), add(g, 'wildcat_strike')], 'corp'))
  assert.equal(g.runner.hand.length, 1)
  assert.equal(resonator.counters.power, 1)

  const h = fixture('epiphany_analytica_nations_undivided')
  const cacophony = put(h, 'cacophony')
  play(h.trashMany(h.corp.deck.slice(0, 2), 'runner'))
  assert.equal(h.corp.identity.counters.power, 1)
  assert.equal(cacophony.counters.power, 1)
})

test('Hush removes only the additional HQ subroutine from Winchester', () => {
  const g = fixture(), ice = rez(g, 'winchester')
  assert.equal(g.subs(ice).length, 3)
  const hush = put(g, 'hush')
  assert.equal(g.subs(ice).length, 2)
  play(g.trash(hush))
  assert.equal(g.subs(ice).length, 3)
})

test('AirbladeX can prevent more damage when priority returns after Prāṇa Condenser', () => {
  const g = fixture(), shield = put(g, 'airbladex_jsrf_ed')
  const condenser = rez(g, 'prana_condenser', 'new')
  play(g.draw('runner', 3))
  run(g)
  play(g.damage(3, 'net'), d => d.options.findIndex(a => d.side === 'corp' ? a.answer : a.mode === 1))
  assert.equal(condenser.counters.power, 1)
  assert.equal(shield.counters.power, 1)
  assert.equal(g.runner.hand.length, 3)
})
