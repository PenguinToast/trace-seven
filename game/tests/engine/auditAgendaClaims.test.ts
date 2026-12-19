import test from 'node:test'
import assert from 'node:assert/strict'
import { add, agenda, board, exercise, install, live, pass, pick, scored, use, yes } from '../rulings/legacyBoardHelpers.ts'
import { basics, cardAbilities } from '../../engine/actions.ts'

test('The Corp can click a stolen 15 Minutes to return it to R&D', () => {
  const g = board(), p = add(g, '15_minutes', 'deck')
  exercise(g.makeRun('rd'), pass)
  g.active = 'corp'
  const option = cardAbilities(g, 'corp', { phase: 'action' }).find(o => o.card === p.uid)
  assert.ok(option?.exec)
  exercise(option.exec())
  g.check()
  assert.equal(g.runner.points, 0)
  assert.ok(g.corp.deck.includes(p))
  assert.equal(g.corp.clicks, 3)
})

// CR 1.13.13, 3.2.3 and 4.5.4. See the Uprising ruling on Megaprix Qualifier.
test('Turntable preserves hosted counters but their extra point is active only in the Corp score area', () => {
  for (const id of ['project_beale', 'domestic_sleepers', 'market_research', 'megaprix_qualifier']) {
    const g = board()
    const swap = install(g, 'turntable')
    if (id === 'megaprix_qualifier') scored(g, id)
    g.check()
    const before = g.corp.points
    const p = agenda(g, id)
    p.counters.advancement += 2
    g.runner.tags = 1
    exercise(g.score(p))
    if (id === 'domestic_sleepers') use(g, p)
    g.check()
    assert.equal(p.counters.agenda, 1)
    const bonus = before + p.card.points! + 1
    assert.equal(g.corp.points, bonus)
    const taken = add(g, 'hostile_takeover', 'deck')
    exercise(g.makeRun('rd'), d => d.focus === swap ? pick(d, p) : pass(d))
    assert.ok(g.corp.scored.includes(taken))
    assert.ok(g.runner.scored.includes(p))
    assert.equal(p.counters.agenda, 1)
    assert.equal(g.runner.points, p.card.points)
    assert.equal(g.project('runner').runner.scored[0].scoreEffect, false)
    exercise(g.play(add(g, 'exchange_of_information')), d => pick(d, taken, p))
    g.check()
    assert.ok(g.corp.scored.includes(p))
    assert.equal(g.corp.points, bonus)
  }
})

test('Upgrading an old match menu preserves the bonus on an already exchanged Beale', () => {
  const g = board(), p = add(g, 'project_beale')
  Object.assign(g, { cardPoolVersion: 4 })
  g.addToScore(p, 'runner')
  p.counters.agenda = 1
  g.upgradeMenu('beale', 1)
  g.check()
  assert.equal(g.runner.points, 3)
  assert.equal(g.project('runner').runner.scored[0].scoreEffect, true)
})

test('Each stolen agenda pays its own theft bonus independently of the score text', () => {
  for (const id of ['clone_retirement', 'vulcan_coverup', 'hyperloop_extension']) {
    const g = board(), p = add(g, id, 'deck')
    exercise(g.makeRun('rd'), pass)
    assert.ok(g.runner.scored.includes(p))
    assert.equal(g.corp.badPub, id === 'hyperloop_extension' ? 0 : 1)
    assert.equal(g.corp.credits, id === 'hyperloop_extension' ? 33 : 30)
    assert.equal(g.winner, undefined)
  }
})

test('Unaffordable steal costs prevent a theft without collecting any partial payments', () => {
  for (const id of ['degree_mill', 'ikawah_project', 'obokata_protocol']) {
    const g = board(), p = add(g, id, 'deck')
    const card = install(g, 'corroder')
    for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
    if (id === 'obokata_protocol') live(g, 'ben_musashi', 'rd')
    g.runner.clicks = 0
    exercise(g.makeRun('rd'), d => {
      assert.ok(!d.options.some(o => o.access === 'steal'), id)
      return pass(d)
    })
    assert.equal(g.runner.hand.length, 5)
    assert.equal(card.zone, 'installed')
    assert.equal(g.runner.credits, 30)
    assert.equal(p.zone, 'deck')
  }
})

test('Bacterial Programming on score can keep, trash and reorder within the top seven', () => {
  const g = board(), p = agenda(g, 'bacterial_programming')
  const deck = [...g.corp.deck]
  exercise(g.score(p), d => {
    if (d.options[0]?.deckPosition) return d.options.length === 5 ? 4 : 0
    const select = d.prompt?.includes('Add to HQ') ? deck[4] : d.prompt?.includes('Trash') ? deck[2] : undefined
    return select ? pick(d, select, 'Done') : pick(d, 'Yes', deck[6])
  })
  assert.ok(g.corp.hand.includes(deck[4]))
  assert.ok(g.corp.discard.includes(deck[2]))
  assert.equal(g.corp.deck[0], deck[6])
  assert.deepEqual(g.corp.deck.slice(5), deck.slice(7))
})

test('Playing a run event consumes Better Citizen Program even if an icebreaker is installed afterwards', () => {
  const g = board()
  const p = scored(g, 'better_citizen_program')
  exercise(g.play(add(g, 'the_makers_eye')), d => d.focus === p ? yes(d) : pass(d))
  assert.equal(g.runner.tags, 1)
  install(g, 'corroder')
  assert.equal(g.runner.tags, 1)
})

test('Broad Daylight spends a click and a counter for two damage only once per turn', () => {
  const g = board(), p = agenda(g, 'broad_daylight')
  add(g, 'diesel')
  add(g, 'sure_gamble')
  g.corp.badPub = 1
  exercise(g.score(p), yes)
  assert.equal(p.counters.agenda, 2)
  use(g, p)
  assert.equal(g.corp.clicks, 3)
  assert.equal(g.runner.hand.length, 0)
  assert.equal(p.counters.agenda, 1)
  assert.ok(!cardAbilities(g, 'corp', { phase: 'action' }).some(o => o.card === p.uid))
})

test('Meteor Mining offers damage instead of income only at two or more tags', () => {
  for (const tags of [1, 2]) {
    const g = board()
    for (let i = 0; i < 7; ++i) add(g, 'diesel')
    g.runner.tags = tags
    exercise(g.score(agenda(g, 'meteor_mining')), d => pick(d, /meat damage/, /Gain/))
    assert.equal(g.corp.credits, tags === 1 ? 37 : 30)
    assert.equal(g.runner.hand.length, tags === 1 ? 7 : 0)
  }
})

test('Project Kusanagi receives one agenda counter for each advancement beyond two', () => {
  const g = board(), p = agenda(g, 'project_kusanagi')
  p.counters.advancement = 5
  exercise(g.score(p))
  assert.equal(p.counters.agenda, 3)
})

test('Rebranding Team turns even an ordinary executive into an advertisement', () => {
  const g = board(), asset = live(g, 'jackson_howard')
  assert.ok(!g.subtype(asset, 'advertisement'))
  exercise(g.score(agenda(g, 'rebranding_team')))
  assert.ok(g.subtype(asset, 'advertisement'))
  assert.ok(!g.subtype(add(g, 'crisium_grid'), 'advertisement'))
})

test('Scoring SSL Endorsement gives three optional installments, only at Corp turn start', () => {
  const g = board(), p = agenda(g, 'ssl_endorsement')
  exercise(g.score(p))
  exercise(g.emit('turnStart'), yes)
  assert.equal(p.counters.credit, 9)
  g.active = 'corp'
  const before = g.corp.credits
  exercise(g.emit('turnStart'), pass)
  assert.equal(p.counters.credit, 9)
  for (let i = 0; i < 4; i++) {
    g.serial++
    exercise(g.emit('turnStart'), yes)
  }
  assert.equal(g.corp.credits, before + 9)
  assert.equal(p.counters.credit || 0, 0)
})

test('Timely Public Release installs from Archives without paying the ice surcharge', () => {
  const g = board(), p = agenda(g, 'timely_public_release')
  exercise(g.score(p))
  const existing = live(g, 'ice_wall', 'hq')
  const target = add(g, 'palisade', 'discard')
  g.corp.credits = 0
  use(g, p, d => pick(d, target, /HQ.*position 1/, /Decline/))
  assert.equal(p.counters.agenda || 0, 0)
  assert.equal(target.server, 'hq')
  assert.deepEqual(g.servers.find(s => s.id === 'hq')!.ice, [target, existing])
})

test('Slash and Burn advances Vanity Project from three to five, one short of scoring four points', () => {
  const g = board()
  g.active = 'corp'
  const target = install(g, 'vanity_project', 'new')
  const upgrade = install(g, 'crisium_grid', target.server)
  const cost = add(g, 'slash_and_burn_agriculture')
  target.counters.advancement = 3
  const option = basics(g, 'corp', []).find(o => o.kind === 'expend' && o.card === cost.uid)
  assert.ok(option?.exec)
  exercise(option.exec(), d => {
    assert.ok(!d.options.some(o => o.card === upgrade.uid))
    return pick(d, target)
  })
  assert.equal(cost.zone, 'discard')
  assert.ok(cost.faceup)
  assert.equal(g.corp.clicks, 3)
  assert.equal(g.corp.credits, 29)
  assert.equal(target.counters.advancement, 5)
  assert.ok(!g.canScore(target))
  const last = basics(g, 'corp', []).find(o => o.kind === 'advance' && o.card === target.uid)
  assert.ok(last?.exec)
  exercise(last.exec())
  exercise(g.score(target))
  assert.equal(g.corp.points, 4)
})

test('Atlas and Graft complete the shuffle before publicly revealing the cards found in R&D', () => {
  for (const id of ['project_atlas', 'graft']) {
    const g = board(), p = agenda(g, id)
    p.counters.advancement++
    const t = add(g, 'hostile_takeover', 'deck')
    const choose = (d: Parameters<typeof pass>[0]) => pick(d, t, 'Done')
    exercise(g.score(p), choose)
    if (id === 'project_atlas') use(g, p, choose)
    assert.ok(g.corp.hand.includes(t))
    const v = g.project('runner')
    const reveal = v.log.findIndex(line => line.includes('reveals Hostile Takeover'))
    const shuffle = v.events?.find(e => e.kind === 'shuffle')
    assert.ok(shuffle)
    assert.ok(reveal >= 0 && reveal + 1 > shuffle.at, JSON.stringify({ reveal, shuffle, log: v.log }))
  }
})

test('Holding priority lets the Corp spend a hosted agenda counter for Mark Yale without a target', () => {
  for (const id of ['project_vitruvius', 'project_atlas', 'astroscript_pilot_program',
    'sensor_net_activation', 'timely_public_release', 'lotus_haze', 'remastered_edition']) {
    const g = board(), p = scored(g, id, 1)
    // Remastered Edition can target Yale himself, so exercise it on an empty board.
    if (id !== 'remastered_edition') live(g, 'mark_yale')
    if (id === 'project_atlas') g.corp.deck = []
    const offer = () => cardAbilities(g, 'corp', { phase: 'action' }).find(o => o.card === p.uid)
    assert.ok(!offer(), id)
    g.manualWindows.corp = true
    const option = offer()
    assert.ok(option?.exec, id)
    exercise(option.exec(), () => assert.fail('No target should be requested'))
    assert.equal(p.counters.agenda, 0)
    assert.equal(g.corp.credits, id === 'remastered_edition' ? 30 : 31)
    assert.ok(!offer(), id)
  }
})
