import { examples } from './examples.ts'
import assert from 'node:assert/strict'
import test from 'node:test'
import { english, msg } from '../../engine/messages.ts'
import { packBoard, playbackWriter, restorePlayback } from '../../engine/playback.ts'
import { moveMessage, readPlaybackMove } from '../../engine/playbackMove.ts'
import { breakQuotes } from './replayQuotes.ts'
import { checkStoredBoard } from '../../engine/replayBoard.ts'
import { groupBreaks, visibleBreakSlots } from '../../ui/table/breakFeedback.ts'
import { runIce } from '../../decisionLabels.ts'
import { authorMove, boardMove, decisionId, encounterRows } from '../../liveMove.ts'
import { importReplay } from '../../ui/table/importReplay.ts'
import { quotedBreak, totalPrice, splitPrice } from '../../ui/table/breakPayment.ts'
import { summarizeChanges } from '../../ui/table/changeSummary.ts'
import type { View } from '../../types.ts'
import { breakCaptions, replayBreak } from '../../ui/table/replayBreak.ts'

const samples = examples('replayBreak')

test('Drafts follow the playable menu and seat, including a prepared action or an off-turn response', () => {
  const v = samples.view('live-breaks-bind-the-chosen/view')
  const match = { id: 'draft', branch: 1, revision: 4 }
  const offers = ['A', 'B'].map(key => ({ kind: 'ability', key, label: key }))
  const before = decisionId(match, v, offers)
  for (const mode of ['prepared', 'response', 'lesson', 'practice'] as const) {
    const active = decisionId(match, v, offers, mode)
    assert.notEqual(active, before)
    assert.equal(decisionId(match, { ...v, actions: [] }, structuredClone(offers).reverse(), mode), active)
    assert.notEqual(decisionId(match, v, offers.slice(1), mode), active)
    assert.notEqual(decisionId({ ...match, branch: 2 }, v, offers, mode), active)
    assert.notEqual(decisionId(match, { ...v, side: v.side === 'corp' ? 'runner' : 'corp' }, offers, mode), active)
  }
  const pump = [{ ...offers[0], gripPump: 2 }]
  const hand = decisionId(match, v, pump)
  v.runner.hand.reverse()
  assert.equal(decisionId(match, v, pump), hand)
  v.runner.hand.push({ uid: 'another' })
  assert.notEqual(decisionId(match, v, pump), hand)
})

test('Live breaks bind the chosen row copies, including grip payments and forced encounters', () => {
  const view = samples.view('live-breaks-bind-the-chosen/view')
  const face = runIce(view)!
  const ice = face.uid
  const plan = { breakPlan: { ice, subs: [1, 2] } }
  // Legacy tapes have only display positions. None are valid live handles.
  assert.throws(() => boardMove(view, 'K', plan), /selection/)
  const same = face.subs![1]
  const printed = { ...same, rowId: 'original_00001' }
  const grant = { ...same, rowId: 'grant_row_0001', granted: true as const }
  face.subs = [{ ...same, rowId: 'original_00000', broken: true }, grant, printed]
  const receipt = { ice, subs: [grant.rowId, printed.rowId] }
  const wire = boardMove(view, 'K', plan)
  assert.deepEqual(wire, { key: 'break/K', breakPlan: receipt })
  assert.deepEqual(authorMove(view, 'K', plan), { key: 'K', plan: { breakPlan: receipt } })
  assert.deepEqual(plan.breakPlan.subs, [1, 2])
  assert.deepEqual(boardMove(view, 'G', { gripBreak: { ...plan.breakPlan, cards: ['A'] } }),
    { key: 'grip-break/G', gripBreak: { ...receipt, cards: ['A'] } })
  assert.deepEqual(boardMove(view, 'G', { gripBreak: { subs: [], cards: ['A'] } }),
    { key: 'grip-break/G', gripBreak: { subs: [], cards: ['A'] } })
  assert.deepEqual(authorMove(view, 'G', { gripBreak: { ...plan.breakPlan, cards: ['A'] } }),
    { key: 'G', plan: { gripBreak: { ...receipt, cards: ['A'] } } })
  const before = encounterRows(view)
  const scope = { id: 'draft', branch: 1, revision: 4 }
  const actions = ['boost', 'break'].map(key => ({ kind: 'dynamic-ability', label: key, key }))
  const draft = decisionId(scope, { ...view, actions })
  assert.equal(decisionId(scope, { ...view, actions: [...actions].reverse() }), draft)
  assert.notEqual(decisionId(scope, { ...view, actions: actions.slice(1) }), draft)
  const stored = { ...packBoard(view), actions: [] }
  checkStoredBoard(stored)
  assert.deepEqual(encounterRows(stored), before)
  for (const subs of [[0], [1, 1], [3], []])
    assert.throws(() => boardMove(view, 'K', { breakPlan: { ice, subs } }), /selection/)
  const replacement = { ...grant, rowId: 'grant_row_0002' }
  face.subs[1] = replacement
  assert.notEqual(decisionId(scope, { ...view, actions }), draft)
  assert.notDeepEqual(encounterRows(view), before)
  assert.deepEqual(wire.breakPlan, receipt)
  face.subs[1] = printed
  assert.throws(() => boardMove(view, 'K', plan), /selection/)
  assert.throws(() => authorMove(view, 'K', plan), /selection/)
  assert.throws(() => checkStoredBoard({ ...packBoard(view), actions: [] }))
  const temporaryIce = { ...face, uid: 'temporary', subs: [grant] }
  view.run = { ...view.run!, ice: temporaryIce.uid, temporaryIce }
  assert.throws(() => boardMove(view, 'K', plan), /selection/)
  const targeted = boardMove(view, 'T', { breakPlan: { ice: temporaryIce.uid, subs: [0] } })
  assert.deepEqual(targeted.breakPlan?.subs, [grant.rowId])
})

// Each pair records one encounter immediately before and after payment.
const encounters = { marjanah: 0, revolver: 2, matryoshka: 3, hantu: 4, lobisomem: 6, boomerang: 7 }
function recorded(breaker: keyof typeof encounters, subs?: number[]) {
  const index = encounters[breaker]
  const before = samples.view('recorded/before', index)
  assert.equal(before.rig[0].id, breaker)
  const a = before.actions.find(a => subs ? a.breakQuote && (!a.breakQuote.exact || a.breakQuote.exact === subs.length) :
    a.dynamic === 'auto-pump-and-break')!
  const expected = breakQuotes[breaker]
  assert.equal(runIce(before)!.id, expected.ice)
  if (subs) assert.deepEqual(subs, expected.subroutines)
  const w = playbackWriter({ version: 'prior', perspective: 'runner', branch: 0 })
  w.append({ kind: 'opening' }, () => packBoard(before))
  const fact = readPlaybackMove({ ...expected, kind: 'break', actor: 'runner', clicks: 0,
    breaker: { id: breaker, uid: before.rig[0].uid }, ice: { id: expected.ice, uid: before.run!.ice } })
  w.append(fact, () => packBoard(samples.view('recorded/runner', index)))
  const { views, moves } = restorePlayback(w.tape)
  const move = moves![1]
  assert(move.kind === 'break')
  return { move, before: views[0], after: views[1], quote: quotedBreak(a, subs?.length).payment }
}

test('A saved Marjanah shortcut separates strength from the discounted break using its actual debits', () => {
  const { before, after, move, quote } = recorded('marjanah')
  assert.equal(move.credits, 2)
  const receipt = replayBreak(move, before, after).receipt
  assert(receipt && 'payment' in receipt)
  assert.deepEqual(receipt.payment, { boost: [1], breaks: [1] })
  assert.deepEqual(receipt.payment, quote)
  // An older tape, an interrupted payment, or a quote for a different
  // copy or set of subroutines can't establish that cost breakdown.
  assert.equal(replayBreak(move, before, { ...after, resources: undefined }).receipt, undefined)
  assert.equal(replayBreak(move, before, { ...after, events: after.events!.slice(0, -1) }).receipt, undefined)
  assert.equal(replayBreak({ ...move, credits: 3 }, before, after).receipt, undefined)
  assert.equal(replayBreak({ ...move, breaker: { id: 'marjanah', uid: 'other' } }, before, after).receipt, undefined)
  const unrelated = replayBreak({ ...move, subroutines: [1] }, before, after)
  assert.equal(unrelated.receipt, undefined)
  assert.doesNotMatch(english(unrelated.message), /Paid so far|Broke #/)
  assert.doesNotMatch(english(replayBreak({ ...move, breaker: { hidden: true } }, before, after).message), /Marjanah/)
  assert.equal(replayBreak(move, after, after).receipt, undefined)
})

test('Break payments follow the same event through replay and motion, even without a caption', () => {
  const silent = (view: View): View => ({
    ...view, log: [], logCount: undefined, logMessages: undefined,
    events: view.events!.map(e => ({ ...e, at: 0, offset: undefined })),
    resources: view.resources?.map(d => ({ ...d, owner: undefined, fundingAt: undefined })),
    boardReceipts: view.boardReceipts?.map(d => ({ ...d, at: 0 })),
  })
  for (const { before, after, move } of [
    recorded('marjanah'),
    recorded('revolver', [0, 1]),
  ]) {
    const receipt = replayBreak(move, before, after).receipt
    assert(receipt && 'payment' in receipt)
    assert.deepEqual(replayBreak(move, silent(before), silent(after)).receipt, receipt)
    const costs = (a: View, b: View) => summarizeChanges(a, b).rows.flatMap(r => r.activations?.map(a => a.cost) ?? [])
    if (move.breaker && 'id' in move.breaker && move.breaker.id === 'marjanah')
      assert.deepEqual(costs(silent(before), silent(after)), [1, 1])
    // A matching caption cannot override an explicit link to a different effect.
    const wrong: View = { ...after, resources: after.resources!.map(d => ({
      ...d, cause: { kind: 'event', event: 1 },
    })) }
    assert.equal(replayBreak(move, before, wrong).receipt, undefined)
  }
})

test('Modern break quotes survive a pause and receipts require the same activation', () => {
  const { move, before, after } = recorded('boomerang', [1, 2])
  const { cardPayment } = move
  assert(cardPayment?.kind === 'trashSelf')
  const action = { kind: 'ability' as const, key: 'payment', id: 'boomerang', uid: before.rig[0].uid }
  const paid = { ...after, events: after.events!.map(e => e.kind === 'trash'
    ? { ...e, action, cardPayment }
    : e.kind === 'run' && e.break ? { ...e, action } : e) }
  assert.match(english(moveMessage(move)), /#2, #3 · Trash$/)
  const paused = replayBreak(move, before, { ...paid, events: paid.events.filter(e => e.kind !== 'run') })
  assert.match(english(paused.message), /Trash$/)
  assert(!paused.receipt)
  assert(replayBreak(move, before, paid).receipt)
  const unrelated = { ...paid, events: paid.events.map(e => e.kind === 'trash'
    ? { ...e, action: { ...action, key: 'other' } } : e) }
  assert(!replayBreak(move, before, unrelated).receipt)
  assert.doesNotMatch(english(replayBreak({ ...move, cardPayment: null }, before, unrelated).message), /Trash/)
  assert.throws(() => readPlaybackMove({ ...move, cardPayment: { kind: 'trashGrip', count: -1 } }))
  assert.throws(() => readPlaybackMove({ ...move, cardPayment: { kind: 'trashSelf', uid: 'secret' } }))
})

test('A selected mixed fee needs both debits and every selected row from the same activation', () => {
  const { move, before, after } = recorded('lobisomem', [1, 2])
  assert.equal(move.cardPayment, null)
  assert.deepEqual(move.breakCounter, { type: 'power', count: 1 })
  const counter = after.boardReceipts![0]
  assert(counter.kind === 'counter' && counter.action)
  const receipt = (patch: Partial<View>) => replayBreak(move, before, { ...after, ...patch }).receipt
  assert(receipt({}))
  assert(!receipt({ resources: [] }))
  assert(!receipt({ resources: after.resources!.map(d => ({ ...d, amount: -1 })) }))
  assert(!receipt({ boardReceipts: [] }))
  assert(!receipt({ boardReceipts: [{ ...counter, uid: 'other-copy' }] }))
  assert(!receipt({ boardReceipts: [{ ...counter, event: 1 }] }))
  assert(!receipt({ boardReceipts: [{ ...counter, action: { ...counter.action, key: 'another' } }] }))
  const end = msg('End the run.'), hit = msg('{0} core damage', 1)
  const edit = { stat: 'subroutines', uid: before.run!.ice, side: 'corp', cause: { kind: 'hidden' } } as const
  assert(receipt({ statChanges: [{ ...edit, from: [end, end, end], to: [hit, hit, hit], previousRows: [0, 1, 2] }] }))
  assert(!receipt({ statChanges: [{ ...edit, from: [end, end, end], to: [hit, end, end, end], previousRows: [null, 0, 1, 2] }] }))
  const partial = { ...after, events: after.events!.map(e => e.kind === 'run' && e.break
    ? { ...e, break: { ...e.break, indices: [1] } } : e) }
  const result = replayBreak(move, before, partial)
  assert(!result.receipt)
  assert.match(english(result.message), /^Requested · .*#2, #3 · 2₡ · 1 power counter · Broke #2 · Paid so far · 2₡ \+ 1 power counter$/)
  assert.doesNotMatch(english(replayBreak(move, before, { ...partial, boardReceipts: [] }).message), /Paid so far.*power/)
})

// One unboosted row, with a separate debit on the break's event.
function singleBreak(id: 'yusuf' | 'always_be_running') {
  const before = samples.view('recorded/before', 0)
  const breaker = { id, uid: before.rig[0].uid }
  const donor = { id: 'hivemind', uid: 'donor_account_1' }
  before.rig = [breaker, donor]
  const ice = { id: 'palisade', uid: before.run!.ice! }
  const action = { ...breaker, kind: 'ability' as const, key: 'activation_001' }
  const move = { kind: 'break' as const, actor: 'runner' as const, breaker, ice, credits: 0, cardPayment: null, subroutines: [0] }
  const eventId = 'break_event_01'
  const after: View = { ...before, eventCount: before.eventCount! + 1, resources: [], boardReceipts: [],
    events: [{ action, kind: 'run', side: 'runner', eventId, at: 0,
      break: { source: breaker, ice, indices: [0], full: true, live: 0 } }] }
  return { before, after, move, donor, debit: { action, event: eventId, at: 0 } }
}

test('Shared and chosen virus donors pay for the recorded activation', () => {
  const { move, before, after } = recorded('hantu', [1])
  const spend = after.boardReceipts![0]
  assert(spend.kind === 'counter' && spend.action)
  const donation = { ...spend, uid: 'other-virus-source' }
  assert(replayBreak(move, before, { ...after, boardReceipts: [donation] }).receipt)
  assert(!replayBreak(move, before, { ...after, boardReceipts: [] }).receipt)
  const debit = after.resources![0]
  assert(debit.cause?.kind === 'event' && debit.action)
  const other = { ...donation, event: debit.cause.event, action: debit.action }
  assert(!replayBreak(move, before, { ...after, boardReceipts: [other] }).receipt)

  const row = singleBreak('yusuf')
  const selected = { ...row.move, breakCounter: { type: 'virus' as const, count: 1 } }
  const paid = { ...row.after, boardReceipts: [{ ...donation, ...row.debit, uid: row.donor.uid }] }
  assert(replayBreak(selected, row.before, paid).receipt)
  assert(!replayBreak(selected, row.before, { ...paid, boardReceipts: [donation] }).receipt)
})

test('Selected bioroid rows show the clicks lost across the required activations', () => {
  const basic = { key: 'break', kind: 'runner-ability', label: '' }
  const quote = { ice: 'ice', eligible: [0, 1], max: 2, boost: 0, price: 0, per: 1, clicks: 1 }
  const eli = { ...basic, breakQuote: quote }
  const ansel = { ...basic, breakQuote: { ...quote, per: 2, clicks: 2 } }
  assert.equal(english(quotedBreak(eli, 1).price!), 'Lose 1 click')
  assert.equal(english(quotedBreak(eli, 2).price!), 'Lose 2 clicks')
  for (const n of [1, 2]) assert.equal(english(quotedBreak(ansel, n).price!), 'Lose 2 clicks')
  assert.equal(quotedBreak({ ...basic, clickCost: 1 }, 1).price, undefined)
})

test('Break clicks need an explicit debit, and one counter activation cannot cover a second one', () => {
  const { move, before, after } = recorded('revolver', [0, 1])
  const [a, b] = after.boardReceipts!
  assert(a.kind === 'counter' && b.kind === 'counter')
  assert(!replayBreak(move, before, { ...after, boardReceipts: [a, a] }).receipt)
  const row = singleBreak('always_be_running')
  const selected = { ...row.move, clicks: 2 }
  const click = { ...row.debit, kind: 'clicks' as const, side: 'runner' as const, amount: -2 }
  const paid = { ...row.after, boardReceipts: [click] }
  assert(replayBreak(selected, row.before, paid).receipt)
  assert(!replayBreak(selected, row.before, { ...paid, boardReceipts: [] }).receipt)
})

test('Matryoshka reports only a copy that actually flipped on the same host', () => {
  const { move: { cardPayment: _, ...move }, before, after } = recorded('matryoshka', [0, 1])
  assert.match(english(replayBreak(move, before, after).message), /2₡ · flip one copy/)
  assert.doesNotMatch(english(replayBreak(move, before, { ...after, rig: before.rig }).message), /flip/)
})

test('Matryoshka can settle a card-owned withdrawal only with the matching flip and break', () => {
  const { move, before, after } = recorded('matryoshka', [0, 1])
  const { cardPayment } = move
  assert(cardPayment?.kind === 'flipHostedCopy')
  const result = after.events!.findLast(e => e.kind === 'run' && e.break)!
  const action = result.action!
  const cause = { kind: 'card' as const, id: action.id, uid: action.uid }
  const flip = { kind: 'effect' as const, type: 'board' as const, at: 0, action, cause,
    eventId: 'paid_copy_0001', cardPayment }
  const events = [flip, { ...result, eventId: 'break_event_01' }]
  const debit = { ...after.resources![0], action, owner: 'payment' as const, cause }
  const paid: View = { ...after, eventCount: before.eventCount! + 2, events, resources: [debit] }
  const receipt = (patch: Partial<View>) => replayBreak(move, before, { ...paid, ...patch }).receipt
  assert(receipt({}))
  assert(receipt({ resources: [{ ...debit, owner: result.at, cause: { kind: 'event', event: 'break_event_01' } }] }))
  assert(!receipt({ resources: [{ ...debit, cause: { ...cause, uid: 'different-copy' } }] }))
  assert(!receipt({ resources: [{ ...debit, action: { ...action, key: 'other-payment' } }] }))
  assert(!receipt({ resources: [{ ...debit, action: undefined }] }))
  assert(!receipt({ resources: [] }))
  assert(!receipt({ events: [flip], eventCount: before.eventCount! + 1 }))
})

test('Selective breaks keep the selected rows and distinguish counters for strength from counters for breaking', () => {
  const hantu = recorded('hantu', [1])
  const a = replayBreak(hantu.move, hantu.before, hantu.after)
  assert(a.receipt && 'payment' in a.receipt)
  assert.equal(a.receipt.indices, '#2')
  assert.deepEqual(a.receipt.payment, { boost: [{ type: 'virus', count: 1 }], breaks: [1] })
  assert.deepEqual(a.receipt.payment, hantu.quote)
  assert.equal(replayBreak({ ...hantu.move, counterBoost: { type: 'virus', count: 2 } }, hantu.before, hantu.after).receipt, undefined)
  const revolver = recorded('revolver', [0, 1])
  const b = replayBreak(revolver.move, revolver.before, revolver.after)
  assert(b.receipt && 'payment' in b.receipt)
  assert.deepEqual(b.receipt.payment, { boost: [2], breaks: [{ type: 'power', count: 2 }] })
  assert.deepEqual(b.receipt.payment, revolver.quote)
  assert.equal(replayBreak(revolver.move, revolver.before, { ...revolver.after, boardReceipts: [] }).receipt, undefined)
})

test('Selected-row recordings recover a trash or extra counter cost from the same breaker', () => {
  const a = recorded('lobisomem', [1, 2])
  const { cardPayment: _, ...power } = a.move
  assert.match(english(replayBreak(power, a.before, a.after).message), /2₡ · 1 power counter/)
  const b = recorded('boomerang', [1, 2])
  const { cardPayment: _card, ...trash } = b.move
  assert.match(english(replayBreak(trash, b.before, b.after).message), /#2–3 · Trash$/)
})

test('Mixed-cost breaks show one strength payment and one surcharge per counter actually spent', () => {
  const { move, before, after } = recorded('revolver', [0, 1])
  const pump = samples.view('recorded/before', encounters.revolver).actions.find(a => a.breakQuote)!
  const selection = { ...pump, breakQuote: { ...pump.breakQuote!, price: 1 } }
  const both = quotedBreak(selection, 2).payment!
  assert.equal(english(totalPrice(both)), '4₡ + 2 power counters')
  assert.equal(english(splitPrice(both)), 'Strength 2₡ · Break 2₡ + 2 power counters')
  assert.equal(english(quotedBreak(selection, 1).price!), '3₡ + 1 power counter')
  assert.deepEqual(quotedBreak({ ...pump, creditCost: 4, boostCredits: 2,
    breakCounter: { type: 'power', count: 2 } }).payment, both)
  const quoted = { ...move, credits: 4 }
  const fees = after.boardReceipts!.map(r => {
    assert(r.kind === 'counter' && r.action && r.event)
    return { ...after.resources![0], amount: -1, action: r.action, cause: { kind: 'event' as const, event: r.event } }
  })
  const paid = { ...after, resources: [...after.resources!, ...fees] }
  const full = replayBreak(quoted, before, paid).receipt
  assert(full && 'payment' in full)
  assert.deepEqual(full.payment, both)
  assert(!replayBreak(quoted, before, { ...paid, resources: [...after.resources!, fees[0], fees[0]] }).receipt)
  // Stop after one break. The remaining activation has no outcome or debit.
  const first = { ...paid, events: paid.events!.slice(0, -1), eventCount: paid.eventCount! - 1,
    resources: paid.resources.slice(0, -1), boardReceipts: paid.boardReceipts!.slice(0, -1) }
  const partial = replayBreak(quoted, before, first)
  assert(!partial.receipt)
  assert.match(english(partial.message), /^Requested · .*4₡ · 2 power counters · Broke #1 · Paid so far · 3₡ \+ 1 power counter$/)
})

test('A mixed quote preserves both counter payments in the compact price and its explanation', () => {
  const offer = samples.view('recorded/before', encounters.revolver).actions.find(a => a.breakQuote)!
  const counterBoost = { type: 'virus' as const, count: 1 }
  const breakCounter = { type: 'power' as const, count: 2 }
  const full = quotedBreak({ ...offer, counterBoost, breakCounter, boostCredits: 0, creditCost: 1 })
  assert.deepEqual(full.parts, [counterBoost, 1, breakCounter])
  assert.equal(english(full.price!), '1 virus counter + 1₡ + 2 power counters')
  const picked = quotedBreak({ ...offer, breakQuote: {
    ...offer.breakQuote!, counterBoost, breakCounter, boost: 0, price: 1, per: 2,
  } }, 2)
  assert.deepEqual(picked, full)
  assert.equal(english(splitPrice(full.payment!)), 'Strength 1 virus counter · Break 1₡ + 2 power counters')
})

test('The same rows moving, new rows in old slots and a prior recording keep distinct break evidence', async () => {
  const { move, before, after } = recorded('revolver', [0, 1])
  const [a, b, added] = ['original_00001', 'original_00002', 'new_grant_0001']
  const face = runIce(before)!
  face.subs = face.subs!.map((s, i) => ({ ...s, rowId: [a, b][i] }))
  const request = after.resources![0].action!.key
  const breakActivations = [request, ...after.boardReceipts!.map(d => d.action!.key)].map(activation => ({ request, activation }))
  const end = msg('End the run.')
  async function replay(ids?: string[][], shifted = false) {
    const w = playbackWriter({ version: 'test', perspective: 'runner', branch: 0 })
    w.append({ kind: 'opening' }, () => packBoard(before))
    const events = after.events!.map(e => {
      if (e.kind !== 'run' || !e.break) return e
      const i = e.break.indices[0]
      return { ...e, break: { ...e.break, indices: [shifted ? i + 1 : i], rowIds: ids?.[i] } }
    })
    w.append(move, () => packBoard({ ...after, events, breakActivations, statChanges: [{
      stat: 'subroutines', uid: face.uid, side: 'corp', cause: { kind: 'hidden' },
      from: [end, end], to: [end, end, end], previousRows: [null, 0, 1],
    }] }))
    const { tape } = await importReplay(new Blob([JSON.stringify(w.tape)]))
    return breakCaptions(tape).get(1)!
  }
  const grouped = groupBreaks(after.events!.map(e => e.kind === 'run' && e.break
    ? { ...e, break: { ...e.break, rowIds: e.break.indices.map(i => [a, b][i]) } } : e))
  const hits = grouped.flatMap(e => e.kind === 'run' && e.break ? [e.break] : [])
  assert.deepEqual(hits.map(hit => hit.rowIds), [[a, b]])
  const [first, second] = face.subs
  const newGrant = { ...first, rowId: added }
  assert.deepEqual(visibleBreakSlots(hits[0], { ...face, subs: [newGrant, first, second] }), [1, 2])
  assert.deepEqual(visibleBreakSlots(hits[0], { ...face, subs: [newGrant, second] }), [1])
  const moved = await replay([[a], [b]], true)
  assert.deepEqual(moved.receipt, replayBreak(move, before, after).receipt)
  assert(moved.receipt)
  for (const alternative of [await replay([[added], [b]]), await replay(undefined, true)]) {
    assert(!alternative.receipt)
    assert.match(english(alternative.message), /^Requested · .* · Broke #.* · Paid so far · 2₡ \+ 2 power counters$/)
  }
  await assert.rejects(replay([[a, b], [b]]))
  await assert.rejects(replay([['invalid'], [b]]))
})

test('A paid boost can pause before any rows resolve, and a later break can also finish its parent', () => {
  const { move, before, after } = recorded('revolver', [0, 1])
  const charge = after.resources![0]
  assert(charge.action)
  const { id, uid, key: request } = charge.action
  const [first, second] = after.boardReceipts!.map(r => r.action!.key)
  const submitted = { ...move, subroutines: [0], breakCounter: { type: 'power' as const, count: 1 } }
  const w = playbackWriter({ version: 'test', perspective: 'runner', branch: 0 })
  w.append({ kind: 'opening' }, () => packBoard(before))
  w.append(submitted, () => packBoard({ ...before,
    resources: [{ ...charge, owner: 'payment', cause: { kind: 'card', id, uid } }],
    breakActivations: [{ request, activation: request }],
  }))
  w.append({ ...submitted, subroutines: [1], credits: 0 }, () => packBoard({ ...after, resources: [],
    breakActivations: [{ request: second, activation: second }, { request, activation: first }],
  }))
  const tape = restorePlayback(w.tape)
  const captions = breakCaptions(tape)
  const waiting = captions.get(1)!
  assert(!waiting.receipt)
  assert.match(english(waiting.message), /^Requested · .*Paid so far · 2₡$/)
  assert.doesNotMatch(english(waiting.message), /Broke/)
  const settled = english(captions.get(2)!.message)
  assert.equal(settled, 'Revolver · Karunā · 2₡ + 1 power counter · 2₡ boost + 1 power counter break #1' +
    ' · Revolver · Karunā · Break #2 · 1 power counter')
})

test('A later donor choice settles only its own request across saved frames', async () => {
  const { move, before, after } = recorded('hantu', [1])
  const request = after.boardReceipts![0].action!.key
  const activation = after.resources![0].action!.key
  assert.notEqual(request, activation)
  const waiting = { ...before, breakActivations: [{ request, activation: request }] }
  const picked = { kind: 'select' as const, actor: 'runner' as const, targets: [{ id: 'hivemind' }] }
  async function replay(owner: string, debit = true, reassign = false) {
    const w = playbackWriter({ version: 'prior', perspective: 'runner', branch: 0 })
    w.append({ kind: 'opening' }, () => packBoard(before))
    w.append(move, () => packBoard(waiting))
    w.append(picked, () => packBoard({ ...after, boardReceipts: debit ? after.boardReceipts : [],
      breakActivations: [{ request: owner, activation: reassign ? request : activation }] }))
    const { tape } = await importReplay(new Blob([JSON.stringify(w.tape)]))
    return breakCaptions(tape)
  }
  const valid = await replay(request)
  assert(!valid.get(1)?.receipt)
  assert.deepEqual(valid.get(2)?.receipt, replayBreak(move, before, after).receipt)
  assert(valid.get(2)?.receipt)
  // The original boost is proven. The break belongs to a different request.
  const unrelated = (await replay('unrelated_0001')).get(2)
  assert(!unrelated?.receipt)
  assert.equal(english(unrelated!.message), 'Paid so far · 1 virus counter')
  assert(!(await replay(request, false)).has(2))
  await assert.rejects(replay('unrelated_0001', true, true))
})
