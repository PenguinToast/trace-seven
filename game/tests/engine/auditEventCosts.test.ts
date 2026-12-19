import test from 'node:test'
import assert from 'node:assert/strict'
import { playActionReason } from '../../engine/playPlan.ts'
import { add, exercise, install, live, pass, pick, identity } from '../rulings/corpRulingsHelpers.ts'
import { runner } from './auditEventFixture.ts'

for (const id of [
  'in_the_groove',
  'by_any_means',
  'careful_planning',
  'cyber_threat',
  'early_bird',
  'fisk_investment_seminar',
  'making_an_entrance',
  'mars_for_martians',
  'paper_tripping',
  'peace_in_our_time',
  'power_to_the_people',
  'social_engineering',
  'three_steps_ahead',
])
  test(id + ' allows a lost click but forbids an earlier action or pre-action click payment', () => {
    const g = runner()
    const p = add(g, id)
    g.flags.actionPhase = 0
    g.changeClicks('runner', -1)
    assert.equal(playActionReason(g, p), undefined)
    g.flags.acted = 1
    assert.ok(playActionReason(g, p))
    delete g.flags.acted
    g.spendClicks('runner', 1, install(g, 'eli_1_0', 'hq'))
    assert.ok(playActionReason(g, p))
    exercise(g.play(p), pass)
    assert.equal(p.zone, 'hand')
    assert.equal(g.runner.credits, 30)
  })

test('Comet and Planned Assault cannot play a priority run, even before an action finishes', () => {
  for (const comet of [false, true]) {
    const g = runner()
    g.runner.deck = []
    if (comet) install(g, 'comet')
    const bird = add(g, 'early_bird', comet ? 'hand' : 'deck')
    const legal = add(g, 'legwork', comet ? 'hand' : 'deck')
    exercise(g.play(add(g, comet ? 'sure_gamble' : 'planned_assault')), d => {
      assert.ok(!d.options.some(o => o.card === bird.uid))
      return d.options.some(o => o.card === legal.uid) ? pick(d, legal) : pass(d)
    })
    assert.equal(legal.zone, 'discard')
    assert.equal(bird.zone, comet ? 'hand' : 'deck')
  }
})

for (const id of ['chain_reaction', 'deep_dive', 'apocalypse', 'encore', 'exploit', 'notoriety', 'quest_completed'])
  test(id + ' needs three different successful central runs', () => {
    const g = runner(),
      p = add(g, id)
    for (const server of ['rd', 'hq', 'rd']) exercise(g.makeRun(server), pass)
    assert.equal(g.flags.success, 3)
    assert.ok(playActionReason(g, p))
    exercise(g.makeRun('archives'), pass)
    assert.equal(playActionReason(g, p), undefined)
  })

for (const id of ['mining_accident', 'white_hat', 'credit_kiting', 'leverage', 'emergency_shutdown', 'en_passant'])
  test(id + ' checks which server the Runner reached', () => {
    const g = runner(),
      p = add(g, id),
      asset = live(g, 'pad_campaign')
    assert.ok(playActionReason(g, p))
    exercise(g.makeRun(asset.server!), pass)
    assert.equal(g.canPlay(p), id === 'en_passant')
    exercise(g.makeRun('rd'), pass)
    assert.equal(g.canPlay(p), !['leverage', 'emergency_shutdown'].includes(id))
    exercise(g.makeRun('hq'), pass)
    assert.ok(g.canPlay(p))
  })

for (const id of ['kraken', 'reprise'])
  test(id + ' requires an actual agenda steal', () => {
    const g = runner(),
      p = add(g, id)
    exercise(g.makeRun('rd'), pass)
    assert.ok(playActionReason(g, p))
    const agenda = add(g, 'project_atlas', 'deck')
    exercise(g.makeRun('rd'), pass)
    assert.equal(agenda.zone, 'scored')
    assert.equal(playActionReason(g, p), undefined)
  })

for (const id of [
  'lie_low',
  'maintenance_access',
  'scrounge',
  'brute_force_hack',
  'diversion_of_funds',
  'drive_by',
  'emergent_creativity',
  'eureka',
  'executive_wiretaps',
  'frame_job',
  'game_day',
  'hostage',
  'insight',
  'lawyer_up',
  'lucky_find',
  'planned_assault',
  'power_nap',
  'queens_gambit',
  'running_interference',
  'singularity',
  'syn_attack',
  'day_job',
])
  test(id + ' charges its additional clicks on a granted play too', () => {
    const g = runner(),
      p = add(g, id),
      extra = id === 'day_job' ? 3 : 1
    g.runner.clicks = extra - 1
    exercise(g.play(p), pass)
    assert.equal(p.zone, 'hand')
    assert.equal(g.runner.credits, 30)
    g.runner.clicks = extra
    assert.ok(playActionReason(g, p))
    exercise(g.play(p), pass)
    assert.notEqual(p.zone, 'hand')
    assert.equal(g.runner.clicks, 0)
  })

for (const [id, wrong, cost] of [
  ['isolation', 'corroder', 'daily_casts'],
  ['sell_out', 'corroder', 'daily_casts'],
  ['spec_work', 'daily_casts', 'corroder'],
  ['scavenge', 'daily_casts', 'corroder'],
  ['the_price_of_freedom', 'daily_casts', 'kati_jones'],
  ['trade_in', 'corroder', 'akamatsu_mem_chip'],
  ['rejig', 'daily_casts', 'corroder'],
])
  test(id + ' requires a matching installed card for its additional cost', () => {
    const g = runner()
    const p = add(g, id),
      decoy = install(g, wrong)
    assert.ok(playActionReason(g, p))
    exercise(g.play(p), pass)
    assert.equal(p.zone, 'hand')
    const target = install(g, cost)
    const replacement = add(g, 'yog_0')
    assert.equal(playActionReason(g, p), undefined)
    exercise(g.play(p), d => pick(d, replacement, target))
    assert.equal(target.zone, id === 'rejig' ? 'hand' : 'discard')
    assert.equal(decoy.zone, 'installed')
    if (id === 'rejig' || id === 'scavenge') {
      assert.equal(replacement.zone, 'installed')
      assert.equal(g.runner.credits, 30 - p.card.cost! - (replacement.card.cost! - target.card.cost!))
    }
  })

for (const [id, from, to] of [
  ['watch_the_world_burn', 'new', 'rd'],
  ['because_i_can', 'new', 'rd'],
  ['hot_pursuit', 'hq', 'rd'],
  ['data_breach', 'rd', 'hq'],
  ['mobius', 'rd', 'hq'],
])
  test(id + ' loses its successful-run effect if AgInfusion redirects to an ineligible server', () => {
    const g = runner(),
      p = add(g, id)
    const corp = identity(g, 'aginfusion_new_miracles_for_a_new_world')
    const wall = install(g, 'ice_wall', from)
    const card = add(g, 'global_food_initiative', to === 'rd' ? 'deck' : 'hand')
    const target = id === 'watch_the_world_burn' ? add(g, 'hedge_fund', 'deck') : card
    exercise(g.play(p), d => {
      if (d.side === 'corp' && d.options.some(o => o.id === corp.id)) return pick(d, corp)
      if (d.focus === corp) return pick(d, to === 'rd' ? 'R&D' : 'HQ')
      if (d.focus === p && d.options.some(o => o.answer)) return pick(d, 'Yes')
      return pass(d)
    })
    assert.equal(wall.zone, 'discard')
    assert.equal(g.flags['success:' + to], 1)
    assert.equal(g.flags.runs, 1)
    assert.equal(g.runner.tags, 0)
    assert.equal(g.runner.credits, 30 - p.card.cost!)
    assert.equal(target.zone, id === 'watch_the_world_burn' ? 'deck' : 'scored')
  })

test('Watch the World Burn still removes copies after the Runner plays Rebirth', () => {
  const g = runner(),
    q = live(g, 'pad_campaign')
  g.flags.actionPhase = 1
  exercise(g.play(add(g, 'watch_the_world_burn')), d => {
    const i = d.options.findIndex(o => o.server === q.server)
    return i >= 0 ? i : pass(d)
  })
  assert.ok(q.marks.removed)
  assert.equal(g.runner.clicks, 0)
  assert.equal(g.flags.terminal, 1)
  delete g.flags.terminal
  g.serial += 2
  g.runner.clicks = 4
  exercise(g.play(add(g, 'rebirth')), d => pick(d, /Gabriel/))
  assert.equal(g.runner.identity.id, 'gabriel_santiago_consummate_professional')
  const t = add(g, 'pad_campaign', 'deck')
  exercise(g.makeRun('rd'), pass)
  assert.ok(t.marks.removed)
})

test('The Price of Freedom chooses the connection as a cost before the event is played', () => {
  const g = runner(),
    a = install(g, 'kati_jones')
  install(g, 'aesops_pawnshop')
  const p = add(g, 'the_price_of_freedom')
  exercise(g.play(p), d => {
    if (d.options.some(o => o.card === a.uid)) {
      assert.ok(!g.flags['played:event'])
      assert.ok(!g.flags.cannotAdvanceNext)
      return pick(d, a)
    }
    return pass(d)
  })
  assert.equal(a.zone, 'discard')
  assert.ok(p.marks.removed)
  assert.ok(g.flags.cannotAdvanceNext)
})

for (const id of [
  'another_day_another_paycheck',
  'corporate_grant',
  'corporate_scandal',
  'employee_strike',
  'freedom_through_equality',
  'government_investigations',
  'hacktivist_meeting',
  'interdiction',
  'itinerant_protesters',
  'net_celebrity',
  'rumor_mill',
  'scrubbed',
  'system_outage',
  'system_seizure',
  'traffic_jam',
  'unscheduled_maintenance',
])
  test(id + ' persists until another current replaces it or the Corp scores', () => {
    const g = runner(),
      first = add(g, id),
      next = add(g, id)
    const a = install(g, 'project_atlas', 'new')
    exercise(g.play(first), pass)
    assert.ok(g.activeCards('runner').includes(first))
    exercise(g.play(next), pass)
    assert.equal(first.zone, 'discard')
    assert.ok(g.activeCards('runner').includes(next))
    a.counters.advancement = g.advancement(a)
    exercise(g.score(a), pass)
    assert.equal(g.corp.points, 2)
    assert.equal(next.zone, 'discard')
  })
