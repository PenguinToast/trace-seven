import test from 'node:test'
import assert from 'node:assert/strict'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { add, exercise, fixture, install, live, pass, pick, scored } from '../rulings/corpRulingsHelpers.ts'

test('Crisium permits Neural EMP but only a failed run permits Successful Demonstration', () => {
  for (const failure of [false, true]) {
    const list = { ...decks['starter-corp'], cards: { hedge_fund: 30, successful_demonstration: 1 } }
    const g = new Match('neutral', list, decks['starter-runner'])
    live(g, 'crisium_grid', 'archives')
    g.active = 'runner'
    exercise(g.makeRun('archives'), pass)
    if (failure) {
      live(g, 'ice_wall', 'hq')
      exercise(g.makeRun('hq'), pass)
    }
    g.active = 'corp'
    exercise(g.beginTurn('corp', g.corp), pass)
    const demo = add(g, 'successful_demonstration')
    const before = g.corp.credits
    exercise(g.play(demo))
    assert.equal(g.corp.credits, failure ? before + 7 - demo.card.cost! : before)
    assert.equal(demo.zone, failure ? 'discard' : 'hand')
    const grip = g.runner.hand.length
    exercise(g.play(add(g, 'neural_emp')))
    assert.equal(g.runner.hand.length, grip - 1)
  }
})

test('Tying the trace on either Hellion Test or Invasion of Privacy incurs bad publicity without harming Runner cards', () => {
  for (const id of ['hellion_alpha_test', 'hellion_beta_test', 'invasion_of_privacy']) {
    const g = fixture()
    const res = install(g, 'kati_jones')
    const event = add(g, 'sure_gamble')
    g.flags.lastResources = g.flags.lastAccessTrash = 1
    g.corp.clicks = 3
    const op = add(g, id)
    exercise(g.play(op), d => d.side === 'runner' ? 2 : 0)
    assert.equal(res.zone, 'installed', id)
    assert.equal(event.zone, 'hand', id)
    assert.equal(g.corp.badPub, 1, id)
    assert.equal(g.runner.credits, 3, id)
  }
})

const history = {
  lastSuccess: ['sea_source', 'power_grid_overload', 'cerebral_cast', 'economic_warfare',
    'standard_procedure', 'public_trail', 'scapenet', 'focus_group', 'complete_image', 'measured_response'],
  lastSteal: ['midseason_replacements', 'hunter_seeker', 'game_over', 'distributed_tracing'],
  lastAccess: ['trojan_horse', 'under_the_bus'],
  lastTrash: ['riot_suppression', 'hangeki', 'threat_assessment', 'wake_up_call'],
  lastAccessTrash: ['hellion_beta_test'],
  lastResources: ['hellion_alpha_test'],
}

for (const [flag, names] of Object.entries(history)) test('A run alone is insufficient for operations requiring ' + flag, () => {
  for (const id of names) {
    const g = fixture()
    g.corp.credits = 20
    g.corp.clicks = 3
    const res = install(g, 'kati_jones')
    install(g, 'akamatsu_mem_chip')
    install(g, 'cleaver')
    install(g, 'ice_wall', 'rd')
    g.runner.points = 4
    g.flags.lastRuns = 1
    const op = add(g, id)
    exercise(g.play(op), pass)
    assert.equal(op.zone, 'hand', id)
    assert.equal(g.corp.credits, 20, id)
    g.flags[flag] = 1
    exercise(g.play(op), d => pick(d, res))
    assert.notEqual(op.zone, 'hand', id)
  }
})

test('Terminal reprisals allow a theft or a trash, but a successful run without either is insufficient', () => {
  for (const id of ['oppo_research', 'active_policing', 'bring_them_home']) {
    for (const flag of ['lastSteal', 'lastTrash']) {
      const g = fixture()
      g.corp.clicks = 3
      g.corp.credits = 20
      g.flags.lastSuccess = 1
      const op = add(g, id)
      exercise(g.play(op))
      assert.equal(g.corp.clicks, 3)
      assert.equal(op.zone, 'hand')
      g.flags[flag] = 1
      exercise(g.play(op), pass)
      assert.equal(g.corp.clicks, 0)
      assert.equal(op.zone, 'discard')
    }
  }
})

test('An agenda to forfeit is required even if a card effect supplies the play action', () => {
  for (const id of ['24_7_news_cycle', 'success', 'sacrifice']) {
    const g = fixture()
    g.corp.clicks = 3
    g.corp.badPub = 1
    const target = install(g, 'ice_wall', 'rd')
    const op = add(g, id)
    exercise(g.play(op))
    assert.equal(op.zone, 'hand')
    const agenda = scored(g, 'hostile_takeover')
    exercise(g.play(op), d => pick(d, agenda, target))
    assert.equal(op.zone, 'discard')
    assert.ok(!g.corp.scored.includes(agenda))
    if (id === 'sacrifice') assert.equal(g.corp.badPub, 0)
    if (id === 'success') assert.equal(target.counters.advancement, 2)
  }
})

test('Operations needing a specific zone or eligible host cannot be played without one', () => {
  for (const id of ['mutate', 'transparency_initiative', 'hasty_relocation', 'voter_intimidation']) {
    const g = fixture()
    g.corp.credits = 20
    const t = install(g, 'ice_wall', 'rd')
    if (id === 'hasty_relocation') for (const p of [...g.corp.deck]) g.move(p, 'discard')
    const op = add(g, id)
    assert.ok(!g.canPlay(op), id)
    exercise(g.play(op))
    assert.equal(op.zone, 'hand', id)
    assert.equal(g.corp.credits, 20, id)
    if (id === 'mutate') exercise(g.rez(t, Infinity))
    if (id === 'transparency_initiative') install(g, 'hostile_takeover', 'new')
    if (id === 'hasty_relocation') for (let i = 0; i < 4; i++) add(g, 'ice_wall', 'deck')
    if (id === 'voter_intimidation') g.addToScore(add(g, 'hostile_takeover'), 'runner')
    exercise(g.play(op))
    assert.notEqual(op.zone, 'hand', id)
  }
})

test('Hard-Hitting News requires a run, whereas Shipment from Tennin only cares about success', () => {
  const g = fixture()
  g.corp.credits = 20
  const wall = install(g, 'ice_wall', 'rd')
  const news = add(g, 'hard_hitting_news')
  const shipment = add(g, 'shipment_from_tennin')
  exercise(g.play(news))
  exercise(g.play(shipment))
  assert.equal(news.zone, 'hand')
  assert.equal(shipment.zone, 'hand')
  g.turn = 2
  g.flags.lastRuns = g.flags.lastSuccess = 1
  exercise(g.play(shipment))
  assert.equal(shipment.zone, 'hand')
  g.flags.lastSuccess = 0
  exercise(g.play(shipment), d => pick(d, wall))
  exercise(g.play(news))
  assert.equal(wall.counters.advancement, 2)
  assert.equal(g.runner.tags, 4)
  assert.equal(g.corp.clicks, 0)
})

test('Financial Collapse and Observe and Destroy meet at the six-credit cutoff and the latter spends a removable tag', () => {
  const g = fixture()
  const t = install(g, 'kati_jones')
  const collapse = add(g, 'financial_collapse')
  const destroy = add(g, 'observe_and_destroy')
  g.corp.credits = 20
  g.runner.credits = 5
  exercise(g.play(destroy))
  exercise(g.play(collapse))
  assert.equal(destroy.zone, 'hand')
  assert.equal(collapse.zone, 'hand')
  g.runner.credits = 6
  g.runner.tags = 1
  exercise(g.play(destroy))
  assert.equal(destroy.zone, 'hand')
  exercise(g.play(collapse), pass)
  assert.equal(g.runner.credits, 4)
  exercise(g.play(destroy), d => pick(d, t))
  assert.equal(t.zone, 'discard')
  assert.equal(g.runner.tags, 0)
})
