import { cardAlias, cardName, msg } from '../../engine/messages.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import { logReceipts } from '../../ui/table/logReceipts.ts'
import { boardEvents, logWindow } from '../../logEvents.ts'
import { boardChanges } from '../../ui/table/boardChanges.ts'
import { cardPayouts, changeHistory, paymentReceipt, paymentTally, runCreditChange, subroutineReceipt, summarizeChanges, statusChange, type ChangeRow, type ChangeStep } from '../../ui/table/changeSummary.ts'
import type { Cascade } from '../../types.ts'
import { add, exercise, fixture, install, live, pick, start, step } from '../rulings/corpRulingsHelpers.ts'

test('A tag receipt belongs to the resolving subroutine only on the matching public copy of the ice', () => {
  const ice = { id: 'f2p', uid: 'outer' }
  const cascade: Cascade = { ice, seq: 1, complete: false, rows: [
    { status: 'resolving', label: 'Give the Runner 1 tag.', effects: [{ kind: 'tags', side: 'runner', before: 2, after: 3 }] },
  ] }
  const row: ChangeRow = { side: 'runner', label: 'F2P', labelMessage: cardAlias('F2P'), deltas: [
    { kind: 'tags', amount: 1, side: 'runner', source: 'F2P', sourceId: ice.id, sourceUid: ice.uid },
  ] }
  assert.equal(subroutineReceipt({ cascades: [cascade] }, [row]), row)
  assert.equal(subroutineReceipt({ cascades: [{ ...cascade, ice: { ...ice, uid: 'inner' } }] }, [row]), undefined)
  const action = { kind: 'subroutine', key: 'one', ...ice } as const
  const modern = { ...cascade, action }
  const balance = { ...row, deltas: [{ ...row.deltas[0], action }] }
  assert.equal(subroutineReceipt({ cascades: [modern] }, [balance]), balance)
  assert.equal(subroutineReceipt({ cascades: [{ ...modern, action: { ...action, key: 'two' } }] }, [balance]), undefined)
  const effect = { kind: 'run', side: 'runner', at: 3, eventId: 'resolved_tag_id',
    cause: { kind: 'event', event: 'parent_firing_id' } } as const
  const linked = { ...balance, deltas: [{ ...balance.deltas[0], cause: { kind: 'event', event: effect.eventId } as const }] }
  const owner = (event: string) => ({ cascades: [{ ...modern, event }], events: [effect] })
  assert.equal(subroutineReceipt(owner('parent_firing_id'), [linked]), linked)
  assert.equal(subroutineReceipt(owner('second_firing_id'), [linked]), undefined)
  cascade.rows[0].status = 'fired'
  cascade.rows.push({ status: 'resolving', label: 'End the run.' })
  assert.equal(subroutineReceipt({ cascades: [cascade] }, [row]), undefined)
})

test('The full-break reward names the exact breaker and stays separate from every activation cost', () => {
  for (const [ice, id, cost, reward] of [
    ['palisade', 'makler', 2, 1],
    ['karuna', 'bukhgalter', 4, 2],
    ['tithe', 'bukhgalter', 2, 2], // The pool ends exactly where it started.
  ] as const) {
    const g = fixture(true)
    g.active = 'runner'
    live(g, ice, 'hq')
    install(g, id)
    const chosen = install(g, id)
    start(g)
    g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
    const before = g.frame()
    const full = before.runner.actions.find(a => a.card === chosen.uid && a.dynamic === 'auto-pump-and-break')!
    g.apply('runner', full.key)
    for (const seat of ['runner', 'corp', 'spectator'] as const) {
      const view = g.project(seat)
      const { rows } = summarizeChanges(before[seat], view)
      assert.equal(view.runner.credits, before.runner.runner.credits - cost + reward)
      const deltas = rows.flatMap(row => row.deltas)
      const debits = deltas.filter(d => d.reason === 'paid')
      assert.equal(debits.reduce((sum, d) => sum - d.amount, 0), cost)
      assert.deepEqual(deltas.filter(d => !d.reason).map(d => [d.amount, d.owner]), [[reward, view.logCount]])
      assert.ok(debits.every(d => typeof d.owner === 'number' && d.owner < view.logCount!))
      assert.deepEqual(cardPayouts(rows), {
        gains: [{ side: 'runner', source: cardName(chosen), uid: chosen.uid, amount: reward }], deposits: [],
      })
      assert.deepEqual(view.log.filter(line => line.includes(' gains ')), [
        'runner gains ' + reward + (reward === 1 ? ' credit' : ' credits') + ' · ' + chosen.card.title,
      ])
      assert.ok(rows.some(row => row.break?.source.id === id))
    }
  }
})

test('Each installed copy pays once even when withdrawals and other income resolve together', () => {
  const g = fixture()
  g.active = 'runner'
  const copies = [install(g, 'rezeki'), install(g, 'rezeki')]
  const daily = install(g, 'daily_casts')
  start(g)
  const view = g.project('corp')
  const { rows } = summarizeChanges(undefined, view)
  const { gains, deposits } = cardPayouts(rows)
  assert.deepEqual(gains, [])
  assert.deepEqual(deposits, [
    ...copies.map(p => ({ side: 'runner', source: cardName(p), uid: p.uid, amount: 1 })),
    { side: 'runner', source: cardName(daily), uid: daily.uid, amount: 2 },
  ])
  assert.equal(rows.filter(r => r.label === 'Daily Casts').length, 1)

  const corp = fixture()
  const campaigns = [live(corp, 'nico_campaign'), live(corp, 'nico_campaign')]
  start(corp)
  const payouts = summarizeChanges(undefined, corp.project('runner')).rows
  assert.deepEqual(payouts.flatMap(row => row.deltas).filter(d => d.kind === 'credits').map(d => d.sourceUid),
    campaigns.map(p => p.uid))
  assert.deepEqual(cardPayouts(payouts), {
    gains: [], deposits: campaigns.map(p => ({ side: 'corp', source: cardName(p), uid: p.uid, amount: 3 })),
  })
})

test('A withdrawal is the amount actually taken, even if counters did not change or the source left play', () => {
  for (const [id, held, amount] of [['pennyshaver', 0, 1], ['pennyshaver', 5, 6], ['telework_contract', 3, 3]] as const) {
    const g = fixture(true)
    g.active = 'runner'
    const card = install(g, id)
    const uid = card.uid
    start(g)
    card.counters.credit = held
    const before = g.frame()
    step(g, 'ability', card)
    for (const seat of ['corp', 'runner', 'spectator'] as const) {
      const after = g.project(seat)
      const { rows } = summarizeChanges(before[seat], after)
      assert.deepEqual(cardPayouts(rows), {
        gains: [], deposits: [{ side: 'runner', source: cardName(card), uid, amount }],
      })
      // A saved withdrawal may still use the old source-only account.
      // Reading it must leave the historical board and its hash intact.
      const saved = after.resources!.map(r => r.kind === 'storedCredits' && r.amount < 0
        ? Object.freeze({ ...r, sourceUid: r.bankUid, bankUid: undefined }) : r)
      assert.deepEqual(cardPayouts(summarizeChanges(before[seat], { ...after, resources: saved }).rows), cardPayouts(rows))
      const legacy = after.resources!.map(r => ({ ...r, sourceUid: undefined }))
      assert.deepEqual(cardPayouts(summarizeChanges(before[seat], { ...after, resources: legacy }).rows).deposits, [])
    }
  }
})

test('Run credits identify only the bad publicity grant and distinguish spending from expiry', () => {
  const g = fixture(true)
  g.active = 'runner'
  g.corp.badPub = 2
  live(g, 'palisade', 'hq')
  install(g, 'cleaver')
  start(g)
  const initial = g.frame()
  g.apply('runner', initial.runner.actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
  const opening = g.frame()
  g.apply('runner', opening.runner.actions.find(a => a.dynamic === 'auto-pump-and-break')!.key)
  const broken = g.frame()
  step(g, 'jack-out')
  for (const side of ['runner', 'corp', 'spectator'] as const) {
    const before = initial[side], opened = opening[side], after = broken[side], done = g.project(side)
    assert.ok(before && opened && after)
    const starts = boardEvents(before, opened)
    assert.deepEqual(runCreditChange(before, opened, starts), { kind: 'open', badPub: 2 })
    // An old tape or a different bonus with the same amount must not
    // draw a trail from the current value of the Corp's badge.
    assert.deepEqual(runCreditChange(before, opened, []), { kind: 'open', badPub: 0 })
    assert.deepEqual(runCreditChange(opened, after, boardEvents(opened, after)), { kind: 'change', amount: -1 })
    assert.deepEqual(runCreditChange(after, done, boardEvents(after, done)), { kind: 'close', reason: 'expired', amount: 1 })
    assert.equal(runCreditChange(opened, done, boardEvents(opened, done)), undefined)
    assert.equal(done.runner.credits, before.runner.credits)
  }
})

test('The run balance includes Overclock but only bad publicity sends a trail from the Corp', () => {
  for (const badPub of [0, 2]) {
    const g = fixture(true)
    g.active = 'runner'
    g.corp.badPub = badPub
    const event = add(g, 'overclock')
    live(g, 'palisade', 'hq')
    install(g, 'cleaver')
    start(g)
    step(g, 'play', event)
    const before = g.project('corp')
    g.apply('runner', g.project('runner').actions.find(a => a.label === 'HQ')!.key)
    const opened = g.project('corp')
    assert.equal(opened.run?.credits, badPub + 5)
    assert.deepEqual(runCreditChange(before, opened, boardEvents(before, opened)), { kind: 'open', badPub })
    g.apply('runner', g.project('runner').actions.find(a => a.dynamic === 'auto-pump-and-break')!.key)
    const after = g.project('corp')
    assert.deepEqual(runCreditChange(opened, after, boardEvents(opened, after)), { kind: 'change', amount: -1 })
    step(g, 'jack-out')
    const done = g.project('corp')
    assert.deepEqual(runCreditChange(after, done, boardEvents(after, done)), { kind: 'close', reason: 'expired', amount: badPub + 4 })
  }
})

test('Trick Shot loads on success and carries its credits through the second-run decision without an expiry', () => {
  const g = fixture()
  g.active = 'runner'
  const event = add(g, 'trick_shot')
  install(g, 'nico_campaign', 'new')
  add(g, 'hedge_fund', 'deck')
  add(g, 'hedge_fund', 'deck')
  start(g)
  step(g, 'play', event)
  const starting = g.project('runner')
  assert.equal(starting.run?.credits, 4)
  step(g, 'continue')
  const success = g.project('runner')
  assert.deepEqual(runCreditChange(starting, success, boardEvents(starting, success)), { kind: 'change', amount: 2 })
  step(g, 'choice')
  step(g, 'choice')
  const between = g.project('runner')
  assert.equal(between.run?.credits, 0)
  assert.equal(runCreditChange(success, between, boardEvents(success, between)), undefined)
  g.apply('runner', between.actions.find(a => a.answer)!.key)
  const next = g.project('runner')
  assert.equal(next.run?.credits, 6)
  assert.deepEqual(runCreditChange(between, next, boardEvents(between, next)), { kind: 'open', badPub: 0 })
})

test('Both seats can account for a split Funhouse payment, including two Cezves', () => {
  const g = fixture()
  g.active = 'runner'
  live(g, 'funhouse', 'rd')
  const banks = [install(g, 'cezve'), install(g, 'cezve')]
  g.corp.badPub = 1
  start(g)
  for (const bank of banks) bank.counters.credit = 1
  const choose = (label: string) =>
    g.apply('runner', g.project('runner').actions.find(a => a.label === label)!.key)
  choose('Run R&D')
  choose('Take 1 tag')
  step(g, 'continue')
  const before = g.frame()
  choose('Pay 4 credits')
  for (const side of ['corp', 'runner'] as const) {
    const after = g.project(side)
    const row = summarizeChanges(before[side], after).rows.find(r => r.label === 'Funhouse')!
    assert.deepEqual(runCreditChange(before[side], after, boardEvents(before[side], after)), { kind: 'close', reason: 'spent', amount: 1 })
    assert.deepEqual(paymentReceipt(row), {
      total: 4,
      shares: [
        { name: 'Run', message: msg('Run'), amount: 1 },
        { name: 'Cezve #1', message: msg('{0} #{1}', cardAlias('Cezve'), 1), amount: 1, recurringCredit: true },
        { name: 'Cezve #2', message: msg('{0} #{1}', cardAlias('Cezve'), 2), amount: 1, recurringCredit: true },
        { name: 'Pool', message: msg('Pool'), amount: 1 },
      ],
    })
    assert.equal(after.runner.credits, before[side].runner.credits - 1)
  }
  assert.deepEqual(banks.map(bank => bank.counters.credit), [0, 0])
})

test('Only a settled Stealth contribution marks a split payment and its exact hosted card', () => {
  for (const spend of [0, 1]) {
    const g = fixture()
    g.active = 'runner'
    live(g, 'hive', 'hq')
    const djinn = install(g, 'djinn'), mantle = add(g, 'mantle')
    exercise(g.install(mantle), d => pick(d, djinn))
    const cat = install(g, 'blackat')
    start(g)
    g.applyTiming({ side: 'runner', settings: { manualFunding: true } })
    g.apply('runner', g.project('runner').actions.find(a => a.kind === 'run' && a.server === 'hq')!.key)
    g.apply('runner', g.project('runner').actions.find(a => a.card === cat.uid && a.dynamic === 'pump')!.key)
    const before = g.frame()
    assert.ok(before.runner.funding)
    assert.equal(before.corp.funding, undefined)
    g.apply('runner', before.runner.actions.find(a => a.mode === spend)!.key)
    for (const side of ['corp', 'runner'] as const) {
      const after = g.project(side)
      const tally = paymentTally(summarizeChanges(before[side], after).rows)
      const debit = boardChanges(before[side], after).find(c => c.hosted === mantle.uid)
      assert.deepEqual(tally?.shares, spend ? [
        { name: 'Mantle', message: cardAlias('Mantle'), amount: 1, recurringCredit: true, stealthCredit: true },
        { name: 'Pool', message: msg('Pool'), amount: 1 },
      ] : undefined)
      assert.deepEqual(debit?.counters, spend ? [{ kind: 'recurringCredit', amount: -1, stealthCredit: true }] : undefined)
    }
  }
})

test('Manual installation funding stays private until settlement and never identifies the hidden ice to the Runner', () => {
  const g = fixture(true)
  install(g, 'palisade', 'rd')
  install(g, 'ping', 'rd')
  live(g, 'cybersand_harvester').counters.credit = 2
  const ice = add(g, 'whitespace')
  start(g)
  g.apply('corp', 'funding')
  const before = g.frame()
  const action = before.corp.actions.find(a => a.card === ice.uid && a.server === 'rd')!
  g.apply('corp', action.key, { trashInstalled: [] })
  const choosing = g.frame()
  assert.ok(choosing.corp.funding)
  g.apply('corp', choosing.corp.actions.find(a => a.mode === 1)!.key)
  for (const side of ['corp', 'runner', 'spectator'] as const) {
    const pending = choosing[side]
    assert.ok(pending)
    assert.equal(paymentTally(summarizeChanges(before[side], pending).rows), undefined)
    const { rows } = summarizeChanges(pending, g.project(side))
    assert.equal(rows.find(r => r.deltas.length)?.label, side === 'corp' ? 'Whitespace' : 'Install')
    assert.deepEqual(paymentTally(rows), {
      side: 'corp', shares: [{ name: 'Cybersand Harvester', message: cardAlias('Cybersand Harvester'), amount: 1 }, { name: 'Pool', message: msg('Pool'), amount: 1 }],
    })
  }
})

test('A pending play shows its payment now and its destination only after the choice', () => {
  const g = fixture()
  g.active = 'runner'
  const therapy = add(g, 'harmony_ar_therapy')
  add(g, 'sure_gamble', 'discard').faceup = true
  start(g)
  const before = g.frame()
  step(g, 'play', therapy)
  const waiting = g.frame()
  step(g, 'choice')
  for (const side of ['runner', 'corp'] as const) {
    const after = g.project(side)
    const paid = summarizeChanges(before[side], waiting[side]).rows.find(r => r.label === therapy.card.title)!
    assert.equal(paid.deltas[0].amount, -2)
    assert.equal(paid.destination, undefined)
    const finished = summarizeChanges(waiting[side], after).rows.filter(r => r.destination)
    assert.deepEqual(finished.map(r => [r.label, r.destination, r.deltas]), [[therapy.card.title, 'removed', []]])
    const missed = summarizeChanges(before[side], after).rows.filter(r => r.label === therapy.card.title)
    assert.equal(missed.length, 1)
    assert.equal(missed[0].destination, 'removed')
  }
})

test('Tag removal keeps the basic payment separate from a refund, even across a missed decision', () => {
  const g = fixture()
  const refund = install(g, 'valentina_ferreira_carvalho')
  g.active = 'runner'
  g.runner.tags = 1
  start(g)
  const before = g.project('corp')
  step(g, 'credit')
  step(g, 'remove-tag')
  const after = g.project('corp')
  assert.equal(after.runner.credits, before.runner.credits)
  assert.equal(statusChange(before, after, 'tags')?.label, 'Last tag cleared')
  const { rows } = summarizeChanges(before, after)
  const visible = rows.filter(row => !row.inferred)
  assert.equal(visible[0].label, 'Remove tag')
  assert.deepEqual(visible[0].deltas.map(d => [d.kind, d.amount]), [['credits', -2], ['tags', -1]])
  assert.equal(visible[1].label, refund.card.title)
  assert.deepEqual(rows.filter(r => r.label === 'Balance change').map(r => r.deltas[0].amount), [1])
})

test('Tag totals distinguish partial removal from clearing and never attribute a missed tag to the next card', () => {
  const g = fixture()
  const base = g.project('runner')
  const tag = { side: 'runner', kind: 'tags', amount: 1, source: 'Ping', sourceId: 'ping', sourceUid: 'inner' } as const
  const one = { ...base, runner: { ...base.runner, tags: 1 }, resources: [tag] }
  const two = { ...one, runner: { ...base.runner, tags: 2 } }
  assert.equal(statusChange(one, two, 'tags')?.source?.sourceUid, 'inner')
  assert.deepEqual(statusChange(base, two, 'tags'), { amount: 2, label: '+2 tags', source: undefined })
  const both = { ...two, resources: [{ ...tag, sourceUid: 'outer' }, tag] }
  assert.equal(statusChange(base, both, 'tags')?.source, undefined)
  assert.equal(statusChange(two, { ...one, resources: undefined }, 'tags')?.label, '−1 tag')
  assert.equal(statusChange(two, base, 'tags')?.label, '2 tags cleared')
  assert.equal(statusChange(one, one, 'tags'), undefined)
})

test('Identical consecutive draws keep their own private card links in a rolling or full log', () => {
  const g = fixture(true)
  g.active = 'runner'
  start(g)
  const before = g.frame()
  step(g, 'draw')
  const first = g.frame()
  step(g, 'draw')
  const second = g.frame()
  for (const side of ['runner', 'corp', 'spectator'] as const) {
    const history = [second, first].map((frame, i): ChangeStep => ({
      step: 2 - i, turn: frame[side]!.turn, logCount: frame[side]!.logCount, newLines: 1, mode: 'live',
      rows: summarizeChanges((i ? before : first)[side]!, frame[side]!).rows,
    }))
    const view = second[side]!
    const lines = logWindow(view)
    const all = logReceipts(lines, view.logCount, history)
    if (side !== 'runner') {
      assert.equal(all.size, 0)
      continue
    }
    for (const [i, frame] of [first, second].entries()) {
      const receipt = all.get(lines.length - 1 + i)![0]
      assert.equal(receipt.rows[0].faces![0].uid, frame.runner.runner.hand.at(-1)!.uid)
    }
    const tail = logReceipts(lines.slice(-1), view.logCount, history)
    assert.deepEqual([...tail.keys()], [1])
    assert.equal(tail.get(1)![0].step, 2)
  }
})

test('Silent decisions stay in order at the same log position without repeating a basic credit', () => {
  const g = fixture()
  start(g)
  const before = g.project('corp')
  step(g, 'credit')
  const view = g.project('corp')
  const paid: ChangeStep = { step: 1, turn: 1, mode: 'live', logCount: view.logCount,
    newLines: 1, rows: summarizeChanges(before, view).rows }
  const silent: ChangeStep = { ...paid, newLines: 0, rows: [{ side: 'corp', label: 'Counter', deltas: [] }] }
  let history = [paid]
  for (let step = 2; step <= 3; step++) history = changeHistory(history, { ...silent, step })
  const receipts = logReceipts(logWindow(view), view.logCount, history)
  assert.deepEqual(receipts.get(view.log.length)?.map(r => [r.step, r.standalone]), [[2, true], [3, true]])
  for (let step = 4; step <= 41; step++) history = changeHistory(history, { ...silent, step })
  assert.deepEqual(history.map(b => b.step), Array.from({ length: 41 }, (_, i) => 41 - i))
  assert.equal(changeHistory(history, { ...silent, step: 42, rows: [] }), history)
})

test('A fresh perspective or an earlier replay decision drops private draw details', () => {
  const draw: ChangeStep = {
    step: 8, turn: 1, mode: 'live',
    rows: [{ side: 'corp', label: 'Draws 1 card', deltas: [], faces: [{ uid: 'mine', id: 'ping' }] }],
  }
  const publicDraw: ChangeStep = { ...draw, mode: 'history', rows: [{ ...draw.rows[0], faces: undefined }] }
  assert.deepEqual(changeHistory([draw], publicDraw), [publicDraw])
  assert.deepEqual(changeHistory([draw], { step: 1, turn: 1, mode: 'replay', rows: [] }), [])
})

test('A delayed play cost follows its event ID across intervening effects with the same caption', () => {
  const start = { ...fixture().project('runner'), eventCount: 0, events: [] }
  const play = { side: 'runner', kind: 'play', at: 4, id: 'sure_gamble', uid: 'copy', eventId: 'zz_play_invocation' } as const
  const extra = { side: 'runner', kind: 'effect', at: 4, type: 'payment', eventId: 'aa_pays_for_other' } as const
  const cleanup = { ...play, kind: 'resolve', eventId: 'resolved_play_id', offset: 1, destination: 'discard',
    cause: { kind: 'card', id: play.id, uid: play.uid, playEvent: play.eventId } } as const
  const payment = (event: string) => ({ side: 'runner', kind: 'credits', amount: -5, reason: 'paid',
    source: 'Sure Gamble', sourceId: play.id, sourceMessage: cardAlias('Sure Gamble'), owner: play.at,
    cause: { kind: 'event', event } } as const)
  const rows = summarizeChanges(start, { ...start, eventCount: 3, events: [play, extra, cleanup],
    resources: [payment(extra.eventId), payment(play.eventId), payment('rolled_off_receipt')] }).rows
  assert.deepEqual(rows.filter(r => r.deltas[0]?.reason === 'paid').map(r => [r.logAt, r.destination]), [
    [4, undefined], [4, 'discard'], [undefined, undefined],
  ])
})

test('Independent costs of a firing instruction stay separate until claimed by an outcome', () => {
  const v = fixture().project('runner')
  const debit = { kind: 'credits', amount: -1, reason: 'paid', side: 'runner', source: 'F2P',
    owner: 'payment', sourceId: 'f2p', sourceMessage: cardAlias('F2P'), cause: { kind: 'event', event: 1 } } as const
  const { rows } = summarizeChanges(undefined, { ...v, eventCount: 1, events: [{ kind: 'run', side: 'corp', at: 1 }],
    resources: [debit, { ...debit }] })
  assert.deepEqual(rows.filter(r => r.deltas.length).map(r => [r.standalone, r.deltas.length]),
    [['payment', 1], ['payment', 1]])
})
