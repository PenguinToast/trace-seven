import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { EncounterRow } from '../../engine/encounterSubs.ts'
import { registry } from '../../registry.ts'
import { canRez, rezQuote } from '../../engine/rez.ts'
import { activate, add, agenda, exercise, fixture, identity, install, live, pass, pick, run, start, step } from '../rulings/corpRulingsHelpers.ts'
import { reopen } from './restore.ts'

function board() {
  const g = fixture()
  start(g)
  return g
}

test('Echo switches faces after the first Runner turn, replacing lethal damage only while active', () => {
  const g = board()
  const p = identity(g, 'reboot_echo_memvaults_reality_reimagined')
  g.active = 'runner'
  exercise(g.emit('turnEnd'))
  assert.equal(g.runner.core, 2)
  assert.equal(g.mod('cannotFlatline'), 1)
  assert.ok(g.subtype(p, 'digital'))
  const grip = g.runner.hand.length
  exercise(g.damage(grip + 2, 'core', p))
  assert.equal(g.runner.core, 2 + grip)
  assert.equal(g.runner.hand.length, 0)
  exercise(g.emit('turnEnd'))
  assert.equal(g.runner.core, 2 + grip)
  p.marks.muted = 1
  assert.equal(g.mod('cannotFlatline'), 0)
})

test('Gandiva gates only two-point agendas and never discounts initiatives', () => {
  const g = board()
  identity(g, 'reboot_gandiva_therapeutics_tailored_security')
  const a = agenda(g, 'project_vitruvius')
  const b = agenda(g, 'nisei_mk_ii')
  const c = agenda(g, 'hostile_takeover')
  assert.equal(g.advancement(a), a.card.advancement! - 1)
  assert.equal(g.advancement(b), b.card.advancement!)
  assert.equal(g.canScore(a), false)
  assert.equal(g.canScore(b), false)
  assert.equal(g.canScore(c), true)
  g.serial++
  assert.equal(g.canScore(a), true)
})

test('Sizzler rewards the first copy of each agenda still in the score area', () => {
  const g = board()
  identity(g, 'reboot_sizzler_igniting_the_discourse')
  g.corp.badPub = 2
  const before = g.corp.credits
  for (let i = 0; i < 2; i++) exercise(g.score(agenda(g, 'project_vitruvius')), pass)
  assert.equal(g.corp.credits, before + 1)
  assert.equal(g.corp.badPub, 1)
})

test('Even an unrezzed Thistle punishes the Runner, then can recover on a Corp score', () => {
  const g = board()
  const p = install(g, 'reboot_thistle', 'new')
  const grip = g.runner.hand.length
  exercise(g.trashMany([p], 'runner'))
  assert.equal(g.runner.hand.length, grip - 1)
  exercise(g.score(agenda(g, 'project_vitruvius')), pass)
  assert.equal(p.zone, 'discard')
  exercise(g.score(agenda(g, 'project_vitruvius')), d => pick(d, 'Yes', 'New remote'))
  assert.equal(p.zone, 'installed')
  activate(g, p)
  const before = g.corp.credits
  exercise(g.emit('turnStart'))
  assert.equal(g.corp.credits, before + 1)
})

test('Kampala charges only its server, trashes on the run, and returns against a tagged Runner', () => {
  const g = board()
  const p = live(g, 'reboot_kampala_city_grid', 'archives')
  assert.equal(g.runFee('archives'), 4)
  assert.equal(g.runFee('rd'), 0)
  g.runner.credits = 4
  exercise(g.makeRun('archives'), pass)
  assert.equal(g.runner.credits, 0)
  assert.equal(p.zone, 'discard')
  exercise(g.emit('turnStart'))
  assert.equal(p.zone, 'discard')
  g.runner.tags = 1
  exercise(g.emit('turnStart'), pass)
  assert.equal(p.zone, 'discard')
  exercise(g.emit('turnStart'), d => pick(d, 'Yes'))
  assert.equal(p.zone, 'hand')
})

test('Flood the Zone needs an unbroken stay in HQ between turn boundaries', () => {
  const g = board()
  const p = add(g, 'reboot_flood_the_zone')
  const credits = g.corp.credits
  exercise(g.emit('turnEnd'), pass)
  exercise(g.emit('turnStart'))
  assert.equal(p.zone, 'hand')
  assert.ok(!g.project('runner').log.some(line => line.includes(p.card.title)))
  assert.equal(g.corp.credits, credits)
  exercise(g.emit('turnEnd'), d => pick(d, 'Reveal'))
  assert.ok(p.marks.revealedFlood)
  g.move(p, 'discard')
  g.move(p, 'hand')
  exercise(g.emit('turnStart'))
  assert.equal(g.corp.credits, credits)
  exercise(g.emit('turnEnd'), d => pick(d, 'Reveal'))
  const n = g.corp.hand.length
  exercise(g.emit('turnStart'))
  assert.equal(g.corp.credits, credits + 2)
  assert.equal(g.corp.hand.length, n)
})

test('Kaede bounces at turn start and only damages on installed or R&D access', () => {
  const g = board()
  const p = live(g, 'reboot_kaede_ueno')
  const n = g.runner.hand.length
  run(g)
  exercise(g.access(p), pass)
  assert.equal(g.runner.hand.length, n - 1)
  const before = g.corp.credits
  exercise(g.emit('turnStart'))
  assert.equal(g.corp.credits, before + 2)
  assert.equal(p.zone, 'hand')
  exercise(g.access(p), pass)
  assert.equal(g.runner.hand.length, n - 1)
  g.move(p, 'other')
  p.marks.setAsideRD = 1
  exercise(g.access(p), pass)
  assert.equal(g.runner.hand.length, n - 2)
})

test('Engagement Metrics pays in four installments and tags after it leaves play', () => {
  const g = board()
  const p = live(g, 'reboot_engagement_metrics')
  const credits = g.corp.credits
  for (let i = 0; i < 4; i++) exercise(g.emit('turnStart'))
  assert.equal(g.corp.credits, credits + 8)
  assert.equal(p.zone, 'discard')
  assert.equal(g.runner.tags, 0)
  exercise(g.emit('turnEnd'))
  assert.equal(g.runner.tags, 1)
})

test('Recycling and Nootropics income disqualify Cerevue, and CDO alternates between draws and income', () => {
  const g = board()
  live(g, 'reboot_cerevue_campaign')
  const recycle = live(g, 'reboot_recycling_plant')
  const q = add(g, 'hedge_fund')
  const credits = g.corp.credits
  exercise(g.emit('turnStart'), pass)
  assert.equal(q.zone, 'hand')
  assert.equal(g.corp.credits, credits)
  exercise(g.emit('turnStart'), d => pick(d, q))
  exercise(g.emit('turnEnd'))
  assert.equal(g.corp.credits, credits + 1)
  assert.equal(q.zone, 'discard')
  exercise(g.trash(recycle))
  const ad = live(g, 'reboot_nootropics_campaign')
  while (g.corp.hand.length < g.runner.hand.length + 3) add(g, 'hedge_fund')
  const n = g.corp.hand.length
  exercise(g.emit('turnStart'), d => pick(d, 'Yes'))
  assert.equal(g.corp.hand.length, n + 1)
  exercise(g.trash(ad))
  const cdo = live(g, 'reboot_cdo_portfolio')
  exercise(g.emit('turnStart'), d => pick(d, 'Yes'))
  exercise(g.emit('turnStart'))
  assert.equal(g.corp.hand.length, n + 2)
  assert.equal(g.corp.credits, credits + 3)
  assert.equal(cdo.counters.credit, 0)
})

test('Vulcan flips on a fully broken pass and reverts when it leaves play', () => {
  const g = board()
  const ice = live(g, 'reboot_vulcan_1_0', 'rd')
  const r = run(g)
  r.ice = ice
  r.lastEncountered = ice.marks
  r.subs = g.subs(ice).map(s => new EncounterRow(s))
  r.subs[0].broken = true
  exercise(g.emit('passIce', ice))
  assert.equal(ice.id, 'reboot_vulcan_1_0')
  r.subs[1].broken = true
  exercise(g.emit('passIce', ice))
  assert.equal(ice.id, 'reboot_mind_maze')
  assert.equal(g.strength(ice), 9 - g.runner.hand.length)
  assert.ok(g.subtype(ice, 'code gate'))
  exercise(g.uninstall(ice, 'hand'))
  assert.equal(ice.id, 'reboot_vulcan_1_0')
})

test('Caterpillar matures after three Corp starts, and loaded boards preserve Monarch', () => {
  let g = board()
  const ice = live(g, 'reboot_caterpillar', 'rd')
  for (let i = 0; i < 3; i++) exercise(g.emit('turnStart'))
  assert.equal(ice.id, 'reboot_monarch')
  assert.equal(g.subs(ice).length, 3)
  g = reopen(g)
  const restored = g.installed('corp').find(p => p.uid === ice.uid)!
  assert.equal(restored.id, 'reboot_monarch')
  exercise(g.trash(restored))
  assert.equal(restored.id, 'reboot_caterpillar')
})

test('Talent Scout and Foxtrot flip only on the indicated turn or run', () => {
  const g = board()
  const scout = live(g, 'reboot_talent_scout', 'rd')
  const fox = live(g, 'reboot_foxtrot', 'rd')
  exercise(g.emit('turnStart'))
  assert.equal(scout.id, 'reboot_talent_scout')
  g.runner.tags = 1
  exercise(g.emit('turnStart'))
  assert.equal(scout.id, 'reboot_red_carpet')
  const r = run(g)
  exercise(g.emit('runStart'))
  assert.equal(fox.id, 'reboot_foxtrot')
  r.source = add(g, 'dirty_laundry')
  exercise(g.emit('runStart', r.source))
  assert.equal(fox.id, 'reboot_blockade')
  assert.equal(g.subs(fox).length, 3)
})

test('Bowstring substitutes for an additional forfeiture without a scored agenda', () => {
  const g = board()
  const bow = live(g, 'reboot_bowstring', 'hq')
  const ice = install(g, 'reboot_kyuudoka', 'rd')
  g.corp.credits = 10
  assert.ok(canRez(g, ice))
  exercise(g.rez(ice), d => pick(d, bow))
  assert.ok(ice.rezzed)
  assert.equal(bow.zone, 'discard')
  const archer = install(g, 'archer', 'rd')
  assert.equal(canRez(g, archer), false)
  const agenda = add(g, 'hostile_takeover')
  g.move(agenda, 'scored')
  const another = install(g, 'reboot_kyuudoka', 'rd'), substitute = live(g, 'reboot_bowstring', 'hq')
  g.corp.credits = 10
  exercise(g.rez(another), d => pick(d, substitute))
  assert.ok(another.rezzed && g.corp.scored.includes(agenda))
  assert.equal(substitute.zone, 'discard')
})

test('Talent Scout offers a tag instead of ending the run, then Red Carpet charges for every tag', () => {
  const g = board(), ice = live(g, 'reboot_talent_scout', 'rd')
  let r = run(g)
  r.ice = ice
  exercise(g.fireSub(ice, g.subs(ice)[0]), d => pick(d, 'End the run'))
  assert.ok(r.ended)
  assert.equal(g.runner.tags, 0)

  r = run(g)
  r.ice = ice
  exercise(g.fireSub(ice, g.subs(ice)[0]), d => pick(d, 'Take 1 tag'))
  assert.ok(!r.ended)
  assert.equal(g.runner.tags, 1)
  g.run = undefined
  exercise(g.emit('turnStart'))
  assert.equal(ice.id, 'reboot_red_carpet')
  r = run(g)
  r.ice = ice
  for (const row of g.subs(ice).slice(0, 2)) exercise(g.fireSub(ice, row))
  assert.equal(g.runner.tags, 3)
  const toll = g.subs(ice)[2]
  g.runner.credits = 6
  exercise(g.fireSub(ice, toll), d => pick(d, /Pay/))
  assert.ok(!r.ended)
  assert.equal(g.runner.credits, 3)
  exercise(g.fireSub(ice, toll), d => pick(d, 'End the run'))
  assert.ok(r.ended)
  assert.equal(g.runner.credits, 3)
})

test('Bowstring lets the Runner keep their credits or pay three to continue', () => {
  const g = board(), ice = live(g, 'reboot_bowstring', 'rd')
  const toll = g.subs(ice)[0]
  for (const pay of [true, false]) {
    const r = run(g)
    r.ice = ice
    g.runner.credits = 3
    exercise(g.fireSub(ice, toll), d => pick(d, pay ? /Pay/ : /End the run/i))
    assert.equal(!!r.ended, !pay)
    assert.equal(g.runner.credits, pay ? 0 : 3)
  }
})

test('Bouncer and Kwolek check installed fracters, while Doublespeak checks decoders', () => {
  const g = board()
  const b = install(g, 'reboot_bouncer', 'rd')
  const k = install(g, 'reboot_kwolek', 'rd')
  const d = live(g, 'reboot_doublespeak', 'rd')
  const before = g.corp.credits
  const r = run(g)
  activate(g, b)
  assert.ok(r.ended)
  assert.equal(g.corp.credits, before + 2)
  assert.equal(g.mod('preventBreak', d), 1)
  install(g, 'gordian_blade')
  assert.equal(g.mod('preventBreak', d), 0)
  install(g, 'corroder')
  assert.equal(rezQuote(g, k).cost, k.card.cost! - 4)
  activate(g, k)
  install(g, 'crypsis')
  assert.equal(g.strength(k), k.card.strength! + 4)
})

test('Thicket takes one grip card for a break, and only on itself', () => {
  const g = board()
  const p = live(g, 'reboot_thicket', 'rd')
  const other = live(g, 'ice_wall', 'rd')
  const r = run(g)
  r.ice = other
  r.subs = g.subs(other).map(s => new EncounterRow(s))
  const offers = () => registry[p.id].abilities!(g, p, 'runner', 'encounter-ice')
  assert.equal(offers().length, 0)
  r.ice = p
  r.subs = g.subs(p).map(s => new EncounterRow(s))
  const n = g.runner.hand.length
  const chosen = g.runner.hand.at(-1)!
  exercise(offers()[0].exec!(), d => pick(d, chosen))
  assert.equal(chosen.zone, 'discard')
  assert.equal(g.runner.hand.length, n - 1)
  assert.equal(r.subs.filter(s => s.broken).length, 1)
})

test('Anglerfish removes its advance counters on encounter and reapplies one after damage', () => {
  const g = board()
  const p = live(g, 'reboot_anglerfish', 'rd')
  run(g).ice = p
  const n = g.runner.hand.length
  p.counters.advancement = 3
  exercise(registry[p.id].encounter!(g, p))
  assert.equal(p.counters.advancement, 0)
  exercise(g.fireSub(p, g.subs(p)[0]))
  assert.equal(g.runner.hand.length, n - 2)
  assert.equal(p.counters.advancement, 1)
})

test('Snickerdoodle pays and optionally draws, then trashes itself after tagging', () => {
  const g = board()
  const p = live(g, 'reboot_snickerdoodle', 'rd')
  run(g).ice = p
  const cards = g.corp.hand.length, credits = g.corp.credits
  exercise(g.fireSub(p, g.subs(p)[0]), d => pick(d, 'Yes'))
  assert.equal(g.corp.hand.length, cards + 1)
  assert.equal(g.corp.credits, credits + 3)
  exercise(g.fireSub(p, g.subs(p)[1]))
  assert.equal(g.runner.tags, 1)
  assert.equal(p.zone, 'discard')
})

test('Curator taxes assets through removal, and ends the run only after the Runner runs out of clicks', () => {
  const g = board()
  const ice = live(g, 'reboot_curator', 'rd')
  const card = add(g, 'pad_campaign')
  const r = run(g)
  r.ice = ice
  g.runner.clicks = 1
  exercise(registry[ice.id].encounter!(g, ice))
  exercise(g.fireSub(ice, g.subs(ice)[0]))
  assert.equal(g.runner.clicks, 0)
  assert.ok(!r.ended)
  exercise(g.uninstall(ice, 'hand'))
  assert.equal(g.mod('trashCost', card), 2)
  assert.equal(g.mod('trashCost', ice), 0)
  g.run = undefined
  assert.equal(g.mod('trashCost', card), 0)
  exercise(g.install(ice, 'rd', Infinity))
  activate(g, ice)
  run(g).ice = ice
  exercise(g.fireSub(ice, g.subs(ice)[0]))
  assert.ok(g.run!.ended)
})

test('Waldemar counts rezzed bioroid ice including itself, up to six', () => {
  const g = board()
  const p = live(g, 'reboot_waldemar_1_0', 'rd')
  assert.equal(g.subs(p).length, 1)
  for (let i = 0; i < 6; i++) live(g, 'eli_1_0', 'rd')
  assert.equal(g.subs(p).length, 6)
})

test('The Sisters saves an unrezzed root card before access, and Rasmin taxes a passed ice', () => {
  const g = board()
  const p = live(g, 'reboot_the_sisters')
  const target = install(g, 'project_vitruvius', p.server!)
  const ice = live(g, 'ice_wall', p.server!)
  live(g, 'reboot_rasmin_bridger', p.server!)
  const r = run(g)
  r.server = p.server!
  const before = g.runner.credits
  exercise(g.emit('passIce', ice), d => pick(d, 'End the run'))
  assert.ok(r.ended)
  assert.equal(g.runner.credits, before)
  run(g).server = p.server!
  exercise(g.emit('passIce', ice), d => pick(d, /Pay/))
  assert.equal(g.runner.credits, before - 1)
  exercise(g.emit('success'), pass)
  assert.equal(target.zone, 'installed')
  exercise(g.emit('success'), d => pick(d, target))
  assert.equal(g.corp.deck[0], target)
})

test('Almenara spends its only signal after passing, and Billboard requires a live advertisement', () => {
  const g = board()
  const ice = live(g, 'reboot_almenara', 'rd')
  const ad = install(g, 'pad_campaign', 'new')
  const sign = install(g, 'reboot_billboard', 'rd')
  const full = rezQuote(g, sign).cost
  activate(g, ad)
  assert.equal(rezQuote(g, sign).cost, full - 2)
  const before = g.corp.credits
  run(g).ice = ice
  exercise(g.emit('passIce', ice), pass)
  assert.equal(g.corp.credits, before)
  assert.equal(g.runner.tags, 0)
  assert.equal(ice.counters.power, 1)
  exercise(g.emit('passIce', ice), d => pick(d, /Yes|Give 1 tag/))
  exercise(g.emit('passIce', ice), () => assert.fail('Almenara has no power counter left'))
  assert.equal(g.corp.credits, before - 1)
  assert.equal(g.runner.tags, 1)
  assert.equal(ice.counters.power, 0)
})

test('Tenuki resolves a selected AP arrow, including its pay-or-damage choice', () => {
  const g = board()
  const source = live(g, 'reboot_tenuki', 'rd')
  const ap = live(g, 'reboot_mastiff', 'hq')
  run(g).ice = source
  const credits = g.runner.credits
  const grip = g.runner.hand.length
  exercise(g.fireSub(source, g.subs(source)[0]), d => pick(d, ap, /Pay/))
  assert.equal(g.runner.credits, credits - 1)
  assert.equal(g.runner.hand.length, grip)
  g.runner.credits = 0
  exercise(g.fireSub(source, g.subs(source)[0]), d => pick(d, ap))
  assert.equal(g.runner.hand.length, grip - 1)
})

test('The Runner can pay or suffer damage independently for each Mastiff subroutine', () => {
  for (const payments of [[1, 0, 1], [0, 1, 0]]) {
    const g = board(), ice = live(g, 'reboot_mastiff', 'rd')
    run(g).ice = ice
    for (const [i, sub] of g.subs(ice).entries()) {
      const credits = g.runner.credits, grip = g.runner.hand.length
      exercise(g.fireSub(ice, sub), d => pick(d, payments[i] ? /Pay/ : /Suffer/))
      assert.equal(g.runner.credits, credits - payments[i])
      assert.equal(g.runner.hand.length, grip - (1 - payments[i]))
    }
  }
})

test('Anklebiter bounces the fracter that would otherwise stop Bouncer firing during rez', () => {
  const g = board()
  const p = live(g, 'reboot_anklebiter', 'rd')
  const first = install(g, 'reboot_bouncer', 'rd')
  const second = install(g, 'reboot_bouncer', 'rd')
  const fracter = install(g, 'corroder')
  const r = run(g)
  r.ice = p
  activate(g, first)
  assert.ok(!r.ended)
  exercise(g.fireSub(p, g.subs(p)[0]), d => pick(d, fracter))
  assert.equal(fracter.zone, 'hand')
  activate(g, second)
  assert.ok(r.ended)
})

test('Tulpa checks the current run, while Chronal Retrofitting remembers any lost run click last turn', () => {
  const corp = decks['starter-corp']
  const g = new Match('chronal', { ...corp, cards: { ...corp.cards, reboot_tulpa: 1, reboot_chronal_retrofitting: 1 } }, decks['starter-runner'])
  start(g)
  const ice = live(g, 'reboot_tulpa', 'rd')
  exercise(g.score(agenda(g, 'reboot_chronal_retrofitting')))
  while (g.corp.hand.length > g.handSize('corp')) g.move(g.corp.hand[0], 'discard')
  function endTurn() {
    const active = g.active
    while (g[active].clicks > 0) step(g, 'credit')
    for (let i = 0; i < 30 && (g.active === active || g.project(g.actingSeat).phase !== 'action'); i++) {
      const actions = g.project(g.actingSeat).actions
      g.apply(g.actingSeat, (actions.find(a => a.kind === 'continue') || actions[0]).key)
    }
    assert.notEqual(g.active, active)
  }
  endTurn()
  const initial = g.strength(ice)
  run(g)
  g.changeClicks('runner', -1, ice)
  assert.equal(g.strength(ice), initial + 2)
  run(g)
  assert.equal(g.strength(ice), initial)
  g.run = undefined
  endTurn()
  assert.equal(g.corp.clicks, 4)
})

test('Mandatory prevention prevents taking a tag to pay Talent Scout', () => {
  const g = board()
  const ice = live(g, 'reboot_talent_scout', 'rd')
  identity(g, 'jesminder_sareen_girl_behind_the_curtain')
  const r = run(g)
  r.ice = ice
  exercise(g.fireSub(ice, g.subs(ice)[0]), d => pick(d, /Take 1 tag/))
  assert.ok(r.ended)
  assert.equal(g.runner.tags, 0)
})
