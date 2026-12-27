import { examples } from './examples.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import { cards } from '../../catalog.ts'
import type { View } from '../../types.ts'
import { decisionLabel, priorityStep, progression } from '../../decisionLabels.ts'
import { cardMention } from '../../engine/messages.ts'
import { movementDestination } from '../../ui/table/runWindows.ts'

const samples = examples('prioritySteps')

function continueLabel(v: View) {
  const action = v.actions.find(a => a.kind === 'continue')
  assert.ok(action, 'Missing continue action in ' + v.phase)
  return decisionLabel(v, action)
}

test('Start turn offers the other player a response before the free draw and spends no click', () => {
  const response = samples.view('response'), opening = samples.view('opening')
  assert.equal(continueLabel(samples.view('start')), 'Start turn')
  assert.equal(response.decision, 'runner')
  assert.equal(response.corp.hand.length, 5)
  assert.equal(continueLabel(response), 'Let Corp start')
  assert.equal(opening.corp.hand.length, 6)
  assert.equal(opening.corp.clicks, 3)
  assert.equal(opening.window, 'response')
  assert.equal(priorityStep(opening), undefined)
})

test('Respond goes straight to the waiting player, and a direct play returns to the action menu', () => {
  const waiting = samples.view('waiting')
  assert.equal(waiting.decision, 'runner')
  assert.equal(continueLabel(waiting), 'Let Corp act')
  const lunch = waiting.rig.find(f => f.id === 'no_free_lunch')!
  assert.ok(samples.view('respond-goes-straight-the-waiting/ability').responses?.some(a => a.card === lunch.uid))
  for (const view of [samples.view('returned'), samples.view('direct')]) {
    assert.equal(view.decision, 'corp')
    assert.equal(priorityStep(view), undefined)
  }
  assert.ok(samples.view('returned').rig.some(f => f.uid === lunch.uid))
  assert.ok(samples.view('direct').runner.discard.some(f => f.id === lunch.id))
})

test('Only a live encounter warns about firing. Passing during movement still allows jacking out', () => {
  const v = samples.view('encounter')
  const progress = (board: View) => progression(board, board.actions.find(a => a.kind === 'continue')!)
  assert.equal(progress(v), 'fire')
  assert.equal(priorityStep(v)?.fires, true)
  assert.equal(priorityStep(v)?.label, 'Let Palisade end the run')
  assert.ok(v.run)
  // A redirected run can still be in the old window with the old ice on the board.
  const displaced = { ...v, run: { ...v.run, phase: 'movement' } }
  assert.ok(!priorityStep(displaced)?.fires)
  const broken = samples.view('broken'), movement = samples.view('movement'), jack = samples.view('jack')
  assert.equal(progress(broken), 'ordinary')
  assert.ok(!priorityStep(broken)?.fires)
  assert.equal(continueLabel(broken), 'Continue past ice')
  assert.equal(movement.window, 'movement')
  assert.equal(progress(movement), 'ordinary')
  assert.equal(priorityStep(jack), undefined)
  assert.equal(progress(jack), 'ordinary')
  assert.ok(jack.actions.some(a => a.kind === 'jack-out'))
  assert.ok(!samples.view('ended').run)
})

test('Continuing a run as a card answer can cause damage and requires a separate choice', () => {
  const v = samples.view('continuing-run-card-answer-can/runner')
  const fire = v.actions.find(a => a.kind === 'continue')!
  assert.equal(progression(v, fire), 'fire')
  const payment = samples.view('continuing-run-card-answer-can/payment')
  assert.ok(payment.actions.every(a => !progression(payment, a)))
  const choice = samples.view('continuing-run-card-answer-can/choice')
  assert.equal(choice.actions.length, 2)
  assert.ok(choice.actions.every(a => a.pickPurpose === 'jackOut' && !progression(choice, a)))
})

test('Movement distinguishes passed and upcoming ice without naming hidden or displaced cards', () => {
  const inner = cards.diviner, outer = cards.palisade
  const initial = samples.view('hidden')
  assert.ok(initial.actions.some(a => a.kind === 'jack-out'))
  const hidden = movementDestination(initial, true)
  assert.ok(hidden)
  assert.deepEqual(hidden, movementDestination(samples.view('movement-distinguishes-passed-and-upcoming/runner'), true))
  assert.ok(cardMention(hidden.heading, outer))
  assert.ok(!cardMention(hidden.heading, inner))
  assert.ok(!cardMention(hidden.pass, inner))
  const revealed = movementDestination(samples.view('revealed'), true)
  assert.deepEqual(revealed?.heading, hidden.heading)
  assert.ok(cardMention(revealed?.pass, inner))
  assert.ok(cardMention(movementDestination(samples.view('revealed'), false)?.heading, inner))
  const v = samples.view('concealed')
  assert.deepEqual(movementDestination(v, true), hidden)
  assert.ok(v.run)
  const displaced = { ...v, run: { ...v.run, ice: v.servers[0].ice[0].uid } }
  assert.ok(!cardMention(movementDestination(displaced, true)?.heading, outer))
  const departed = movementDestination(samples.view('departed'), true)
  assert.deepEqual(departed, movementDestination(samples.view('movement-distinguishes-passed-and-upcoming/runner2'), true))
  assert.ok(!cardMention(departed?.heading, outer))
})

test('The encounter, pass action and resolution agree when Bankhar or Banner changes Palisade', () => {
  for (const [index, bankhar] of [true, false].entries()) {
    const v = samples.view(bankhar ? 'bankhar' : 'banner')
    const after = samples.view(bankhar ? 'damaged' : 'protected')
    const row = v.servers[0].ice[0].subs![0]
    assert.equal(row.subEffect?.end, undefined)
    assert.deepEqual(samples.view('the-encounter-pass-action-and/corp', index).servers[0].ice[0].subs![0], row)
    if (bankhar) {
      assert.match(row.label, /Bankhar.*1 net damage/)
      assert.equal(row.subEffect?.damage, 1)
      assert.equal(continueLabel(v), 'Resolve 1 net damage')
    } else {
      assert.match(row.label, /Can’t end the run/)
      assert.doesNotMatch(continueLabel(v), /end the run/)
    }
    assert.equal(after.cascades![0].rows[0].label, row.label)
    assert.equal(after.runner.hand.length, v.runner.hand.length - Number(bankhar))
    assert.equal(after.window, 'movement')
    assert.equal(after.choices, undefined)
  }
})

test('Smart identifies the tag-removal play after refreshing the offer without exposing it to the Corp', () => {
  for (const [index, moment] of (['flipSwitch', 'lunch'] as const).entries()) {
    const v = samples.view('smart-identifies-the-tag-removal/runner', index)
    assert.equal(v.window, 'initiation')
    const action = v.actions.find(a => a.key === v.pause?.key)!
    assert.equal(action.abilityMode, 'remove-tag')
    assert.equal(samples.view('smart-identifies-the-tag-removal/corp', index).pause, undefined)
    assert.equal(samples.view(moment).runner.tags, 0)
    assert.equal(samples.view(moment).pause, undefined)
  }
})

test('Neither the Corp’s rez shortfall nor an unrevealed R&D access crosses seats', () => {
  const agenda = { uid: 'ICkCu5Cej5faj-', id: 'offworld_office' }
  assert.equal(samples.view('neither-the-corp-rez-shortfall/corp').pause?.reason, 'board')
  assert.match(samples.view('neither-the-corp-rez-shortfall/corp').pickHint!, /2₡/)
  assert.equal(samples.view('neither-the-corp-rez-shortfall/runner').pickHint, undefined)
  assert.equal(samples.view('neither-the-corp-rez-shortfall/runner').pause, undefined)
  const access = samples.view('neither-the-corp-rez-shortfall/access').accessing!
  assert.equal(access.id, agenda.id)
  assert.equal(samples.view('neither-the-corp-rez-shortfall/corp2').accessing, undefined)
  assert.equal(samples.view('neither-the-corp-rez-shortfall/runner2').accessing, undefined)
})
