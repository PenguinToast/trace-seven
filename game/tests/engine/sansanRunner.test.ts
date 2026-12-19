import test from 'node:test'
import assert from 'node:assert/strict'
import type { Decision } from '../../engine/api.ts'
import { add, activate, exercise, fixture, identity, install, pass, pick, use } from '../rulings/corpRulingsHelpers.ts'

function runner() {
  const g = fixture()
  g.serial = 7
  g.active = 'runner'
  g.runner.credits = 30
  g.runner.clicks = 4
  g.runner.hand = []
  g.corp.hand = []
  g.corp.deck = []
  for (let i = 0; i < 10; i++) add(g, 'hedge_fund', 'deck')
  identity(g, 'iain_stirling_retired_spook')
  return g
}
const yes = (d: Decision) => (d.options.some(o => o.answer) ? d.options.findIndex(o => o.answer) : pass(d))
import { purge } from '../../engine/purge.ts'
import { isTagged } from '../../engine/requirements.ts'
import { basics, trashResourceQuote } from '../../engine/actions.ts'
import { agenda, scored } from '../rulings/corpRulingsHelpers.ts'

test('Clot prevents an immediate score, Traffic Jam taxes duplicate agendas, and a purge removes Clot', () => {
  const g = runner()
  const clot = install(g, 'clot')
  scored(g, 'hostile_takeover')
  exercise(g.play(add(g, 'traffic_jam')))
  const a = agenda(g, 'hostile_takeover')
  assert.equal(g.advancement(a), 3)
  assert.equal(g.canScore(a), false)
  exercise(purge(g))
  assert.equal(clot.zone, 'discard')
  assert.equal(g.canScore(a), true)
})

test('Paige can move copies of herself. Hayley installs another connection from grip in the same apartment', () => {
  const g = runner()
  const apartment = install(g, 'off_campus_apartment')
  g.flags['install:resource'] = 0
  identity(g, 'hayley_kaplan_universal_scholar')
  const p = add(g, 'paige_piper'),
    copy = add(g, 'paige_piper', 'deck'),
    dealer = add(g, 'drug_dealer')
  exercise(g.play(add(g, 'career_fair')), d => {
    if (d.options.some(o => o.label.includes('copies'))) return pick(d, /copies/)
    return pick(d, p, apartment, dealer)
  })
  assert.equal(copy.zone, 'discard')
  assert.equal(dealer.host, apartment)
  assert.equal(p.host, apartment)
  assert.equal(g.runner.hand.length, 2)
  const before = g.runner.credits
  exercise(g.emit('turnStart'), pass)
  assert.equal(g.runner.credits, before - 1)
  g.active = 'corp'
  exercise(g.emit('turnStart'), pass)
  assert.equal(g.runner.hand.length, 3)
})

test('The shop repeats genetics on the second occurrence only. Basic draws differ from ability draws', () => {
  const g = runner()
  for (const id of [
    'gene_conditioning_shoppe',
    'symmetrical_visage',
    'synthetic_blood',
    'beach_party',
    'adjusted_chronotype',
    'enhanced_vision',
  ])
    install(g, id)
  exercise(g.emit('turnStart'), pass)
  assert.equal(g.runner.clicks, 4)
  g.changeClicks('runner', -1)
  g.changeClicks('runner', -1)
  assert.equal(g.runner.clicks, 3)
  assert.equal(g.handSize('runner'), 10)
  for (let i = 0; i < 3; i++) exercise(basics(g, 'runner', []).find(a => a.kind === 'draw')!.exec!(), pass)
  assert.equal(g.runner.credits, 32)
  assert.equal(g.runner.clicks, 0)
  for (let i = 0; i < 3; i++) exercise(g.damage(1), pass)
  assert.equal(g.runner.hand.length, 2)
  add(g, 'hedge_fund')
  exercise(g.makeRun('archives'), pass)
})

test('Chrome Parlor suppresses cybernetic install damage. Net-Ready Eyes grants strength for one run only', () => {
  const g = runner()
  install(g, 'chrome_parlor')
  install(g, 'brain_cage')
  install(g, 'skulljack')
  install(g, 'net_ready_eyes')
  const sword = install(g, 'corroder')
  const strength = g.strength(sword)
  assert.equal(g.handSize('runner'), 8)
  assert.equal(g.mod('trashCost'), -1)
  let peak = 0
  exercise(g.makeRun('rd'), d => {
    peak = Math.max(peak, g.strength(sword))
    return d.options.some(o => o.card === sword.uid) ? pick(d, sword) : pass(d)
  })
  assert.equal(peak, strength + 1)
  assert.equal(g.strength(sword), strength)
})

test('Titanium Ribs chooses losses for its own damage and triggers I’ve Had Worse after the batch', () => {
  const g = runner()
  const a = add(g, 'ive_had_worse'),
    b = add(g, 'sure_gamble'),
    c = add(g, 'sure_gamble')
  exercise(g.install(add(g, 'titanium_ribs')), d => pick(d, a, b))
  assert.deepEqual([a.zone, b.zone, c.zone], ['discard', 'discard', 'hand'])
  assert.equal(g.runner.hand.length, 4)
})

test('DDoS forbids outermost rez. Hacktivist demands an HQ card even for cheap assets', () => {
  const g = runner()
  exercise(g.play(add(g, 'hacktivist_meeting')))
  const pad = install(g, 'pad_campaign', 'new')
  exercise(g.rez(pad))
  assert.ok(!pad.rezzed)
  const cost = add(g, 'hedge_fund')
  exercise(g.rez(pad))
  assert.ok(pad.rezzed)
  assert.equal(cost.zone, 'discard')
  use(g, install(g, 'ddos'))
  const t = install(g, 'ice_wall', 'hq')
  exercise(g.makeRun('hq'), d => {
    assert.ok(!d.options.some(o => o.kind === 'rez' && o.card === t.uid))
    return pass(d)
  })
})

test('Comet can play a follow-up Game Day. Tyson finds hardware and London Library lends a non-virus program', () => {
  const g = runner()
  const tutor = install(g, 'tyson_observatory')
  const comet = add(g, 'comet', 'deck')
  use(g, tutor, d => pick(d, comet))
  exercise(g.install(comet))
  const day = add(g, 'game_day')
  exercise(g.play(add(g, 'sure_gamble')), d => pick(d, day))
  assert.equal(day.zone, 'discard')
  assert.equal(g.runner.hand.length, 5)
  g.runner.clicks = 3
  const lib = install(g, 'london_library')
  const sword = add(g, 'corroder')
  const initial = g.runner.credits
  use(g, lib, d => pick(d, sword))
  assert.equal(sword.host, lib)
  assert.equal(g.runner.credits, initial)
  use(g, lib, d => pick(d, sword), 1)
  assert.equal(sword.zone, 'hand')
  use(g, lib, d => pick(d, sword))
  exercise(g.emit('turnEnd'), pass)
  assert.equal(sword.zone, 'discard')
})

test('On the first central success Fisk can force a draw. Analog Dreamers shuffles an unrezzed card instead of breaching', () => {
  const g = runner()
  identity(g, 'laramy_fisk_savvy_investor')
  exercise(g.play(add(g, 'fisk_investment_seminar')))
  assert.equal(g.runner.hand.length, 3)
  assert.equal(g.corp.hand.length, 3)
  const d = install(g, 'analog_dreamers')
  const t = install(g, 'pad_campaign', 'new')
  use(g, d, q => (q.focus === d ? pick(q, t) : yes(q)))
  assert.equal(t.zone, 'deck')
  assert.equal(g.corp.hand.length, 4)
  assert.ok(!g.flags['breach:rd'])
})

test('Street Peddler hosts three hidden cards. Geist draws even when the selected card no longer has a host', () => {
  const g = runner()
  identity(g, 'armand_geist_walker_tech_lord')
  const t = add(g, 'akamatsu_mem_chip', 'deck')
  const p = install(g, 'street_peddler')
  const rest = g.hosted(p).filter(q => q !== t)
  assert.ok(!t.faceup)
  use(g, p, d => pick(d, t))
  assert.ok(rest.every(q => q.zone === 'discard'))
  assert.equal(t.zone, 'installed')
  assert.equal(g.runner.hand.length, 1)
  assert.equal(g.runner.credits, 30)
})

test('Drive By trashes an exposed remote asset and Immolation replaces a discard access with destruction of its rezzed copy', () => {
  const g = runner()
  const pad = install(g, 'pad_campaign', 'new')
  exercise(g.play(add(g, 'drive_by')), d => pick(d, pad))
  assert.equal(pad.zone, 'discard')
  const wall = install(g, 'ice_wall', 'hq')
  activate(g, wall)
  const copy = add(g, 'ice_wall', 'discard')
  exercise(g.play(add(g, 'immolation_script')), d =>
    d.options.some(o => o.card === wall.uid) ? pick(d, wall) : pass(d),
  )
  assert.equal(wall.zone, 'discard')
  assert.equal(copy.zone, 'discard')
})

test('Forger prevents or removes one tag. Dorm Computer shields all tags during its run only', () => {
  const g = runner()
  const dorm = install(g, 'dorm_computer')
  activate(g, install(g, 'vasilisa', 'hq'))
  use(g, dorm, d =>
    !g.run ? pick(d, 'HQ') : d.options.some(o => /Take 1 tag/i.test(o.label)) ? pick(d, /Take 1 tag/i) : pass(d),
  )
  assert.equal(g.runner.tags, 0)
  assert.equal(dorm.counters.power, 3)
  const forger = install(g, 'forger')
  exercise(g.tag(2), yes)
  assert.equal(forger.zone, 'discard')
  assert.equal(g.runner.tags, 1)
  use(g, install(g, 'forger'))
  assert.equal(g.runner.tags, 0)
})

test('Muertos derezzes on install and offers a free rez to the Corp when uninstalled', () => {
  const g = runner()
  const wall = install(g, 'ice_wall', 'hq')
  activate(g, wall)
  const p = install(g, 'muertos_gang_member')
  assert.ok(!wall.rezzed)
  use(g, p, d => pick(d, wall))
  assert.ok(wall.rezzed)
  assert.equal(g.runner.hand.length, 1)
  const q = install(g, 'muertos_gang_member')
  exercise(g.uninstall(q, 'hand'), d => pick(d, wall))
  assert.ok(wall.rezzed)
})

test('Film Critic adds an agenda without theft. A later theft can trigger a Turntable swap and keep hosted counters', () => {
  const g = runner()
  const p = install(g, 'film_critic')
  const a = add(g, 'hostile_takeover')
  exercise(g.play(add(g, 'power_to_the_people')))
  const before = g.runner.credits
  exercise(g.makeRun('hq'), yes)
  assert.equal(a.host, p)
  assert.equal(g.flags.steal, undefined)
  assert.equal(g.runner.credits, before + 7)
  use(g, p)
  assert.equal(a.zone, 'scored')
  assert.ok(g.runner.scored.includes(a))
  const t = install(g, 'turntable')
  const b = add(g, 'hostile_takeover')
  const q = scored(g, 'project_atlas', 2)
  exercise(g.makeRun('hq'), d => (d.focus === t ? pick(d, q) : pass(d)))
  assert.ok(g.runner.scored.includes(q))
  assert.ok(g.corp.scored.includes(b))
  assert.equal(q.counters.agenda, 2)
})

test('Spoilers mills R&D, Gang Sign breaches HQ and Fan Site scores without a point', () => {
  const g = runner()
  const f = install(g, 'fan_site')
  install(g, 'spoilers')
  install(g, 'gang_sign')
  add(g, 'hedge_fund')
  const top = g.corp.deck[0]
  exercise(g.score(agenda(g, 'hostile_takeover')), pass)
  assert.equal(top.zone, 'discard')
  assert.equal(g.runner.points, 0)
  assert.ok(g.runner.scored.includes(f))
  assert.ok(g.flags['breach:hq'])
})

test('Bookmark shelters the grip, Rolodex reorders the stack, and Trope recycles cards milled by its loss', () => {
  const g = runner()
  const b = install(g, 'bookmark')
  const card = add(g, 'sure_gamble')
  use(g, b, d => pick(d, card))
  assert.equal(card.host, b)
  use(g, b, pass, 1)
  assert.equal(card.zone, 'hand')
  const fifth = g.runner.deck[4]
  const rol = add(g, 'rolodex')
  exercise(g.install(rol), d => d.options.length - 1)
  assert.equal(g.runner.deck[0], fifth)
  exercise(g.trash(rol))
  assert.equal(fifth.zone, 'discard')
  const trope = install(g, 'trope')
  exercise(g.emit('turnStart'), pass)
  use(g, trope, d => pick(d, fifth))
  assert.equal(fifth.zone, 'deck')
  assert.equal(trope.marks.removed, 1)
})

test('Hyperdriver gives three actions. DaVinci spends a successful run to install a cheap card free', () => {
  const g = runner()
  const h = install(g, 'hyperdriver')
  exercise(g.emit('turnStart'), yes)
  assert.equal(h.marks.removed, 1)
  assert.equal(g.runner.clicks, 7)
  const dav = install(g, 'davinci')
  exercise(g.makeRun('hq'), pass)
  const t = add(g, 'akamatsu_mem_chip')
  use(g, dav, d => pick(d, t))
  assert.equal(t.zone, 'installed')
  assert.equal(g.runner.credits, 30)
})

test('Paparazzi counts as tagged without a removable tag. Pavilion raises the actual resource trash price', () => {
  const g = runner()
  const p = install(g, 'paparazzi')
  install(g, 'wireless_net_pavilion')
  g.active = 'corp'
  g.corp.clicks = 3
  assert.ok(isTagged(g))
  assert.equal(g.runner.tags, 0)
  assert.equal(trashResourceQuote(g, p).price, 4)
  const before = g.corp.credits
  exercise(basics(g, 'corp', []).find(o => o.kind === 'trash-resource' && o.card === p.uid)!.exec!())
  assert.equal(g.corp.credits, before - 4)
  assert.ok(!isTagged(g))
})

test('Surfer swaps its encountered barrier with the neighboring ice and continues at the new position', () => {
  const g = runner()
  const surfer = install(g, 'surfer')
  const inner = install(g, 'enigma', 'hq')
  const wall = install(g, 'ice_wall', 'hq')
  activate(g, wall)
  let used = false
  exercise(g.makeRun('hq'), d => {
    if (d.options.some(o => o.card === surfer.uid) && !used) {
      used = true
      return pick(d, surfer)
    }
    if (d.focus === surfer) return pick(d, inner)
    return pass(d)
  })
  assert.equal(g.servers.find(s => s.id === 'hq')!.ice[0], wall)
  assert.equal(g.runner.credits, 28)
})
