import test from 'node:test'
import assert from 'node:assert/strict'
import { reopen } from './restore.ts'

import { fixture, install, add, exercise, live, pick, pass, step } from '../rulings/corpRulingsHelpers.ts'

test('Rex can remove bad publicity instead of collecting the campaign income', () => {
  const g = fixture(),
    p = live(g, 'rex_campaign'),
    before = g.corp.credits
  g.corp.badPub = 2
  for (let n = 0; n < 3; n++) exercise(g.emit('turnStart'), d => pick(d, /Remove 1/))
  assert.equal(g.corp.badPub, 1)
  assert.equal(g.corp.credits, before)
  assert.equal(p.zone, 'discard')
})

test('Clyde lets the Runner pay to save the top card of the stack or keep the credit and trash it', () => {
  const g = fixture(),
    top = g.runner.deck[0]
  live(g, 'clyde_van_rite')
  const before = g.runner.credits
  exercise(g.emit('turnStart'), d => pick(d, 'Yes'))
  assert.equal(g.runner.credits, before - 1)
  assert.equal(top.zone, 'deck')
  exercise(g.emit('turnStart'), d => pick(d, 'No'))
  assert.equal(g.runner.credits, before - 1)
  assert.equal(top.zone, 'discard')
})

test('With another rezzed asset Wall to Wall can advance ice, but cannot follow up by drawing', () => {
  const g = fixture(),
    ice = install(g, 'palisade', 'rd')
  live(g, 'wall_to_wall')
  live(g, 'cybernetics_court')
  const top = g.corp.deck[0],
    before = g.corp.credits
  exercise(g.emit('turnStart'), d => pick(d, /Place 1 advancement/, ice, /Draw/))
  assert.equal(ice.counters.advancement, 1)
  assert.equal(top.zone, 'deck')
  assert.equal(g.corp.credits, before)
})

test('An incorrect Balanced Coverage guess sees the card privately and does not earn credits', () => {
  const g = fixture(),
    top = g.corp.deck[0]
  live(g, 'balanced_coverage')
  const before = g.corp.credits
  exercise(g.emit('turnStart'), d => pick(d, 'resource'))
  assert.ok(g.project('corp').log.includes('Top card · ' + top.card.title))
  assert.ok(!g.project('runner').log.some(text => text.includes(top.card.title)))
  assert.equal(g.corp.credits, before)
})

test('Cohort can convert its own HQ discard into an advancement on a later turn', () => {
  const g = fixture(),
    card = add(g, 'hedge_fund'),
    top = g.corp.deck[0],
    p = live(g, 'cohort_guidance_program')
  const before = g.corp.credits
  exercise(g.emit('turnStart'), d => pick(d, card))
  assert.equal(card.zone, 'discard')
  assert.ok(!card.faceup)
  assert.equal(g.corp.credits, before + 2)
  assert.equal(top.zone, 'hand')
  exercise(g.emit('turnStart'), d => pick(d, card, p))
  assert.ok(card.faceup)
  assert.equal(p.counters.advancement, 1)
  assert.equal(g.corp.credits, before + 2)
})

test('Shi.Kyū can deal paid net damage when accessed from Archives instead of becoming an agenda', () => {
  const g = fixture(),
    trap = add(g, 'shi_kyu', 'discard')
  exercise(g.access(trap), d => pick(d, '3', /3 net damage/))
  assert.equal(g.corp.credits, 2)
  assert.equal(g.runner.hand.length, 2)
  assert.equal(g.runner.points, 0)
  assert.equal(trap.zone, 'discard')
})

test('News Team can give two tags and remain in R&D instead of entering the score area', () => {
  const g = fixture(),
    trap = add(g, 'news_team', 'deck')
  exercise(g.access(trap), d => pick(d, /2 tags/, 'Leave card'))
  assert.equal(g.runner.tags, 2)
  assert.equal(trap.zone, 'deck')
  assert.equal(g.runner.points, 0)
})

test('Zaibatsu Loyalty can trash itself to prevent an expose when the Corp has no credits', () => {
  const g = fixture(),
    p = live(g, 'zaibatsu_loyalty'),
    trap = install(g, 'project_junebug', 'new')
  g.corp.credits = 0
  exercise(g.emit('beforeExpose', trap), d => pick(d, /Trash/))
  assert.equal(p.zone, 'discard')
  assert.ok(trap.marks.preventExpose)
  assert.equal(g.corp.credits, 0)
})

test('Student Loans is payable in full even when play cost discounts exceed an event’s printed cost', () => {
  const g = fixture(),
    event = add(g, 'easy_mark')
  install(g, 'ghosttongue')
  install(g, 'patchwork')
  live(g, 'student_loans')
  live(g, 'student_loans')
  add(g, 'easy_mark', 'discard')
  g.runner.credits = 3
  assert.equal(g.playCost(event), 4)
  assert.ok(!g.canPlay(event))
  g.runner.credits = 4
  exercise(g.play(event), pass)
  assert.equal(event.zone, 'discard')
  assert.equal(g.runner.credits, 3)
})

test('Planned Assault ignores Student Loans, but still pays the adjusted cost of its run event', () => {
  const g = fixture(),
    plan = add(g, 'planned_assault'),
    run = add(g, 'legwork', 'deck')
  g.active = 'runner'
  g.runner.clicks = 1
  g.runner.credits = plan.card.cost! + run.card.cost!
  live(g, 'student_loans')
  add(g, 'legwork', 'discard')
  exercise(g.play(plan), d => (d.options.some(o => o.card === run.uid) ? pick(d, run) : pass(d)))
  assert.equal(run.zone, 'discard')
  assert.equal(g.runner.credits, 0)
  assert.equal(g.flags.playedRunEvent, 1)
})

test('Bribery can discount X, but never the additional Student Loans payment', () => {
  for (const x of [0, 1, 2]) {
    const g = fixture(),
      bribe = add(g, 'bribery')
    g.active = 'runner'
    install(g, 'ghosttongue')
    live(g, 'student_loans')
    add(g, 'bribery', 'discard')
    g.runner.credits = 3
    let quoted: number | undefined
    exercise(g.play(bribe), d => {
      const i = d.options.findIndex(o => o.amountOffer?.value === x)
      if (i < 0) return pass(d)
      quoted = d.options[i].amountOffer!.pay
      return i
    })
    assert.equal(quoted, 3 - g.runner.credits)
    assert.equal(g.runner.credits, x === 2 ? 0 : 1)
    assert.equal(bribe.zone, 'discard')
  }
})

// C.I. Fund's two "when your turn begins" abilities are independent.
// CR 9.2.8d lets the Corp pick either order.
for (const first of ['fundDeposit', 'fundInterest']) {
  test('C.I. Fund can resolve ' + first + ' first and resume the resulting deposit', () => {
    let g = fixture()
    const p = live(g, 'c_i_fund')
    p.counters.credit = 3
    step(g, 'keep')
    step(g, 'keep')
    if (g.project('corp').actions.some(a => a.kind === 'continue')) step(g, 'continue')
    g = reopen(g)
    let selected = g.project('corp').actions.find(a => a.trigger === first)
    assert.ok(selected)
    g.apply('corp', selected.key)
    g = reopen(g)
    selected = g.project('corp').actions.find(a => a.label === '3')
    assert.ok(selected)
    g.apply('corp', selected.key)
    assert.equal(g.installed('corp').find(a => a.uid === p.uid)!.counters.credit, first === 'fundDeposit' ? 8 : 6)
    assert.equal(g.corp.credits, 2)
  })
}

test('A pool 4 C.I. Fund deposit can still pay interest without a new ordering question', () => {
  let g = fixture()
  Object.assign(g, { cardPoolVersion: 4 })
  const p = live(g, 'c_i_fund')
  p.counters.credit = 3
  step(g, 'keep')
  step(g, 'keep')
  if (g.project('corp').actions.some(a => a.kind === 'continue')) step(g, 'continue')
  const deposit = g.project('corp').actions.find(a => a.label === '3')
  assert.ok(deposit)
  g = reopen(g)
  g.apply('corp', deposit.key)
  assert.equal(g.installed('corp').find(a => a.uid === p.uid)!.counters.credit, 8)
  assert.equal(g.corp.credits, 2)
})
