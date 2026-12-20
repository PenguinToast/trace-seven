import assert from 'node:assert/strict'
import test from 'node:test'
import { context } from '../../ai/context.ts'
import { rank } from '../../ai/policy.ts'
import { cardAbilities } from '../../engine/actions.ts'
import { add, fixture, play, put, rez, run } from '../rulings/rigCases.ts'
import { decisionView, hardPilot } from './pilot.ts'

function board() {
  const g = fixture('jinteki_replicating_perfection')
  g.active = 'corp'
  g.corp.clicks = 3
  g.corp.credits = 14
  g.runner.credits = 8
  rez(g, 'maskirovka', 'rd')
  rez(g, 'lotus_field', 'hq')
  add(g, 'nisei_mk_ii')
  function action() {
    const v = decisionView(g, { phase: 'action', side: 'corp', options: [...g['basics']('corp')] })
    return rank(context(v, 'hard', {}, { sure_gamble: 8 }))!.action
  }
  return { g, action }
}

test('Open the protected remote for Nisei, then take the larger score when it wins', () => {
  const { g, action } = board()
  const site = rez(g, 'lotus_field', 'new').server!
  rez(g, 'sundew', site)
  add(g, 'the_future_perfect')
  assert.equal(action().server, site)
  assert.equal(action().id, 'nisei_mk_ii')
  g.corp.extraPoints = g.goal - 3
  g.check()
  assert.equal(action().id, 'the_future_perfect')
})

test('Reserve enough clicks and credits to expose the agenda for just one turn', () => {
  const { g, action } = board()
  const site = rez(g, 'lotus_field', 'new').server!
  add(g, 'hedge_fund')
  g.corp.clicks = 1
  assert.notEqual(action().id, 'nisei_mk_ii')
  g.corp.clicks = 3
  g.corp.credits = 5
  assert.equal(action().id, 'hedge_fund')
  g.corp.clicks = 2
  g.corp.credits = 9
  assert.equal(action().server, site)
})

test('A funded Caprice protects the Eli route that the Runner can click through only once', () => {
  const { g, action } = board()
  const site = rez(g, 'eli_1_0', 'new').server!
  add(g, 'caprice_nisei')
  assert.equal(action().id, 'caprice_nisei')
  put(g, 'caprice_nisei', site)
  g.corp.clicks = 2
  assert.equal(action().id, 'nisei_mk_ii')
})

test('Ash needs enough money after advancing to beat the Runner’s link and bank', () => {
  const { g, action } = board()
  const site = rez(g, 'eli_1_0', 'new').server!
  put(g, 'ash_2x3zb9cy', site)
  g.runner.credits = 20
  assert.notEqual(action().id, 'nisei_mk_ii')
  g.runner.credits = 4
  assert.equal(action().id, 'nisei_mk_ii')
})

test('A Nisei counter forces another trip through Eli after the mandatory central run', () => {
  const { g, action } = board()
  const site = rez(g, 'eli_1_0', 'new').server!
  const scored = add(g, 'nisei_mk_ii')
  g.addToScore(scored, 'corp')
  scored.counters.agenda = 1
  assert.equal(action().server, site)
  scored.counters.agenda = 0
  assert.notEqual(action().id, 'nisei_mk_ii')
})

test('RP gives the first stop to a flooded HQ, including an open route through Sneakdoor', () => {
  const { g, action } = board()
  for (const f of g.installed('corp')) g.move(f, 'discard')
  add(g, 'the_future_perfect')
  add(g, 'quandary')
  g.corp.clicks = 1
  assert.equal(action().server, 'hq')
  rez(g, 'lotus_field', 'hq')
  put(g, 'sneakdoor_beta')
  assert.equal(action().server, 'archives')
  g.move(g.rig[0], 'discard')
  assert.equal(action().server, 'rd')
})

test('A full Celebrity Gift pays for a stronger first stop before an install thins HQ', () => {
  const { g, action } = board()
  for (const f of g.installed('corp')) g.move(f, 'discard')
  g.corp.credits = 5
  for (const id of ['celebrity_gift', 'sundew', 'sundew', 'dna_tracker', 'breached_dome']) add(g, id)
  assert.equal(action().id, 'celebrity_gift')
})

test('Use the spare click for a funded stop when the last HQ agenda can move behind it now', () => {
  const { g, action } = board()
  g.move(g.installed('corp').find(t => t.server === 'hq')!, 'discard')
  add(g, 'ice_wall')
  assert.equal(action().server, 'new')
  g.corp.clicks = 2
  assert.equal(action().server, 'hq')
  g.corp.clicks = 3
  add(g, 'the_future_perfect')
  assert.equal(action().server, 'hq')
})

test('Postpone Team Sponsorship while the first HQ wall still needs its rez money', () => {
  const { g } = board()
  g.move(g.installed('corp').find(t => t.server === 'hq')!, 'discard')
  put(g, 'lotus_field', 'hq')
  const team = put(g, 'team_sponsorship', 'new')
  function action() {
    const options = cardAbilities(g, 'corp', { phase: 'response', rez: true })
    const v = decisionView(g, { side: 'corp', phase: 'response', options })
    v.actions.push({ kind: 'continue', key: 'pass', label: 'Pass priority' })
    return rank(context(v, 'hard', {}, { sure_gamble: 8 }))!.action
  }
  g.corp.credits = 5
  assert.equal(action().key, 'pass')
  g.corp.credits++
  assert.equal(action().card, team.uid)
})

test('An affordable steal fee and a little damage do not protect NAPD against a rich Runner', () => {
  const { g, action } = board()
  for (const t of [...g.corp.hand]) g.move(t, 'discard')
  const site = rez(g, 'komainu', 'new').server!
  add(g, 'napd_contract')
  g.runner.credits = 17
  for (let i = 0; i < 5; i++) add(g, 'sure_gamble')
  put(g, 'mimic')
  assert.notEqual(action().id, 'napd_contract')
  rez(g, 'lotus_field', site)
  assert.equal(action().id, 'napd_contract')
})

test('Preserve the next score when the innermost ice can stop a basic run without Caprice', () => {
  const { g } = board()
  g.active = 'runner'
  const ice = put(g, 'lotus_field', 'new')
  const site = ice.server!
  put(g, 'caprice_nisei', site)
  put(g, 'the_future_perfect', site).counters.advancement = 2
  run(g, ice)
  function action(event?: string) {
    const options = cardAbilities(g, 'corp', { phase: 'approach-ice', rez: true })
    const v = decisionView(g, { side: 'corp', phase: 'approach-ice', options })
    v.window = 'approach-ice'
    if (event) v.runSource = { uid: 'event', id: event }
    v.actions.push({ kind: 'continue', key: 'pass', label: 'Leave unrezzed' })
    return rank(context(v, 'hard', {}, { sure_gamble: 8 }))!.action
  }
  g.corp.credits = 8
  assert.equal(action().card, ice.uid)
  assert.equal(action('inside_job').id, 'caprice_nisei')
})

test('An exhausted Runner and surplus rez money open a contested six-advance finish', () => {
  const g = fixture()
  g.active = 'corp'
  g.turn = 30
  g.corp.clicks = 1
  g.corp.credits = 29
  const site = put(g, 'wall_of_static', 'new').server!
  put(g, 'corroder')
  const target = add(g, 'mandatory_upgrades')
  for (let i = 0; i < 3; i++) add(g, 'punitive_counterstrike')
  g.corp.extraPoints = g.goal - 2
  g.check()
  function action() {
    const v = decisionView(g, { phase: 'action', side: 'corp', options: [...g['basics']('corp')] })
    return rank(context(v, 'hard', {}, { sure_gamble: 8 }))!.action
  }
  assert.notEqual(action().card, target.uid)
  g.runner.deck.length = 0
  g.corp.credits--
  assert.notEqual(action().card, target.uid)
  g.corp.credits++
  g.corp.extraPoints--
  g.check()
  assert.notEqual(action().card, target.uid)
  g.corp.extraPoints++
  g.check()
  function turn(clicks: number) {
    g.corp.clicks = clicks
    play(g['actionPhase']('corp', g.corp), hardPilot(g, 'corp', { sure_gamble: 8 }))
    g.turn++
  }
  turn(1)
  assert.equal(target.server, site)
  turn(3)
  assert.equal(target.counters.advancement, 3)
  assert.throws(() => turn(3), () => g.winner === 'corp' && g.corp.scored.includes(target))
})

test('Pay to remove an installed access restriction, then return for the agenda', () => {
  const g = fixture()
  const pilot = hardPilot(g, 'runner', { ash_2x3zb9cy: 1, project_atlas: 2 })
  const target = put(g, 'project_atlas', 'new')
  const shield = rez(g, 'ash_2x3zb9cy', target.server!)
  g.runner.credits = 3
  play(g.makeRun(target.server!), pilot)
  assert.equal(target.zone, 'installed')
  assert.equal(shield.zone, 'discard')
  play(g.makeRun(target.server!), pilot)
  assert.ok(g.runner.scored.includes(target))
})

test('Keep the reserve when accessing an uninstalled copy of the same defense in HQ', () => {
  const g = fixture()
  const guard = add(g, 'ash_2x3zb9cy')
  g.runner.credits = 3
  play(g.makeRun('hq'), hardPilot(g, 'runner', { ash_2x3zb9cy: 1, project_atlas: 2 }))
  assert.equal(guard.zone, 'hand')
  assert.equal(g.runner.credits, 3)
})
