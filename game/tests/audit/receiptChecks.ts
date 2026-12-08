import assert from 'node:assert/strict'
import { card, gain } from '../../engine/logMessages.ts'
import type { Viewer } from '../../engine/projection.ts'
import { logWindow } from '../../logEvents.ts'
import type { ResourceChange, View } from '../../types.ts'
import type { ChangeRow } from '../../ui/table/changeSummary.ts'

// Group like debits only. Equal prices on different actions, two copies
// of a card, and a payment followed by a refund must remain distinguishable.
export function ledger(changes: ResourceChange[], grouped?: Map<number, number>) {
  const totals = new Map<string, number>()
  for (const d of changes) {
    const owner = typeof d.owner === 'number' ? grouped?.get(d.owner) ?? d.owner : d.owner
    const account = [owner, d.side, d.kind, d.reason, Math.sign(d.amount),
      d.sourceUid, d.sourceId, d.source, d.bankUid ?? d.bank].join('|')
    totals.set(account, (totals.get(account) ?? 0) + d.amount)
  }
  return totals
}

// Run for every live projection seen by the rules suite, even if the fixture
// edits the board directly, skips decisions or projects the same state twice.
export function checkOwners(viewer: Viewer, view: View, rows: ChangeRow[]) {
  assert.equal(view.receipts, true, 'A live game used legacy placement')
  const count = view.logCount!
  const lines = logWindow(view)
  function parent(at: number) {
    assert.ok(Number.isSafeInteger(at) && at > 0 && at <= count, 'Invalid ' + viewer + ' log owner ' + at)
    // An interrupted resolution may point back beyond the rolling window.
    return lines[at - count + lines.length - 1]
  }
  const draws = new Set<number>()
  for (const event of view.events ?? []) {
    if (event.kind === 'draw') {
      draws.add(event.at)
      if (viewer !== 'omni' && viewer !== event.side) assert.equal(event.uids, undefined, 'Private draw exposed')
    }
    if (event.kind === 'transfer' && event.revealed) {
      const at = event.revealAt ?? event.at
      assert.ok(at <= event.at)
      if (parent(at)) assert.ok(view.events?.some(e => e.kind === 'reveal' && e.at === at), 'Missing reveal')
      if (viewer !== 'omni' && viewer !== event.side) assert.equal(event.handUid, undefined, 'Private transfer exposed')
    }
    if (event.kind === 'resolve' && event.owner !== undefined) {
      assert.ok(event.offset && event.owner <= event.at)
      parent(event.owner)
    }
    if (event.kind === 'run' && event.boost?.paymentAt !== undefined) {
      assert.ok(event.boost.paymentAt < event.at)
      const line = parent(event.boost.paymentAt)
      if (line) assert.equal(line.kind, 'economy', 'Boost attached to ' + line.raw)
    }
    if ((event.kind === 'play' || event.kind === 'purge') && event.clickCost !== undefined) {
      assert.ok(event.clickCost > 0)
      parent(event.at)
    }
  }
  for (const fact of view.boardReceipts ?? []) {
    const line = parent(fact.at)
    if (line && fact.kind === 'subtype') assert.equal(line.kind, 'ice', 'Subtype attached to ' + line.raw)
  }
  const payments = new Map<number, number>()
  let lastGain = 0
  for (const d of view.resources ?? []) {
    if (typeof d.owner !== 'number') {
      assert.ok(d.owner, 'Unclassified resource change ' + JSON.stringify(d))
      if (d.owner === 'bank' && d.amount < 0 && d.sourceUid)
        assert.ok(!view.resources?.some(g => g.sourceUid === d.sourceUid && g.kind === 'credits' &&
          g.amount === -d.amount && typeof g.owner === 'number'), 'Orphaned withdrawal from ' + d.source)
      continue
    }
    const line = parent(d.owner)
    if (d.fundingAt !== undefined) {
      const funding = parent(d.fundingAt)
      assert.equal(d.reason, 'paid')
      if (funding) assert.equal(funding.message.key, 'Spent {credits} from {card}')
    }
    if (!line) continue
    assert.ok(!draws.has(d.owner) && line.turn === undefined, 'Resource attached to ' + line.raw)
    if (d.kind === 'tags') assert.equal(line.tagChange, d.amount > 0 ? 'gain' : 'loss', line.raw)
    const head = line.message.key === '@join' ? line.message.args?.[0] : line.message
    if (typeof head !== 'object') continue
    if (d.kind === 'credits' && !d.reason && line.kind === 'economy') {
      assert.deepEqual(head, gain(d.side, d.amount), 'Incorrect pool change on ' + line.raw)
      // Ordinary gains announce synchronously. Equal titles and amounts
      // still require one caption per payout, in ledger order.
      if (d.amount > 0) {
        assert.ok(d.owner > lastGain, 'Duplicate or reordered gain on ' + line.raw)
        lastGain = d.owner
      }
    }
    if (d.kind === 'storedCredits' && !d.reason && d.amount < 0 && /^(Runner|Corp) gains \{credits\}/.test(head.key))
      assert.ok(view.resources?.some(g => g.owner === d.owner && g.kind === 'credits' && g.amount === -d.amount &&
        g.side === d.side && g.sourceUid === d.sourceUid), 'Mismatched payout from ' + d.source)
    if (d.reason !== 'paid') continue
    assert.doesNotMatch(head.key, /^(Runner|Corp) (gains|loses) \{credits\}/, 'Payment attached to ' + line.raw)
    if (/^(Runner|Corp) (pays|spends|rezzes) /.test(head.key)) {
      assert.ok(head.key.toLowerCase().startsWith(d.side), 'Wrong payer for ' + line.raw)
      const price = head.args?.credits
      if (typeof price === 'object' && typeof price.args?.n === 'number') {
        payments.set(d.owner, (payments.get(d.owner) ?? price.args.n) + d.amount)
      }
    }
  }
  for (const [at, remainder] of payments) assert.equal(remainder, 0, 'Incorrect funding for ' + parent(at)?.raw)
  for (const cascade of view.cascades ?? []) {
    if (cascade.owner === 'legacy') continue
    const line = parent(cascade.owner!)
    if (line) assert.equal(line.kind, 'ice', 'Instruction attached to ' + line.raw)
  }
  for (const row of rows) {
    const at = row.logAt ?? row.drawAt
    if (at !== undefined) {
      parent(at)
      assert.ok(!row.standalone, 'Contradictory placement for ' + row.label)
    } else assert.ok(row.standalone || row.captioned, 'Unclassified detail ' + row.label)
    if (row.drawAt !== undefined) {
      assert.equal(at, row.drawAt)
      assert.ok(draws.has(at), 'Missing draw event for ' + row.label)
      if (viewer !== 'omni' && viewer !== row.side) assert.ok(!row.faces?.length, 'Private draw attached')
    }
    if (row.inferred) assert.equal(at, undefined, 'Inferred balance attached to an action')
    else for (const delta of row.deltas) {
      if (row.captioned) {
        assert.ok(at && delta.kind === 'credits' && delta.amount > 0 && !delta.reason, 'Hidden payment or transfer')
        if (delta.sourceId) {
          const line = parent(at)
          assert.ok(line && line.side === delta.side && line.kind === 'economy', 'Hidden gain without its caption')
          assert.equal(line.message.key, '@join')
          assert.deepEqual(line.message.args?.[0], gain(delta.side, delta.amount), 'Wrong refund amount')
          assert.deepEqual(line.message.args?.[1], card(delta.source), 'Wrong refund source')
          const prior = view.events?.find(e => e.at === at - 1 && !e.offset)
          assert.ok(prior?.kind === 'run' && prior.break?.full, 'Hidden gain without its full break')
          assert.deepEqual(prior.break.source, { id: delta.sourceId, uid: delta.sourceUid }, 'Wrong breaker copy')
        }
      }
      assert.equal(at ?? row.standalone, delta.owner, 'Misplaced resource change ' + row.label)
    }
  }
  assert.deepEqual(ledger(rows.flatMap(r => r.inferred ? [] : r.deltas)), ledger(view.resources ?? []),
    'Summary changed the ledger')
}
