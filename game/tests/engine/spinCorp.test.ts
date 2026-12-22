import assert from 'node:assert/strict'
import test from 'node:test'
import { runCosts } from '../../engine/run.ts'
import { Match } from '../../engine.ts'
import { english, readMessageData } from '../../engine/messages.ts'
import { decks } from '../../catalog.ts'
import { add, exercise, fixture, agenda, start, step, identity, install, live, pass, pick, run, use } from '../rulings/corpRulingsHelpers.ts'

test('Strongbox taxes an agenda even when the Runner trashes the upgrade during this run', () => {
  const g = fixture()
  const box = live(g, 'strongbox', 'rd')
  const target = add(g, 'hostile_takeover', 'deck')
  run(g)
  g.runner.clicks = 0
  exercise(g.access(box), d => pick(d, /Trash/))
  assert.equal(box.zone, 'discard')
  exercise(g.access(target), d => {
    const reason = d.blockedAccess!.find(option => option.access === 'steal')!.reason
    assert.equal(english(readMessageData(JSON.parse(JSON.stringify(reason)))!), 'Additional cost · 1 click')
    return pick(d, /Leave/)
  })
  assert.equal(target.zone, 'deck')
  g.runner.clicks = 1
  exercise(g.access(target), d => pick(d, /Steal/))
  assert.equal(g.runner.points, 1)
  assert.equal(g.runner.clicks, 0)
})

test('Accelerated Diagnostics pays operation costs in the chosen order but waives extra clicks', () => {
  const g = fixture()
  const agenda = install(g, 'hostile_takeover', 'new')
  const ice = add(g, 'ice_wall', 'deck')
  const shipment = add(g, 'shipment_from_sansan', 'deck')
  const economy = add(g, 'restructure', 'deck')
  g.corp.credits = 11
  g.corp.clicks = 0
  exercise(g.play(add(g, 'accelerated_diagnostics')), d => pick(d, economy, shipment, '2', agenda))
  assert.equal(g.corp.credits, 15)
  assert.equal(g.corp.clicks, 0)
  assert.equal(agenda.counters.advancement, 2)
  assert.equal(ice.zone, 'discard')
})

test('Jackson Howard draws two or leaves the game to recover selected cards from Archives', () => {
  const g = fixture()
  const j = live(g, 'jackson_howard')
  const trash = add(g, 'shock', 'discard')
  const before = g.corp.hand.length
  g.corp.clicks = 1
  use(g, j)
  assert.equal(g.corp.hand.length, before + 2)
  use(g, j, d => pick(d, trash))
  assert.equal(trash.zone, 'deck')
  assert.equal(j.marks.removed, 1)
  const grip = g.runner.hand.length
  exercise(g.access(trash), pass)
  assert.equal(g.runner.hand.length, grip - 1)
})

test('Toshiyuki Sakai transfers advancement when swapped and the Runner can refuse the replacement', () => {
  const g = fixture()
  const sakai = install(g, 'toshiyuki_sakai', 'new')
  const target = add(g, 'project_junebug')
  sakai.counters.advancement = 2
  const server = sakai.server
  exercise(g.access(sakai), d => d.side === 'corp' ? pick(d, target) : pass(d))
  assert.equal(sakai.zone, 'hand')
  assert.equal(target.server, server)
  assert.equal(target.counters.advancement, 2)
  assert.ok(!target.rezzed)
})

test('HQ success removes Off the Grid, while Caprice can stop a run before success', () => {
  const g = fixture()
  const lock = live(g, 'off_the_grid')
  const remote = lock.server!
  assert.equal(runCosts(g, remote).fee, Infinity)
  live(g, 'caprice_nisei', 'hq')
  const r = run(g)
  r.server = 'hq'
  const panic = live(g, 'panic_button', 'hq')
  const hand = g.corp.hand.length
  use(g, panic)
  assert.equal(g.corp.hand.length, hand + 1)
  exercise(g.emit('passAllIce'), d => d.side === 'corp' ? 1 : 0)
  assert.ok(r.ended)
  assert.equal(lock.zone, 'installed')
  run(g).server = 'hq'
  exercise(g.emit('approachServer'))
  exercise(g.emit('success'))
  assert.equal(lock.zone, 'discard')
  assert.notEqual(runCosts(g, remote).fee, Infinity)
})

test('GRNDL starts ahead but with bad publicity, and Broadcast Square traces to prevent all of one gain', () => {
  const g = fixture()
  identity(g, 'grndl_power_unleashed')
  exercise(g.emit('setup'))
  assert.equal(g.corp.credits, 10)
  assert.equal(g.corp.badPub, 1)
  live(g, 'broadcast_square')
  exercise(g.badPublicity(2))
  assert.equal(g.corp.badPub, 1)
  exercise(g.badPublicity(2), d => d.side === 'runner' ? 3 : 0)
  assert.equal(g.corp.badPub, 3)
  const mills = live(g, 'elizabeth_mills')
  assert.equal(g.corp.badPub, 2)
  exercise(g.play(add(g, 'restoring_face')), d => pick(d, mills, '2'))
  assert.equal(mills.zone, 'discard')
  assert.equal(g.corp.badPub, 0)
})

test('Punitive Counterstrike uses printed stolen points and Hellion requires a resource install', () => {
  const g = fixture()
  const resource = install(g, 'daily_casts')
  const test = add(g, 'hellion_alpha_test')
  assert.ok(!g.canPlay(test))
  g.flags.lastResources = 1
  exercise(g.play(test))
  assert.equal(g.runner.deck[0], resource)
  g.flags.lastStolenPoints = 2
  g.corp.credits = 4
  const grip = g.runner.hand.length
  exercise(g.play(add(g, 'punitive_counterstrike')))
  assert.equal(g.runner.hand.length, grip - 2)
})

test('Power Shutdown lets the Runner choose a program or hardware within the milled cost', () => {
  const g = fixture()
  const killer = install(g, 'mimic')
  const decoder = install(g, 'gordian_blade')
  const op = add(g, 'power_shutdown')
  assert.ok(!g.canPlay(op))
  g.flags.lastRuns = 1
  const n = g.corp.deck.length
  exercise(g.play(op), d => pick(d, '3', decoder))
  assert.equal(g.corp.deck.length, n - 3)
  assert.equal(killer.zone, 'discard')
  assert.equal(decoder.zone, 'installed')
})

test('Sundew grants credits on the first click spent and refunds a same-action run on its server', () => {
  const corp = decks['starter-corp']
  const g = new Match('sundew', { ...corp, cards: { ...corp.cards, sundew: 1 } }, decks['starter-runner'])
  const s = live(g, 'sundew')
  g.active = 'runner'
  g.runner.clicks = 3
  const credits = g.corp.credits
  g.changeClicks('runner', -1)
  assert.equal(g.corp.credits, credits)
  g.spendClicks('runner', 1, [])
  g.spendClicks('runner', 1, [])
  assert.equal(g.corp.credits, credits + 2)
  g.flags['spent:' + s.uid] = 1
  run(g).server = s.server!
  exercise(g.emit('runStart'))
  exercise(g.emit('runStart'))
  assert.equal(g.corp.credits, credits)
})

test('Runner turn start offers City Surveillance payment, while Rex pays out on the third Corp turn', () => {
  const g = fixture()
  const campaign = live(g, 'rex_campaign')
  live(g, 'city_surveillance')
  g.active = 'runner'
  g.runner.credits = 0
  exercise(g.emit('turnStart'))
  assert.equal(g.runner.tags, 1)
  assert.equal(campaign.counters.power, 3)
  g.active = 'corp'
  const before = g.corp.credits
  for (let i = 0; i < 3; i++) exercise(g.emit('turnStart'))
  assert.equal(campaign.zone, 'discard')
  assert.equal(g.corp.credits, before + 5)
})

test('Subliminal Messaging refunds one click for the first copy and returns only after no runs', () => {
  const g = fixture()
  const a = add(g, 'subliminal_messaging')
  const b = add(g, 'subliminal_messaging')
  g.corp.clicks = 0
  exercise(g.play(a))
  exercise(g.play(b))
  assert.equal(g.corp.clicks, 1)
  g.flags.lastRuns = 1
  exercise(g.emit('turnStart'))
  assert.equal(a.zone, 'discard')
  g.flags.lastRuns = 0
  exercise(g.emit('turnStart'), d => pick(d, 'Yes'))
  assert.equal(a.zone, 'hand')
  assert.equal(b.zone, 'hand')
})

test('Mills trades a location for bad publicity, which Witness Tampering can reduce by choice', () => {
  const g = fixture()
  g.corp.badPub = 2
  const mills = live(g, 'elizabeth_mills')
  const location = install(g, 'wyldside')
  const safe = install(g, 'daily_casts')
  g.corp.clicks = 3
  use(g, mills, d => pick(d, location))
  assert.equal(location.zone, 'discard')
  assert.equal(safe.zone, 'installed')
  assert.equal(g.corp.badPub, 2)
  exercise(g.play(add(g, 'witness_tampering')), d => pick(d, '1'))
  assert.equal(g.corp.badPub, 1)
})

test('Gift reveals up to five cards, and Invasion of Privacy only trashes within its margin', () => {
  const g = fixture()
  const gear = add(g, 'mimic')
  const first = add(g, 'sure_gamble')
  const second = add(g, 'daily_casts')
  g.corp.clicks = 3
  exercise(g.play(add(g, 'celebrity_gift')), d => pick(d, ...g.corp.hand))
  assert.equal(g.corp.credits, 12)
  exercise(g.play(add(g, 'invasion_of_privacy')), d => pick(d, gear, first, second))
  assert.equal(gear.zone, 'hand')
  assert.equal(first.zone, 'discard')
  assert.equal(second.zone, 'discard')
})

test('Reclamation Order only recovers copies of one card, and Isabel returns an installed card', () => {
  const g = fixture()
  const a = add(g, 'ice_wall', 'discard')
  const b = add(g, 'ice_wall', 'discard')
  const other = add(g, 'hedge_fund', 'discard')
  g.corp.clicks = 3
  exercise(g.play(add(g, 'reclamation_order')), d => pick(d, a, b, other, a.card.title))
  assert.equal(a.zone, 'hand')
  assert.equal(b.zone, 'hand')
  assert.equal(other.zone, 'discard')
  const isabel = live(g, 'isabel_mcguire')
  exercise(g.install(a, 'hq'))
  use(g, isabel, d => pick(d, a))
  assert.equal(a.zone, 'hand')
})

test('Interns installs from Archives even when broke, followed by a blue clearance and HQ shuffle', () => {
  const g = fixture()
  g.corp.clicks = 3
  g.corp.credits = 0
  const refinery = add(g, 'grndl_refinery', 'discard')
  exercise(g.play(add(g, 'interns')), d => pick(d, refinery, 'New remote'))
  assert.equal(refinery.zone, 'installed')
  exercise(g.rez(refinery, Infinity))
  refinery.counters.advancement = 2
  use(g, refinery)
  assert.equal(g.corp.credits, 8)
  const before = g.corp.hand.length
  exercise(g.play(add(g, 'blue_level_clearance')))
  assert.equal(g.corp.hand.length, before + 2)
  g.corp.clicks = 2
  exercise(g.play(add(g, 'corporate_shuffle')))
  assert.equal(g.corp.hand.length, 5)
})

test('The Corp can prevent Hostile Takeover publicity and play a double from R&D on the same turn', () => {
  const g = fixture()
  const hostile = agenda(g, 'hostile_takeover')
  live(g, 'broadcast_square')
  const diagnostics = add(g, 'accelerated_diagnostics')
  const ice = install(g, 'ice_wall', 'hq')
  start(g)
  step(g, 'score', hostile)
  const choose = (key: string) => {
    const v = g.project(g.project('corp').decision)
    const option = v.actions.find(o => o.card === key || o.label.startsWith(key))
    assert.ok(option, key + ' / ' + v.actions.map(o => o.label).join(', '))
    g.apply(v.side, option.key)
  }
  choose('0')
  choose('0')
  assert.equal(g.corp.badPub, 0)
  const shipment = add(g, 'shipment_from_sansan', 'deck')
  const clicks = g.corp.clicks
  step(g, 'play', diagnostics)
  choose(shipment.uid)
  choose('2')
  if (!ice.counters.advancement) choose(ice.uid)
  assert.equal(ice.counters.advancement, 2)
  assert.equal(g.corp.clicks, clicks - 1)
})

test('NRDB 1124 · Sakai can add the replacement to a breach or leave the new install untouched', () => {
  for (const include of [false, true]) {
    const g = fixture()
    const sakai = install(g, 'toshiyuki_sakai', 'new')
    const target = add(g, 'hostile_takeover')
    const site = sakai.server!
    run(g).server = site
    exercise(g.breach(site), d => d.side === 'corp' ? pick(d, target) : pick(d, include ? 'Yes' : 'No', /Steal/))
    assert.equal(sakai.zone, 'hand')
    assert.equal(target.zone, include ? 'scored' : 'installed')
  }
})

test('Cyberdex Trial purges installed viruses while Sweeps Week pays for the current grip size', () => {
  const g = fixture(), imp = add(g, 'imp')
  exercise(g.install(imp))
  exercise(g.play(add(g, 'cyberdex_trial')))
  assert.equal(imp.counters.virus || 0, 0)
  const sweeps = add(g, 'sweeps_week')
  add(g, 'sure_gamble')
  const gain = g.runner.hand.length - sweeps.card.cost!
  const before = g.corp.credits
  exercise(g.play(sweeps))
  assert.equal(g.corp.credits, before + gain)
})
