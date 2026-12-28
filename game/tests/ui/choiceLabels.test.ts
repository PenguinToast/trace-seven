import { examples } from './examples.ts'
import { msg } from '../../engine/messages.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import traditional from '../../data/languages/zh-Hant.json' with { type: 'json' }
import { language } from '../../ui/i18n/translator.ts'
import { cardLocations, choiceLabels, fundingName, identityChoice, pickCompletion, pickedCards, pickVerb, rigCopies } from '../../ui/table/choiceLabels.ts'
import { cardChoices } from '../../ui/table/board.ts'
import { triggerPayouts, triggerSequence } from '../../ui/table/triggerSequence.ts'

const samples = examples('choiceLabels')
const zh = language('zh-Hant', traditional)

test('An order binds each instruction on a repeated source regardless of menu order', () => {
  const fund = { kind: 'choice', label: 'Fund', card: 'fund' }
  const deposit = { ...fund, key: 'deposit', triggerPart: 0 }
  const interest = { ...fund, key: 'interest', triggerPart: 1 }
  const income = { kind: 'choice', label: 'Collect', card: 'campaign', key: 'income' }
  const order = ['fund', 'campaign', 'fund']
  for (const offered of [[deposit, interest, income], [income, interest, deposit]]) {
    assert.deepEqual(triggerSequence(offered, order), ['deposit', 'income', 'interest'])
    assert.deepEqual(triggerSequence(offered, ['campaign', 'fund', 'fund']), ['income', 'deposit', 'interest'])
  }
  assert.equal(triggerSequence([{ ...fund, key: 'a' }, income, { ...fund, key: 'b' }], order), undefined)
  assert.equal(triggerSequence([deposit, income, { ...interest, triggerPart: 0 }], order), undefined)
  assert.equal(triggerSequence([deposit, income, interest], ['fund', 'fund', 'missing']), undefined)
})

test('Collect follows the dragged payout order and compact menus use visible board copies', () => {
  const payout = (card: string) => ({ a: { kind: 'choice', label: 'Collect', key: 'pay-' + card, card, triggerIncome: 2 } })
  const one = payout('one')
  const two = payout('two')
  const question = { a: { kind: 'choice', label: 'Deposit', key: 'ask', card: 'fund' } }
  const rows = [two, question, one]
  assert.deepEqual(triggerPayouts(rows), [two, one])
  assert.deepEqual(triggerPayouts(rows, ['one', 'fund', 'two']), [one, two])
  assert.deepEqual(triggerPayouts(rows.reverse(), ['one', 'fund', 'two']), [one, two])
  assert.deepEqual(triggerPayouts(rows, ['one']), [])
})

test('Rig copy labels match payment and pick targets despite gaps and reordered offers', () => {
  const first = { uid: 'sUaCutnJ_P4ii2', id: 'cezve' }
  const other = { uid: '86UT8AlWwvFZes', id: 'daily_casts' }
  const second = { uid: '4Fm3phWnDRyggb', id: 'cezve' }
  const actions = [second, first].map((p, i) => ({ kind: 'select', key: String(i), label: 'Choose Cezve', card: p.uid }))
  for (const side of ['corp', 'runner'] as const) {
    const v = samples.view('rig-copy-labels-match-payment/view', Number(side === 'runner'))
    const copies = rigCopies(v.rig)
    assert.equal(copies.get(first.uid), 1)
    assert.equal(copies.get(second.uid), 2)
    assert.equal(copies.has(other.uid), false)
    const places = cardLocations(v)
    assert.equal(places.get(other.uid)?.zone, 'Rig')
    assert.equal(fundingName(v, second.uid, places), 'Cezve #2')
    assert.equal(fundingName(v, second.uid, places, zh), zh.title({ id: 'cezve' }) + ' #2')
    const labels = choiceLabels(v, actions)
    assert.match(labels.get(actions[0])!, /^Rig · #2/)
    assert.match(labels.get(actions[1])!, /^Rig · #1/)
  }
})

test('Two hosted actions identify their hosts without naming unrezzed ice', () => {
  const actions = ['cMp7hLXXCBt8vO', 'sYwrQ8o_8T8CXl'].map((card, i) => {
    return { card, label: 'Move Hush to different ice', kind: 'ability', key: String(i) }
  })
  const v = samples.view('two-hosted-actions-identify-their/runner')
  const labels = choiceLabels(v, actions)
  assert.equal(labels.get(actions[0]), 'HQ · ice 1 · hosted')
  assert.equal(labels.get(actions[1]), 'R&D · ice 1 · on Whitespace')
  assert.equal(choiceLabels(v, [actions[0]]).size, 0)
  const localized = choiceLabels(v, actions, zh)
  assert.equal(localized.get(actions[0]), zh.t('{0} · ice {1}', { 0: zh.t('HQ'), 1: 1 }) + ' · ' + zh.t('Hosted'))
  assert.equal(localized.get(actions[1]), zh.t('{0} · ice {1}', { 0: zh.t('R&D'), 1: 1 }) + ' · ' +
    zh.t('Hosted on {0}', { 0: zh.title({ id: 'whitespace' }) }))
})

test('Duplicate break options keep their original positions when some copies cannot be broken', () => {
  const v = samples.view('duplicate-break-options-keep-their/runner')
  const actions = [2, 0].map(subIndex => ({ kind: 'choice', label: 'End the run', key: String(subIndex), subIndex }))
  assert.deepEqual([...choiceLabels(v, actions).values()], ['Subroutine 3', 'Subroutine 1'])
})

test('Cultivate shows the viewed order, then builds a private new order after the offer is refreshed', () => {
  const top = ['9OhLtaUp7VLyp-', 'sYwrQ8o_8T8CXl', 'cMp7hLXXCBt8vO', '-zgnpsCwyWYB3F', '4Fm3phWnDRyggb']
  const choices = (index: number) => {
    const v = samples.view('cultivate-shows-the-viewed-order/corp', index)
    return cardChoices(v, v.actions)!.items.map(item => item.a)
  }
  assert.deepEqual(choices(0).map(a => a.card), top)
  const order = choices(1)
  assert.deepEqual(order.map(a => a.card), top.slice(2))
  const labels = choiceLabels(samples.view('cultivate-shows-the-viewed-order/labels'), order)
  assert.notEqual(labels.get(order[0]), labels.get(order[2]))
  assert.deepEqual(pickedCards(samples.view('cultivate-shows-the-viewed-order/corp2'), zh).map(c => c.id), ['tithe'])
  assert.equal(samples.view('cultivate-shows-the-viewed-order/runner').pickProgress, undefined)
  assert.equal(samples.view('cultivate-shows-the-viewed-order/spectator').pickProgress, undefined)
})

test('Stopping Madani after one pick keeps the stored program inactive until a paid install', () => {
  const console = { uid: 'sUaCutnJ_P4ii2', id: 'madani' }
  const cleaver = { uid: '4Fm3phWnDRyggb', id: 'cleaver' }
  const v = samples.view('stopping-madani-after-one-pick/runner')
  assert.deepEqual(pickedCards(v, zh).map(c => c.id), ['unity'])
  assert.equal(pickVerb(v, v.actions.find(a => a.card === cleaver.uid)!), 'Host')
  const done = v.actions.find(a => a.mode === 'decline')!
  assert.deepEqual(pickCompletion(v, { ...done, label: 'Renamed' }), msg('Done'))
  const installStored = samples.view('stopping-madani-after-one-pick/installStored').actions.find(a => a.abilityMode === 'install' && a.card === console.uid)!
  assert.ok(installStored)
})

test('A private R&D target stays separate from the identity causing its choice', () => {
  const nuvem = { uid: 'sUaCutnJ_P4ii2', id: 'nuvem_sa_law_of_the_land' }
  const op = { uid: '86UT8AlWwvFZes', id: 'hedge_fund' }
  const top = { uid: '-zgnpsCwyWYB3F', id: 'whitespace' }
  const v = samples.view('private-target-stays-separate-from/corp')
  assert.equal(v.focus?.uid, top.uid)
  assert.equal(identityChoice(v)?.uid, nuvem.uid)
  assert.equal(identityChoice(samples.view('private-target-stays-separate-from/runner')), undefined)
  assert.equal(identityChoice(samples.view('private-target-stays-separate-from/spectator')), undefined)
  // A suspended identity cannot take over the active ability's prompt
  // or a menu offering several triggers to order.
  assert.equal(identityChoice({ ...v, reaction: { parent: nuvem.id, source: op.id } }), undefined)
  assert.equal(identityChoice({ ...v, reaction: { source: nuvem.id, ordering: true } }), undefined)
})
