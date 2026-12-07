import { msg } from '../../engine/messages.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import traditional from '../../data/languages/zh-Hant.json' with { type: 'json' }
import { language } from '../../ui/i18n/translator.ts'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { cardLocations, choiceLabels, fundingName, identityChoice, pickCompletion, pickedCards, pickVerb, rigCopies } from '../../ui/table/choiceLabels.ts'
import { cardChoices } from '../../ui/table/board.ts'
import { add, exercise, fixture, identity, install, live, pass, pick, start, step } from '../rulings/corpRulingsHelpers.ts'

const zh = language('zh-Hant', traditional)

test('Rig copy labels match payment and pick targets despite gaps and reordered offers', () => {
  const g = fixture()
  const first = install(g, 'cezve')
  const other = install(g, 'daily_casts')
  const second = install(g, 'cezve')
  first.counters.credit = 0
  const actions = [second, first].map((p, i) => ({ kind: 'select', key: String(i), label: 'Choose Cezve', card: p.uid }))
  for (const side of ['corp', 'runner'] as const) {
    const v = g.project(side)
    const copies = rigCopies(v.rig)
    assert.equal(copies.get(first.uid), 1)
    assert.equal(copies.get(second.uid), 2)
    assert.equal(copies.has(other.uid), false)
    const places = cardLocations(v)
    assert.equal(fundingName(v, second.uid, places), 'Cezve #2')
    assert.equal(fundingName(v, second.uid, places, zh), zh.title({ id: 'cezve' }) + ' #2')
    assert.equal(places.get(other.uid)?.zone, 'Rig')
    const labels = choiceLabels(v, actions)
    assert.match(labels.get(actions[0])!, /^Rig · #2/)
    assert.match(labels.get(actions[1])!, /^Rig · #1/)
  }
})

test('Two hosted actions identify their hosts without naming unrezzed ice', () => {
  const g = fixture()
  const hidden = install(g, 'palisade', 'hq')
  const known = live(g, 'whitespace', 'rd')
  const actions = [hidden, known].map((host, i) => {
    const hush = install(g, 'hush')
    hush.host = host
    return { card: hush.uid, label: 'Move Hush to different ice', kind: 'ability', key: String(i) }
  })
  const v = g.project('runner')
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
  const v = fixture().project('runner')
  const actions = [2, 0].map(subIndex => ({ kind: 'choice', label: 'End the run', key: String(subIndex), subIndex }))
  assert.deepEqual([...choiceLabels(v, actions).values()], ['Subroutine 3', 'Subroutine 1'])
})

test('Cultivate shows the viewed order, then builds a private new order despite a reordered wire menu', () => {
  const g = new Match('rules', decks['starter-corp'], decks['starter-runner'], undefined, undefined, true)
  const op = add(g, 'cultivate')
  start(g)
  const top = ['whitespace', 'hedge_fund', 'tithe', 'offworld_office', 'tithe']
    .reverse().map(id => add(g, id, 'deck')).reverse()
  step(g, 'play', op)
  const choices = () => {
    const v = g.project('corp')
    return cardChoices(v, v.actions)!.items.map(item => item.a)
  }
  assert.deepEqual(choices().map(a => a.card), top.map(p => p.uid))
  step(g, 'select', top[0])
  step(g, 'select', top[1])
  g.restoreMenu(g.menu().reverse())
  const order = choices()
  assert.deepEqual(order.map(a => a.card), top.slice(2).map(p => p.uid))
  const labels = choiceLabels(g.project('corp'), order)
  assert.notEqual(labels.get(order[0]), labels.get(order[2]))
  g.apply('corp', order[2].key)
  assert.deepEqual(pickedCards(g.project('corp')).map(c => c.id), ['tithe'])
  assert.equal(g.project('runner').pickProgress, undefined)
  assert.equal(g.project('spectator').pickProgress, undefined)
  step(g, 'select', top[3])
  assert.deepEqual(g.corp.deck.slice(0, 3), [top[4], top[3], top[2]])
  // Being allowed to search the same deck never grants position information.
  exercise(g.pick('corp', msg('Search R&D'), g.corp.deck), d => {
    assert.ok(d.options.every(a => a.deckPosition === undefined))
    return 0
  })
})

test('Cataloguer can reorder identical revealed cards without exposing Corp copy handles', () => {
  const g = fixture()
  const source = install(g, 'cataloguer')
  for (const id of ['tithe', 'offworld_office', 'tithe']) add(g, id, 'deck')
  const top = g.corp.deck.slice(0, 4)
  let count = 0
  exercise(g.makeRun('rd'), d => {
    if (d.focus !== source) return pass(d)
    if (!d.pickProgress) return pick(d, 'Yes')
    const { orderedPrints, picked } = d.pickProgress
    assert.deepEqual(orderedPrints, top.slice(4 - count).reverse().map(c => c.id))
    assert.deepEqual(picked, [])
    assert.ok(d.options.every(a => a.card === undefined && a.id && a.deckPosition))
    const position = 4 - count++
    return d.options.findIndex(a => a.deckPosition === position)
  })
  assert.equal(count, 3)
  assert.deepEqual(g.corp.deck.slice(0, 4), top.reverse())
})

test('Stopping Madani after one pick keeps the stored program inactive until a paid install', () => {
  const g = fixture()
  const console = install(g, 'madani')
  const unity = add(g, 'unity')
  const cleaver = add(g, 'cleaver')
  start(g)
  for (let i = 0; i < 3; i++) step(g, 'credit')
  step(g, 'end-turn')
  step(g, 'select')
  const before = g.runner.credits
  step(g, 'ability', console)
  step(g, 'select', unity)
  const v = g.project('runner')
  assert.deepEqual(pickedCards(v).map(c => c.id), ['unity'])
  assert.equal(pickVerb(v, v.actions.find(a => a.card === cleaver.uid)!), 'Host')
  const done = v.actions.find(a => a.mode === 'decline')!
  assert.deepEqual(pickCompletion(v, { ...done, label: 'Renamed' }), msg('Done'))
  g.apply('runner', done.key)
  assert.equal(unity.host, console)
  assert.equal(g.runner.credits, before)
  const installStored = g.project('runner').actions.find(a => a.abilityMode === 'install' && a.card === console.uid)!
  g.apply('runner', installStored.key)
  assert.equal(unity.zone, 'installed')
  assert.equal(cleaver.zone, 'hand')
  assert.equal(g.runner.credits, before - 3)
})

test('A private R&D target stays separate from the identity causing its choice', () => {
  const g = fixture(true)
  const nuvem = identity(g, 'nuvem_sa_law_of_the_land')
  const op = add(g, 'hedge_fund')
  start(g)
  const top = add(g, 'whitespace', 'deck')
  step(g, 'play', op)
  const v = g.project('corp')
  assert.equal(v.focus?.uid, top.uid)
  assert.equal(identityChoice(v)?.uid, nuvem.uid)
  assert.equal(identityChoice(g.project('runner')), undefined)
  assert.equal(identityChoice(g.project('spectator')), undefined)
  // A suspended identity cannot take over the active ability's prompt
  // or a menu offering several triggers to order.
  assert.equal(identityChoice({ ...v, reaction: { parent: nuvem.id, source: op.id } }), undefined)
  assert.equal(identityChoice({ ...v, reaction: { source: nuvem.id, ordering: true } }), undefined)
})
