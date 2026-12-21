import test from 'node:test'
import assert from 'node:assert/strict'
import { Match } from '../../engine.ts'
import { decks } from '../../catalog.ts'
import { decisionLabel, priorityStep, progression } from '../../decisionLabels.ts'
import { cardMention } from '../../engine/messages.ts'
import { movementDestination } from '../../ui/table/runWindows.ts'
import { add, put, rez } from '../rulings/rigCases.ts'

function game() {
  const m = new Match('phases', decks['starter-corp'], decks['starter-runner'])
  const view = () => m.project('omni')
  function choose(kind: string, server?: string) {
    const v = view()
    const a = v.actions.find(a => a.kind === kind && (!server || a.server === server))
    assert.ok(a, v.phase + ' missing ' + kind)
    const label = decisionLabel(v, a)
    m.apply(v.decision, a.key)
    return label
  }
  return { m, view, choose }
}

test('Start turn offers the other player a response before the free draw and spends no click', () => {
  const { m, choose, view } = game()
  m.apply('corp', 'stop/start-window/always')
  m.apply('runner', 'stop/start-window/always')
  choose('keep')
  choose('keep')
  assert.equal(choose('continue'), 'Start turn')
  assert.equal(view().decision, 'runner')
  assert.equal(m.corp.hand.length, 5)
  assert.equal(choose('continue'), 'Let Corp start')
  assert.equal(m.corp.hand.length, 6)
  assert.equal(m.corp.clicks, 3)
  // Smart offers both paid and click actions here. This is no longer a pass.
  assert.equal(view().window, 'response')
  assert.equal(priorityStep(view()), undefined)
})

test('Respond goes straight to the waiting player, and a direct play returns to the action menu', () => {
  for (const direct of [false, true]) {
    const { m, choose, view } = game()
    choose('keep')
    choose('keep')
    put(m, 'nico_campaign', 'new')
    const lunch = put(m, 'no_free_lunch')
    const ability = m.project('runner').responses!.find(a => a.card === lunch.uid)!
    m.apply('runner', direct ? ability.key : 'respond')
    if (!direct) {
      assert.equal(view().decision, 'runner')
      assert.equal(choose('continue'), 'Let Corp act')
    }
    assert.equal(view().decision, 'corp')
    assert.equal(priorityStep(view()), undefined)
    assert.equal(lunch.zone, direct ? 'discard' : 'installed')
  }
})

test('Only a live encounter warns about firing. Passing during movement still allows jacking out', () => {
  const { m, choose, view } = game()
  rez(m, 'palisade', 'hq')
  put(m, 'cleaver')
  m.apply('runner', 'stop/encounter-ice/always')
  m.apply('runner', 'stop/movement/always')
  choose('keep')
  choose('keep')
  for (let i = 0; i < 3; i++) choose('credit')
  choose('end-turn')
  choose(view().actions[0].kind) // Discard down to five.
  choose('run', 'hq')
  const v = view()
  const progress = () => {
    const v = view()
    return progression(v, v.actions.find(a => a.kind === 'continue')!)
  }
  assert.equal(progress(), 'fire')
  assert.equal(priorityStep(v)?.fires, true)
  assert.equal(priorityStep(v)?.label, 'Let Palisade end the run')
  assert.ok(v.run)
  // A redirected run can still be in the old window with the old ice on the board.
  const displaced = { ...v, run: { ...v.run, phase: 'movement' } }
  assert.ok(!priorityStep(displaced)?.fires)
  choose('dynamic-ability')
  assert.equal(progress(), 'ordinary')
  assert.ok(!priorityStep(view())?.fires)
  assert.equal(choose('continue'), 'Continue past ice')
  assert.equal(view().window, 'movement')
  assert.equal(progress(), 'ordinary')
  choose('continue')
  assert.equal(priorityStep(view()), undefined)
  assert.equal(progress(), 'ordinary')
  choose('jack-out')
  assert.ok(!view().run)
})

test('Continuing a run as a card answer can cause damage and requires a separate choice', () => {
  const { m: g, choose } = game()
  g.active = 'runner'
  rez(g, 'lionsmane', 'rd')
  choose('keep')
  choose('keep')
  choose('run', 'rd')
  const v = g.project('runner')
  const fire = v.actions.find(a => a.kind === 'continue')!
  assert.equal(progression(v, fire), 'fire')
  g.apply('runner', fire.key)
  const payment = g.project('runner')
  assert.ok(payment.actions.every(a => !progression(payment, a)))
  g.apply('runner', payment.actions.find(a => a.mode === 'pay')!.key)
  const choice = g.project('runner')
  assert.equal(choice.actions.length, 2)
  assert.ok(choice.actions.every(a => a.pickPurpose === 'jackOut' && !progression(choice, a)))
  const before = g.runner.hand.length
  g.apply('runner', choice.actions.find(a => a.answer === false)!.key)
  assert.equal(g.runner.hand.length, before - 2)
})

test('Movement distinguishes passed and upcoming ice without naming hidden or displaced cards', () => {
  const { m, choose, view } = game()
  const inner = put(m, 'diviner', 'hq')
  const outer = rez(m, 'palisade', 'hq')
  put(m, 'cleaver')
  choose('keep')
  choose('keep')
  for (let i = 0; i < 3; i++) choose('credit')
  choose('end-turn')
  choose(view().actions[0].kind)
  choose('run', 'hq')
  choose('dynamic-ability')
  assert.ok(view().actions.some(a => a.kind === 'jack-out'))
  const destination = () => movementDestination(view(), true)
  const hidden = destination()
  assert.ok(hidden)
  assert.deepEqual(hidden, movementDestination(m.project('runner'), true))
  assert.ok(cardMention(hidden.heading, outer.card))
  assert.ok(!cardMention(hidden.heading, inner.card))
  assert.ok(!cardMention(hidden.pass, inner.card))
  inner.rezzed = true
  const revealed = destination()
  assert.deepEqual(revealed?.heading, hidden.heading)
  assert.ok(cardMention(revealed?.pass, inner.card))
  assert.ok(cardMention(movementDestination(view(), false)?.heading, inner.card))
  inner.rezzed = false
  assert.deepEqual(destination(), hidden)
  const v = view()
  assert.ok(v.run)
  const displaced = { ...v, run: { ...v.run, ice: inner.uid } }
  assert.ok(!cardMention(movementDestination(displaced, true)?.heading, outer.card))
  outer.rezzed = false
  assert.deepEqual(destination(), movementDestination(m.project('runner'), true))
  assert.ok(!cardMention(destination()?.heading, outer.card))
})

test('The encounter, pass action and resolution agree when Bankhar or Banner changes Palisade', () => {
  for (const program of ['tsakhia_bankhar_gantulga', 'banner']) {
    const { m, choose, view } = game()
    const bankhar = program !== 'banner'
    rez(m, 'palisade', 'hq')
    const source = put(m, program)
    m.apply('runner', 'stop/encounter-ice/always')
    m.apply('runner', 'stop/movement/always')
    choose('keep')
    choose('keep')
    for (let i = 0; i < 3; i++) choose('credit')
    choose('end-turn')
    choose(view().actions[0].kind)
    if (bankhar) m.apply('runner', view().actions.find(a => a.mode === 'hq')!.key)
    choose('run', 'hq')
    if (!bankhar) m.apply('runner', view().actions.find(a => a.card === source.uid)!.key)
    const row = view().servers[0].ice[0].subs![0]
    assert.equal(row.subEffect?.end, undefined)
    assert.deepEqual(m.project('corp').servers[0].ice[0].subs![0], row)
    const hand = m.runner.hand.length
    if (bankhar) {
      assert.match(row.label, /Bankhar.*1 net damage/)
      assert.equal(row.subEffect?.damage, 1)
      assert.equal(choose('continue'), 'Resolve 1 net damage')
    } else {
      assert.match(row.label, /Can’t end the run/)
      assert.doesNotMatch(choose('continue'), /end the run/)
    }
    assert.equal(view().cascades![0].rows[0].label, row.label)
    assert.equal(m.runner.hand.length, hand - Number(bankhar))
    assert.equal(view().window, 'movement')
    assert.equal(view().choices, undefined)
  }
})

test('Smart identifies the tag-removal play after refreshing the offer without exposing it to the Corp', () => {
  for (const id of ['flip_switch', 'no_free_lunch']) {
    const { m, choose, view } = game()
    put(m, id)
    choose('keep')
    choose('keep')
    for (let i = 0; i < 3; i++) choose('credit')
    choose('end-turn')
    choose(view().actions[0].kind)
    m.runner.tags = 1
    choose('run', 'rd')
    m.reissueMenu('updated')
    const v = m.project('runner')
    assert.equal(v.window, 'initiation')
    const action = v.actions.find(a => a.key === v.pause?.key)!
    assert.equal(action.abilityMode, 'remove-tag')
    assert.equal(m.project('corp').pause, undefined)
    m.apply('runner', action.key)
    assert.equal(m.runner.tags, 0)
    assert.equal(view().pause, undefined)
    choose('jack-out')
  }
})

test('Neither the Corp’s rez shortfall nor an unrevealed R&D access crosses seats', () => {
  const { m, choose, view } = game()
  put(m, 'palisade', 'rd')
  choose('keep')
  choose('keep')
  for (let i = 0; i < 3; i++) choose('credit')
  choose('end-turn')
  choose(view().actions[0].kind)
  m.corp.credits = 1
  const agenda = add(m, 'offworld_office', 'deck')
  choose('run', 'rd')
  assert.equal(m.project('corp').pause?.reason, 'board')
  assert.match(m.project('corp').pickHint!, /2₡/)
  assert.equal(m.project('runner').pickHint, undefined)
  assert.equal(m.project('runner').pause, undefined)
  choose('continue')
  choose('continue')
  const access = m.project('runner').accessing!
  assert.equal(access.id, agenda.id)
  assert.equal(m.project('corp').accessing, undefined)
  m.apply('runner', view().actions.find(a => a.access === 'steal')!.key)
  assert(m.runner.scored.includes(agenda))
  assert.equal(m.project('runner').accessing, undefined)
})
