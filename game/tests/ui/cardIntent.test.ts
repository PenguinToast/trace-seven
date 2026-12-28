import { examples } from './examples.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import type { Action, BreakQuote } from '../../types.ts'
import { board } from '../../ui/table/board.ts'
import { canBuffer } from '../../ui/table/repeatAction.ts'
import { cardIntent } from '../../ui/table/cardIntent.ts'

const samples = examples('cardIntent')

test('An unseen access card identifies its public root slot and accesses that copy', () => {
  const v = samples.view('unseen-access-card-identifies-its/runner')
  const menu = board(v, v.actions)
  const picks = v.actions.map(a => cardIntent(v, menu.cards.get(a)!, [a], { quick: true })!)
  assert.deepEqual(picks.map(p => p.note), ['Access · Server 1 · root 1', 'Access · Server 1 · root 2'])
  assert.deepEqual(picks.map(p => p.action?.key), v.actions.map(a => a.key))
})

test('Cohort Guidance Program distinguishes trashing from HQ from revealing the same title in Archives', () => {
  const held = { uid: '4Fm3phWnDRyggb', id: 'petty_cash' }
  const archived = { uid: '-zgnpsCwyWYB3F', id: 'petty_cash' }
  const v = samples.view('cohort-guidance-program-distinguishes-trashing/corp')
  const menu = board(v, v.actions)
  const intent = (uid: string) => {
    const plays = menu.plays.get(uid)!
    return cardIntent(v, menu.cards.get(plays[0])!, plays, { quick: true })!
  }
  assert.equal(intent(held.uid).trash, true)
  const reveal = intent(archived.uid)
  assert.equal(reveal.trash, false)
  assert.equal(reveal.action?.card, archived.uid)
  assert.notEqual(reveal.action?.key, intent(held.uid).action?.key)
})

test('A ready agenda without an overadvancement bonus shortcuts Score and keeps Advance in review', () => {
  const card = { uid: '86UT8AlWwvFZes', id: 'luminal_transubstantiation', server: 'remote1' }
  const v = samples.view('ready-agenda-without-overadvancement-bonus/corp')
  const menu = board(v, v.actions)
  const plays = menu.plays.get(card.uid)!
  const score = plays.find(a => a.kind === 'score')!
  const advance = plays.find(a => a.kind === 'advance')!
  const face = menu.cards.get(score)!
  const quick = cardIntent(v, face, plays, { quick: true })!
  assert.equal(quick.action, score)
  assert.equal(quick.alternatives, true)
  assert.equal(cardIntent(v, face, plays, { quick: false })!.action, undefined)
  assert.equal(cardIntent(v, face, [advance], { quick: true, taught: advance })!.action, undefined)
  assert.ok(board(v, v.actions, face).primary.includes(advance))
})

test('Agendas that reward extra advancement always review Score, even when it is the only play', () => {
  const card = { uid: '86UT8AlWwvFZes', id: 'project_atlas', server: 'remote1' }
  const v = samples.view('agendas-that-reward-extra-advancement/corp')
  const menu = board(v, v.actions)
  const plays = menu.plays.get(card.uid)!
  const score = plays.find(a => a.kind === 'score')!
  const advance = plays.find(a => a.kind === 'advance')!
  const face = menu.cards.get(score)!
  assert.equal(cardIntent(v, face, plays, { quick: true })!.action, undefined)
  assert.equal(cardIntent(v, face, [score], { quick: true })!.action, undefined)
  assert.equal(cardIntent(v, face, [score], { quick: true, taught: score })!.action, undefined)
  const options = board(v, v.actions, face)
  assert.ok(options.primary.includes(score) && options.primary.includes(advance))
})

test('Score cards can spend counters in one click but forfeiting is always a separate choice', () => {
  const v = samples.view('score-cards-can-spend-counters/corp')
  const menu = board(v, v.actions)
  const intent = (id: string, quick: boolean) => {
    const face = v.corp.scored.find(f => f.id === id)!
    return cardIntent(v, face, menu.plays.get(face.uid)!, { quick, scored: true })!
  }
  assert.equal(intent('false_lead', true).action, undefined)
  assert.equal(intent('remastered_edition', false).action, undefined)
  assert.ok(intent('remastered_edition', true).action)
})

test('A selected break replaces the full-break shortcut without paying for the other rows', () => {
  const v = samples.view('selected-break-replaces-the-full/runner')
  const face = v.rig.find(f => f.id === 'cleaver')!
  const plays = board(v, v.actions).plays.get(face.uid)!
  const full = cardIntent(v, face, plays, { quick: true })!
  assert.equal(full.action?.dynamic, 'auto-pump-and-break')
  assert.ok(full.alternatives)
  const sources = plays.filter((a): a is Action & { breakQuote: BreakQuote } => !!a.breakQuote)
  const selected = cardIntent(v, face, plays, { quick: true, picked: 2, sources })!
  assert.ok(selected.partial)
  assert.ok(sources.some(action => action === selected.action))
  assert.notEqual(selected.action?.key, full.action?.key)
})

test('Leech spends exactly one virus on the encountered ice and keeps review available', () => {
  for (const [index, left] of [1, 0].entries()) {
    const v = samples.view('leech-spends-exactly-one-virus/runner', index)
    const menu = board(v, v.actions)
    const face = v.rig.find(f => f.id === 'leech')!
    assert.equal(face.counters?.virus, left + 1)
    const plays = menu.plays.get(face.uid)!
    const quick = cardIntent(v, face, plays, { quick: true })!
    assert.equal(quick.action, plays[0])
    assert.deepEqual(quick.boardPrice?.counter, { type: 'virus', count: 1 })
    assert.equal(cardIntent(v, face, plays, { quick: false })!.action, undefined)
    assert.equal(cardIntent(v, face, plays, { quick: true, picked: 1 })!.action, undefined)
    const alternate = { ...v, actions: [...v.actions, { ...plays[0], key: 'another', secondary: true }] }
    assert.equal(cardIntent(alternate, face, plays, { quick: true })!.action, undefined)
    const smc = v.rig.find(f => f.id === 'self_modifying_code')!
    const search = cardIntent(v, smc, menu.plays.get(smc.uid)!, { quick: true })!
    assert(search.action && !canBuffer(v, search.action))
    assert.deepEqual(search.boardPrice, { trash: true, credits: 2 })
  }
  const after = samples.view('leech-spends-exactly-one-virus/runner2')
  const leech = after.rig.find(f => f.id === 'leech')!
  assert.equal(leech.counters?.virus, 0)
  assert.ok(!after.actions.some(a => a.card === leech.uid))
})

test('Revolver offers counters directly but never defaults to trash after the last counter', () => {
  const intent = (index: number) => {
    const v = samples.view('revolver-offers-counters-directly-but/runner', index)
    const face = v.rig.find(f => f.id === 'revolver')!
    const plays = board(v, v.actions).plays.get(face.uid)!
    const sources = plays.filter((a): a is Action & { breakQuote: BreakQuote } => !!a.breakQuote)
    return cardIntent(v, face, plays, { quick: true, picked: 1, sources })!
  }
  const selected = intent(0)
  assert.equal(selected.action!.abilityMode, 'power')
  assert.match(selected.note, /1 power counter/)
  const empty = intent(1)
  assert.equal(empty.action, undefined)
  assert.equal(empty.trash, true)
})

test('A Corp asset can gain or store credits directly when only a click is due', () => {
  for (const [index, id] of ['capital_investors', 'marked_accounts', 'reboot_marked_accounts'].entries()) {
    const v = samples.view('corp-asset-can-gain-store/corp', index), menu = board(v, v.actions)
    const p = v.servers.flatMap(s => s.root).find(f => f.id === id)!
    const plays = menu.plays.get(p.uid)!
    const intent = cardIntent(v, menu.cards.get(plays[0])!, plays, { quick: true })!
    assert.ok(intent.action?.singleClick, id)
    assert.deepEqual(intent.boardPrice, { clicks: 1 }, id)
  }
})

test('Quick Play reviews a copied self-trash and never chooses between counter offers by order', () => {
  const v = samples.view('revolver-offers-counters-directly-but/runner')
  const face = v.rig.find(f => f.id === 'revolver')!
  const plays = board(v, v.actions).plays.get(face.uid)!
  const power = plays.find(a => a.breakQuote?.breakCounter)!
  const quote = power.breakQuote!
  const first = { ...power, breakQuote: quote }
  const second = { ...first, key: 'another-counter' }
  const trash = { ...power, key: 'copied', abilityMode: undefined,
    breakQuote: { ...quote, breakCounter: undefined, price: 1, trashSelf: true as const } }
  const tap = (sources: (Action & { breakQuote: BreakQuote })[]) =>
    cardIntent(v, face, plays, { quick: true, picked: 1, sources })!
  assert.equal(tap([trash]).action, undefined)
  assert.equal(tap([trash]).trash, true)
  for (const options of [[first, second], [second, first]]) {
    assert.equal(tap(options).action, undefined)
    assert.equal(tap([...options, trash]).action, undefined)
  }
  assert.equal(tap([trash, first]).action, first)
})

test('Only fully priced compound abilities can shortcut a deliberate tap, never a queued repeat', () => {
  for (const [index, [id, price]] of ([
    ['magnum_opus', 'simple'], ['zona_sul_shipping', 'simple'],
    ['technical_writer', { clicks: 1, trash: true }], ['gorman_drip_v1', { clicks: 1, trash: true }],
    ['hemorrhage', { clicks: 1, counter: { type: 'virus', count: 2 } }],
    ['self_modifying_code', { credits: 2, trash: true }],
    ['reclaim', { clicks: 1, trash: true, grip: 1 }],
    ['kati_jones', 'review'], ['zer0', 'review'],
  ] as const).entries()) {
    const v = samples.view('only-fully-priced-compound-abilities/runner', index), menu = board(v, v.actions)
    const p = v.rig.find(f => f.id === id)!
    const plays = menu.plays.get(p.uid)!
    assert.equal(plays.length, id === 'kati_jones' ? 2 : 1, id)
    const intent = cardIntent(v, menu.cards.get(plays[0])!, plays, { quick: true })!
    assert.equal(plays.some(a => a.singleClick), price === 'simple', id)
    assert.equal(canBuffer(v, plays[0]), price === 'simple', id)
    assert.equal(intent.action, price === 'review' ? undefined : plays[0], id)
    if (typeof price === 'object') assert.deepEqual(intent.boardPrice, price, id)
    if (id === 'technical_writer') {
      assert.deepEqual(samples.view('only-fully-priced-compound-abilities/runner2').actions.find(a => a.key === plays[0].key), plays[0])
    }
  }
})

test('A compound counter price cannot authorize a shortcut when another card can pay', () => {
  const p = { uid: 'sUaCutnJ_P4ii2', id: 'hemorrhage' }
  const v = samples.view('compound-counter-price-cannot-authorize/runner'), menu = board(v, v.actions)
  const [play] = menu.plays.get(p.uid)!
  assert(play.terms?.boardPrice && !play.quickAbility)
  assert(!cardIntent(v, menu.cards.get(play)!, [play], { quick: true })!.action)
})
