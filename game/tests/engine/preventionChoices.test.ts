import assert from 'node:assert/strict'
import test from 'node:test'
import { registry, type Decision } from '../../engine/api.ts'
import { catalog } from '../../engine/effects.ts'
import { english } from '../../engine/messages.ts'
import { publicAction } from '../../engine/projection.ts'
import { compactAction, restoreAction } from '../../engine/recordedMessages.ts'
import { preventionMenu } from '../../ui/table/encounterOffers.ts'
import { add, fixture, next, play, put, rez, run } from '../rulings/rigCases.ts'

// Exercise both printed opt-outs before damage and reactions during damage.
// A newly registered preventer must account for its quoted and actual effects.
test('Every printed prevention offer prices the actual reduction, cost and benefit', () => {
  const covered = new Set<string>()
  function menu(g: ReturnType<typeof fixture>, d: Decision) {
    const actions = d.options.map((o, i) => publicAction(g, o, String(i)))
    const type = g.flags['damage:core'] ? 'core' as const : g.flags['damage:meat'] ? 'meat' as const : 'net' as const
    const amount = g.flags['damage:' + type]
    const hit = amount ? { amount, type, prevented: 0 } : undefined
    const shown = preventionMenu(actions, hit)
    assert.ok(shown, d.prompt)
    covered.add(d.focus!.id)
    for (const { action, left, terms } of shown.offers) {
      assert.equal(terms.prevention?.amount, shown.hit.amount - left)
      assert.equal(english(terms.effect), 'Prevent ' + (shown.hit.amount - left))
      assert.deepEqual(restoreAction(compactAction(action)).terms, terms)
    }
    const older = actions.map(a => ({ ...a, terms: a.terms && { ...a.terms, prevention: undefined } }))
    assert.equal(!!preventionMenu(older, hit), shown.skip.mode === 0)
    assert.equal(preventionMenu([...actions, shown.skip], hit), undefined)
    return shown
  }
  const g = fixture(), shield = put(g, 'airbladex_jsrf_ed'), condenser = rez(g, 'prana_condenser', 'new')
  const before = g.corp.credits
  run(g)
  play(g.damage(4, 'net'), d => {
    const { offers } = menu(g, d)
    if (d.side === 'corp') {
      const offer = offers[0]
      assert.equal(offer.left, 0)
      assert.equal(english(offer.terms.prevention!.gain!), 'Gain 3₡ · +1 power')
      return Number(offer.action.key)
    }
    for (const { action, terms } of offers) {
      assert.equal(english(terms.cost!), action.mode + ' power')
      assert.equal(!!terms.detail, action.mode === shield.counters.power)
    }
    assert.equal(offers.at(-1)!.left, 1)
    return Number(offers.at(-1)!.action.key)
  })
  assert.equal(g.winner, undefined)
  assert.equal(shield.zone, 'discard')
  assert.equal(condenser.counters.power, 1)
  assert.equal(g.corp.credits, before + 3)

  for (const pay of [false, true]) {
    const h = fixture(), p = put(h, 'mr_hendrik', 'hq')
    h.runner.clicks = 3
    const access = () => play(h.access(p), d => {
      if (d.side === 'corp') return d.options.findIndex(a => a.answer)
      if (!d.options.some(a => a.answer)) return next(d)
      const { offers: [offer], skip, hit } = menu(h, d)
      assert.equal(hit.type, 'core')
      assert.equal(hit.amount, 1)
      assert.equal(english(offer.terms.cost!), 'Lose 3 clicks')
      return Number((pay ? offer.action : skip).key)
    })
    if (pay) access()
    else assert.throws(access, () => h.winCondition === 'flatline')

    assert.equal(h.runner.clicks, pay ? 0 : 3)
    assert.equal(h.winner, pay ? undefined : 'corp')
    assert.deepEqual(h.project('runner').events!.find(e => e.kind === 'prevent')?.damage,
      pay ? { type: 'core', prevented: 1, remaining: 0 } : undefined)

    const m = fixture(), response = add(m, 'measured_response')
    const credits = m.runner.credits
    const apply = () => play(registry.measured_response.play!(m, response), d => {
      const { offers: [offer], skip, hit } = menu(m, d)
      assert.equal(hit.type, 'meat')
      assert.equal(hit.amount, 4)
      assert.equal(english(offer.terms.cost!), '8₡')
      return Number((pay ? offer.action : skip).key)
    })
    if (pay) apply()
    else assert.throws(apply, () => m.winCondition === 'flatline')

    assert.equal(m.runner.credits, credits - (pay ? 8 : 0))
    assert.equal(m.winner, pay ? undefined : 'corp')
    assert.deepEqual(m.project('runner').events!.find(e => e.kind === 'prevent')?.damage,
      pay ? { type: 'meat', prevented: 4, remaining: 0 } : undefined)
  }

  {
    const h = fixture(), beat = put(h, 'heartbeat'), harbinger = put(h, 'harbinger')
    play(h.damage(1, 'core'), d => {
      const payment = d.options.findIndex(o => o.card === harbinger.uid)
      return payment >= 0 ? payment : Number(menu(h, d).offers[0].action.key)
    })
    assert.equal(h.runner.core, 0)
    assert.equal(beat.zone, 'installed')
    assert.equal(harbinger.faceup, false)
  }
  for (const [id, type, amount] of [
    ['biometric_spoofing', 'core', 2], ['jarogniew_mercs', 'meat', 4], ['net_shield', 'net', 1], ['deus_x', 'net', 2], ['crash_space', 'meat', 3], ['reboot_crash_space', 'meat', 3], ['plascrete_carapace', 'meat', 4],
  ] as const) {
    const h = fixture(), p = put(h, id)
    const credits = h.runner.credits
    play(h.damage(amount, type), d => {
      const { offers } = menu(h, d)
      return Number(offers.find(o => o.left === 0)!.action.key)
    })
    assert.equal(h.runner.credits, credits - +(id === 'net_shield'))
    assert.equal(p.zone, id === 'net_shield' ? 'installed' : 'discard')
  }
  {
    const h = fixture(), bio = put(h, 'bio_modeled_network')
    add(h, 'sure_gamble')
    play(h.damage(3, 'net'), d => Number(menu(h, d).offers.find(o => o.left === 1)!.action.key))
    assert.equal(bio.zone, 'discard')
    assert.equal(h.runner.hand.length, 0)
  }
  for (const type of ['net', 'core'] as const) {
    const c = fixture()
    put(c, 'caldera')
    c.runner.credits = 6
    play(c.damage(2, type), d => Number(menu(c, d).offers.find(o => o.left === 0)!.action.key))
    assert.equal(c.runner.credits, 0)
    assert.equal(c.runner.core, 0)
    const h = fixture(), filter = put(h, 'feedback_filter')
    h.runner.credits = 6
    play(h.damage(2, type), d => Number(menu(h, d).offers.find(o => o.left === 0)!.action.key))
    assert.equal(h.runner.credits, type === 'net' ? 0 : 6)
    assert.equal(filter.zone, type === 'net' ? 'installed' : 'discard')

    for (const id of ['monolith', 'reboot_monolith']) {
      const m = fixture()
      put(m, id)
      const programs = [add(m, 'cloak'), add(m, 'sahasrara')]
      play(m.damage(2, type), d => d.options.some(o => o.card) ? 0 : Number(menu(m, d).offers[0].action.key))
      assert.ok(programs.every(p => p.zone === 'discard'))
      assert.equal(m.winner, undefined)
    }
  }
  for (const id of ['sacrificial_clone', 'reboot_sacrificial_clone']) {
    const h = fixture(), clone = put(h, id)
    const grip = add(h, 'sure_gamble')
    const hw = put(h, 'akamatsu_mem_chip')
    const program = put(h, 'cache')
    const virtual = put(h, 'ice_carver')
    h.runner.tags = 2
    play(h.damage(7, 'meat'), d => Number(menu(h, d).offers[0].action.key))
    assert.ok([hw, clone, grip].every(t => t.zone === 'discard'))
    assert.equal(program.zone, 'installed')
    assert.equal(virtual.zone, 'installed')
    assert.equal(h.runner.tags, 0)
    assert.equal(h.runner.credits, 0)
  }
  {
    const h = fixture(), press = put(h, 'paparazzi')
    covered.add(press.id)
    play(h.damage(9, 'meat'))
    assert.equal(h.winner, undefined)
    assert.throws(() => play(h.damage(1, 'net')), () => h.winCondition === 'flatline')
  }
  {
    const h = fixture()
    const ram = put(h, 'ramujan_reliant_550_bmi')
    const deck = h.runner.deck.length
    play(h.damage(1, 'core'), d => Number(menu(h, d).offers[0].action.key))
    assert.equal(ram.zone, 'discard')
    assert.equal(h.runner.deck.length, deck - 1)
    assert.equal(h.runner.core, 0)
  }
  {
    const h = fixture(), guru = put(h, 'guru_davinder')
    covered.add(guru.id)
    h.runner.credits = 4
    play(h.damage(5, 'net'), d => d.options.findIndex(o => o.answer))
    assert.equal(h.runner.credits, 0)
    play(h.damage(5, 'meat'))
    assert.equal(guru.zone, 'discard')
    assert.equal(h.winner, undefined)
  }
  {
    const h = fixture(), path = add(h, 'the_noble_path')
    h.move(path, 'other')
    path.marks.resolving = 1
    run(h).source = path
    covered.add(path.id)
    play(h.damage(4, 'core'))
    assert.equal(h.runner.core, 0)
  }
  {
    const h = fixture(), sanctuary = put(h, 'citadel_sanctuary')
    add(h, 'sure_gamble')
    play(h.damage(5, 'meat'), d => Number(menu(h, d).offers[0].action.key))
    assert.equal(sanctuary.zone, 'discard')
    assert.equal(h.runner.hand.length, 0)
  }
  {
    const h = fixture(), p = add(h, 'on_the_lam')
    h.host(put(h, 'tech_trader'), p)
    play(h.damage(3, 'core'), d => Number(menu(h, d).offers.find(o => o.left === 0)!.action.key))
    assert.equal(p.zone, 'discard')
    assert.equal(h.runner.core, 0)
  }
  {
    const h = fixture(), drone = put(h, 'recon_drone')
    const fetal = add(h, 'fetal_ai', 'deck')
    const credits = h.runner.credits
    play(h.access(fetal), d => d.focus === drone
      ? Number(menu(h, d).offers.find(o => o.left === 0)!.action.key) : d.options.length - 1)
    assert.equal(drone.zone, 'discard')
    assert.equal(h.runner.credits, credits - 2)
  }
  // Mandatory prevention has no offer and occurs at most once per turn.
  for (const [id, amount] of [['muresh_bodysuit', 1], ['reboot_muresh_bodysuit', 2]] as const) {
    const h = fixture(), suit = put(h, id)
    covered.add(suit.id)
    play(h.damage(amount, 'meat'))
    assert.throws(() => play(h.damage(1, 'meat')), () => h.winCondition === 'flatline')
  }

  for (const id of ['tori_hanzo', 'reboot_tori_hanzo']) {
    const h = fixture(), tori = rez(h, id, 'hq')
    add(h, 'sure_gamble')
    run(h)
    const credits = h.corp.credits
    play(h.damage(3, 'net', tori), d => {
      const { offers: [offer] } = menu(h, d)
      assert.equal(offer.left, 0)
      assert.equal(english(offer.terms.detail!), 'Do 1 core damage')
      return Number(offer.action.key)
    })
    assert.equal(h.runner.core, 1)
    assert.equal(h.corp.credits, credits - 2)
  }
  // A contingent trace cannot promise a damage reduction before the bids.
  for (const successful of [false, true]) {
    const h = fixture(), p = put(h, 'no_one_home')
    for (let i = 0; i < 3; i++) add(h, 'sure_gamble')
    play(h.damage(2, 'net'), d => {
      if (d.traceBid) return d.side === 'corp' && successful ? 2 : 0
      if (d.focus === p) {
        const actions = d.options.map((o, i) => publicAction(h, o, String(i)))
        assert.ok(!preventionMenu(actions, { amount: 2, type: 'net', prevented: 0 }))
        assert.match(english(actions[0].terms!.detail!), /Trace unsuccessful.*Prevent 2/)
        covered.add(p.id)
      }
      return next(d)
    })
    assert.equal(h.runner.hand.length, successful ? 1 : 3)
    assert.equal(p.zone, 'discard')
  }
  const preventers = new Set(Object.keys(registry).filter(id => registry[id].on?.beforeDamage && !registry[id].mod?.corpMeatBonus))
  for (const { card, choose } of catalog().choices)
    if (card && /prevent.*damage/.test(choose)) preventers.add(card)
  assert.deepEqual(covered, preventers)
})
